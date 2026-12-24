use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, bail};
use ureq::http::{HeaderMap, StatusCode};
use ureq::tls::{RootCerts, TlsConfig};
use ureq::{Agent, Body, Error};

use crate::limited_read::read_up_to;
use crate::request::ResolvedRequest;

const USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));

#[derive(Clone, Copy)]
pub struct Limits {
    /// Covers everything from the name lookup to the last byte of the body.
    pub timeout: Duration,
    pub max_response_bytes: u64,
}

pub struct Response {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
    pub duration: Duration,
}

pub fn send(request: ResolvedRequest, limits: Limits) -> Result<Response> {
    let started = Instant::now();
    let response = run(&agent(limits.timeout), request).map_err(|error| describe(error, limits))?;
    let (parts, body) = response.into_parts();
    let body = read_up_to(body.into_reader(), limits.max_response_bytes)
        .map_err(|error| describe(Error::from(error), limits))?;
    let Some(body) = body else {
        bail!(
            "response body is larger than {} bytes; raise --max-size to accept it",
            limits.max_response_bytes
        );
    };
    Ok(Response { status: parts.status, headers: parts.headers, body, duration: started.elapsed() })
}

fn agent(timeout: Duration) -> Agent {
    let tls = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build();
    Agent::config_builder()
        .tls_config(tls)
        .user_agent(USER_AGENT)
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        // Following a redirect could carry saved credentials to another host.
        .max_redirects(0)
        .max_redirects_will_error(false)
        .build()
        .into()
}

fn run(agent: &Agent, request: ResolvedRequest) -> Result<ureq::http::Response<Body>, Error> {
    let (parts, body) = request.into_parts();
    match body {
        Some(body) => agent.run(ureq::http::Request::from_parts(parts, body)),
        None => agent.run(ureq::http::Request::from_parts(parts, ())),
    }
}

fn describe(error: Error, limits: Limits) -> anyhow::Error {
    match error {
        Error::Timeout(_) => anyhow!("timed out after {} s", limits.timeout.as_secs()),
        Error::HostNotFound => anyhow!("host not found"),
        // Kept as text so that a network error is never mistaken for a closed output pipe.
        other => anyhow!("request failed: {other}"),
    }
}
