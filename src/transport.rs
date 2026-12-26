mod clock;
mod decode;
mod redirect;

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, bail};
use ureq::http::{HeaderMap, HeaderValue, StatusCode, header};
use ureq::tls::{RootCerts, TlsConfig};
use ureq::unversioned::resolver::DefaultResolver;
use ureq::unversioned::transport::{Connector, DefaultConnector};
use ureq::{Agent, Body, Error, http};

use self::clock::ConnectClock;
pub use self::clock::Timing;
use crate::cookies::CookieJar;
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
    pub timing: Timing,
    /// The redirects that were followed to get here.
    pub hops: Vec<Hop>,
}

pub struct Hop {
    pub status: StatusCode,
    pub masked_target: String,
}

/// Shared by all requests of a session.
pub type SharedCookies = Arc<Mutex<CookieJar>>;

#[derive(Clone)]
pub struct Client {
    agent: Agent,
    clock: ConnectClock,
    cookies: Option<SharedCookies>,
    limits: Limits,
    redirects: Redirects,
}

impl Client {
    pub fn new(limits: Limits, redirects: Redirects) -> Self {
        let tls = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build();
        let config = Agent::config_builder()
            .tls_config(tls)
            .user_agent(USER_AGENT)
            .http_status_as_error(false)
            // Redirects are followed here instead, where private headers can be held back.
            .max_redirects(0)
            .max_redirects_will_error(false)
            // A redirect may come from a server that closes right after it, so nothing is reused.
            .max_idle_connections(0)
            .build();
        let clock = ConnectClock::default();
        let connector = DefaultConnector::new().chain(clock.clone());
        let agent = Agent::with_parts(config, connector, DefaultResolver::default());
        Self { agent, clock, cookies: None, limits, redirects }
    }

    /// Without this, cookies that servers set are ignored.
    pub fn with_cookies(mut self, cookies: Option<SharedCookies>) -> Self {
        self.cookies = cookies;
        self
    }

    /// Closes the connection, so that a `send` running on another thread fails at once. On Windows a
    /// `send` that already waits for data fails when the server closes its side, or at the time limit.
    #[cfg(feature = "gui")]
    pub fn cancel(&self) {
        self.agent.clone().shutdown();
    }

    pub fn send(&self, mut request: ResolvedRequest) -> Result<Response> {
        let started = Instant::now();
        let mut began = started;
        let mut hops = Vec::new();
        request
            .headers_mut()
            .entry(header::ACCEPT_ENCODING)
            .or_insert(HeaderValue::from_static(decode::ACCEPTED_ENCODINGS));
        loop {
            let response = self.exchange(&request, started)?;
            let answered = Instant::now();
            self.keep_cookies(&request, response.headers());
            if self.redirects == Redirects::Follow
                && let Some(next) = redirect::next_request(&request, response.status(), response.headers())?
            {
                if hops.len() == MAX_REDIRECTS {
                    bail!("stopped after {MAX_REDIRECTS} redirects");
                }
                let masked_target = mask_url(&next.uri().to_string());
                hops.push(Hop { status: response.status(), masked_target });
                request = next;
                began = Instant::now();
                continue;
            }
            let (parts, body) = self.read_body(response)?;
            let timing = Timing::new(started, began, self.clock.last_connected(), answered);
            return Ok(Response { status: parts.status, headers: parts.headers, body, timing, hops });
        }
    }

    fn exchange(&self, request: &ResolvedRequest, started: Instant) -> Result<http::Response<Body>> {
        let remaining = self.limits.timeout.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            return Err(self.describe(Error::Timeout(ureq::Timeout::Global)));
        }
        let mut request = request.clone();
        self.add_cookies(&mut request);
        let (parts, body) = request.into_parts();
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

    fn read_body(&self, response: http::Response<Body>) -> Result<(http::response::Parts, Vec<u8>)> {
        let limit = self.limits.max_response_bytes;
        let (parts, body) = response.into_parts();
        let body = read_up_to(body.into_reader(), limit)
            .map_err(|error| self.describe(Error::from(error)))?
            .ok_or_else(|| too_large(limit))?;
        let body = decode::decode(&parts.headers, body, limit)?;
        Ok((parts, body))
    }

    fn keep_cookies(&self, request: &ResolvedRequest, headers: &HeaderMap) {
        if let Some(cookies) = &self.cookies {
            cookies.lock().unwrap_or_else(PoisonError::into_inner).store(request.uri(), headers);
        }
    }

    /// A `Cookie` header in the request itself wins over the kept ones.
    fn add_cookies(&self, request: &mut ResolvedRequest) {
        let Some(cookies) = &self.cookies else { return };
        let kept = cookies.lock().unwrap_or_else(PoisonError::into_inner).header_for(request.uri());
        if let Some(kept) = kept {
            request.headers_mut().entry(header::COOKIE).or_insert(kept);
        }
    }

    fn describe(&self, error: Error) -> anyhow::Error {
        match error {
            Error::Timeout(_) => anyhow!("timed out after {} s", self.limits.timeout.as_secs()),
            Error::HostNotFound => anyhow!("host not found"),
            // Kept as text so that a network error is never mistaken for a closed output pipe.
            other => anyhow!("request failed: {}", readable(&other.to_string())),
        }
    }
}

/// The TLS library writes the words of macOS about a certificate as debug output.
fn readable(error: &str) -> String {
    let Some((_, reason)) = error.split_once("invalid peer certificate: ") else { return error.to_owned() };
    let words = reason.strip_prefix("Other(OtherError(\"").and_then(|words| words.strip_suffix("\"))"));
    format!("the certificate of the server was not accepted: {}", words.unwrap_or(reason))
}

fn too_large(limit: u64) -> anyhow::Error {
    anyhow!("response body is larger than {limit} bytes; raise --max-size to accept it")
}

#[cfg(test)]
mod tests;
