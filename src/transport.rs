mod decode;
mod redirect;

use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, bail};
use ureq::http::{HeaderMap, HeaderValue, StatusCode, header};
use ureq::tls::{RootCerts, TlsConfig};
use ureq::{Agent, Body, Error, http};

use crate::limited_read::read_up_to;
use crate::mask::mask_url;
use crate::request::ResolvedRequest;

const USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));
const MAX_REDIRECTS: usize = 10;

#[derive(Clone, Copy)]
pub struct Limits {
    /// Covers everything from the name lookup to the last byte of the body, redirects included.
    pub timeout: Duration,
    pub max_response_bytes: u64,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Redirects {
    Show,
    Follow,
}

pub struct Response {
    pub status: StatusCode,
    pub headers: HeaderMap,
    /// Already unpacked when the server compressed it.
    pub body: Vec<u8>,
    pub duration: Duration,
    /// The redirects that were followed to get here.
    pub hops: Vec<Hop>,
}

pub struct Hop {
    pub status: StatusCode,
    pub masked_target: String,
}

#[derive(Clone)]
pub struct Client {
    agent: Agent,
    limits: Limits,
    redirects: Redirects,
}

impl Client {
    pub fn new(limits: Limits, redirects: Redirects) -> Self {
        let tls = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build();
        let agent = Agent::config_builder()
            .tls_config(tls)
            .user_agent(USER_AGENT)
            .http_status_as_error(false)
            // Redirects are followed here instead, where private headers can be held back.
            .max_redirects(0)
            .max_redirects_will_error(false)
            // A redirect may come from a server that closes right after it, so nothing is reused.
            .max_idle_connections(0)
            .build()
            .into();
        Self { agent, limits, redirects }
    }

    /// Closes the connection, so that a `send` running on another thread fails at once.
    #[cfg(feature = "gui")]
    pub fn cancel(&self) {
        self.agent.clone().shutdown();
    }

    pub fn send(&self, mut request: ResolvedRequest) -> Result<Response> {
        let started = Instant::now();
        let mut hops = Vec::new();
        request
            .headers_mut()
            .entry(header::ACCEPT_ENCODING)
            .or_insert(HeaderValue::from_static(decode::ACCEPTED_ENCODINGS));
        loop {
            let response = self.exchange(&request, started)?;
            if self.redirects == Redirects::Follow
                && let Some(next) = redirect::next_request(&request, response.status(), response.headers())?
            {
                if hops.len() == MAX_REDIRECTS {
                    bail!("stopped after {MAX_REDIRECTS} redirects");
                }
                let masked_target = mask_url(&next.uri().to_string());
                hops.push(Hop { status: response.status(), masked_target });
                request = next;
                continue;
            }
            return self.finish(response, started, hops);
        }
    }

    fn exchange(&self, request: &ResolvedRequest, started: Instant) -> Result<http::Response<Body>> {
        let remaining = self.limits.timeout.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            return Err(self.describe(Error::Timeout(ureq::Timeout::Global)));
        }
        let (parts, body) = request.clone().into_parts();
        let result = match body {
            Some(body) => self.run(http::Request::from_parts(parts, body), remaining),
            None => self.run(http::Request::from_parts(parts, ()), remaining),
        };
        result.map_err(|error| self.describe(error))
    }

    fn run(
        &self,
        request: http::Request<impl ureq::AsSendBody>,
        timeout: Duration,
    ) -> Result<http::Response<Body>, Error> {
        let request = self.agent.configure_request(request).timeout_global(Some(timeout)).build();
        self.agent.run(request)
    }

    fn finish(&self, response: http::Response<Body>, started: Instant, hops: Vec<Hop>) -> Result<Response> {
        let limit = self.limits.max_response_bytes;
        let (parts, body) = response.into_parts();
        let body = read_up_to(body.into_reader(), limit)
            .map_err(|error| self.describe(Error::from(error)))?
            .ok_or_else(|| too_large(limit))?;
        let body = decode::decode(&parts.headers, body, limit)?;
        Ok(Response { status: parts.status, headers: parts.headers, body, duration: started.elapsed(), hops })
    }

    fn describe(&self, error: Error) -> anyhow::Error {
        match error {
            Error::Timeout(_) => anyhow!("timed out after {} s", self.limits.timeout.as_secs()),
            Error::HostNotFound => anyhow!("host not found"),
            // Kept as text so that a network error is never mistaken for a closed output pipe.
            other => anyhow!("request failed: {other}"),
        }
    }
}

fn too_large(limit: u64) -> anyhow::Error {
    anyhow!("response body is larger than {limit} bytes; raise --max-size to accept it")
}
