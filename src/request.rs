use std::num::NonZeroU16;

use anyhow::{Context, Result, bail, ensure};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use ureq::http::{self, HeaderName, HeaderValue, Uri, header};

use crate::env_file::Variables;
use crate::template;

/// These describe the size of the body, which only the transport knows.
const MANAGED_HEADERS: [HeaderName; 2] = [header::CONTENT_LENGTH, header::TRANSFER_ENCODING];

/// A request as written in its file, with variables still unreplaced.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedRequest {
    pub method: Method,
    pub url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<Header>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "UPPERCASE")]
#[value(rename_all = "UPPER")]
pub enum Method {
    Get,
    Head,
    Post,
    Put,
    Patch,
    Delete,
    Options,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Header {
    pub name: String,
    pub value: String,
}

/// Ready to send. The body is `None` only when no body should be announced at all.
pub type ResolvedRequest = http::Request<Option<String>>;

impl SavedRequest {
    /// Finds mistakes that do not depend on the values of the variables.
    pub fn validate(&self) -> Result<()> {
        template::check_syntax(&self.url).context("url")?;
        if let Some(url) = part_without_variables(&self.url) {
            parse_url(url)?;
        }
        for header in &self.headers {
            template::check_syntax(&header.value).with_context(|| format!("header {}", header.name))?;
        }
        if let Some(body) = &self.body {
            ensure!(self.method != Method::Head, "a HEAD request cannot have a body");
            template::check_syntax(body).context("body")?;
        }
        Ok(())
    }

    pub fn resolve(&self, variables: &Variables) -> Result<ResolvedRequest> {
        self.validate()?;
        let expand = |text: &str| template::expand(text, |name| variables.get(name));

        let url = parse_url(&expand(&self.url).context("url")?)?;
        let body = self.body.as_deref().map(expand).transpose().context("body")?;
        let mut request = http::Request::new(body.or_else(|| self.method.empty_body()));
        *request.method_mut() = self.method.into();
        *request.uri_mut() = url;
        for header in &self.headers {
            let in_header = || format!("header {}", header.name);
            let value = expand(&header.value).with_context(in_header)?;
            let value = HeaderValue::from_bytes(value.as_bytes()).with_context(in_header)?;
            request.headers_mut().append(parse_header_name(&header.name)?, value);
        }
        Ok(request)
    }
}

impl Method {
    /// Servers expect `Content-Length: 0` from these methods when there is nothing to send.
    fn empty_body(self) -> Option<String> {
        matches!(self, Self::Post | Self::Put | Self::Patch).then(String::new)
    }
}

impl From<Method> for http::Method {
    fn from(method: Method) -> Self {
        match method {
            Method::Get => Self::GET,
            Method::Head => Self::HEAD,
            Method::Post => Self::POST,
            Method::Put => Self::PUT,
            Method::Patch => Self::PATCH,
            Method::Delete => Self::DELETE,
            Method::Options => Self::OPTIONS,
        }
    }
}

impl TryFrom<String> for Header {
    type Error = anyhow::Error;

    /// Errors never repeat the line, because it may hold a secret.
    fn try_from(line: String) -> Result<Self> {
        let (name, value) = line.split_once(':').context("a header must look like `Name: value`")?;
        let value = value.trim();
        let parsed_name = parse_header_name(name)?;
        ensure!(!MANAGED_HEADERS.contains(&parsed_name), "header {name} is set automatically");
        HeaderValue::from_bytes(value.as_bytes()).with_context(|| format!("header {name}"))?;
        Ok(Self { name: name.to_owned(), value: value.to_owned() })
    }
}

impl From<Header> for String {
    fn from(header: Header) -> Self {
        format!("{}: {}", header.name, header.value)
    }
}

fn parse_header_name(name: &str) -> Result<HeaderName> {
    HeaderName::from_bytes(name.as_bytes()).ok().context("invalid header name before `:`")
}

/// The start of the address, once it is long enough to hold the whole host and port.
fn part_without_variables(url: &str) -> Option<&str> {
    let literal = template::literal_start(url);
    let after_scheme = literal.split_once("://").map_or(literal, |(_, rest)| rest);
    let is_whole_url = literal.len() == url.len();
    (is_whole_url || after_scheme.contains(['/', '?', '#'])).then_some(literal)
}

/// Errors never repeat the address, because a variable may have put a secret in it.
fn parse_url(url: &str) -> Result<Uri> {
    // Checked before parsing, because the parser gives the same vague error for all of these.
    let (scheme, rest) = url.split_once("://").unwrap_or_default();
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") {
        bail!("url must start with http:// or https://");
    }
    let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    ensure!(!authority.contains('@'), "url must not hold a password; use an Authorization header");
    ensure!(authority.is_ascii(), "url host must be ASCII; write an international name in its xn-- form");

    let uri: Uri =
        encode_non_ascii(url).parse().ok().context("url is not valid; spaces must be written as %20")?;
    let authority = uri.authority().context("url has no host")?;
    ensure!(!authority.host().is_empty(), "url has no host");
    check_port(&authority.as_str()[authority.host().len()..])?;
    Ok(uri)
}

/// Leaves ASCII alone, so an existing `%20` is not encoded twice.
fn encode_non_ascii(url: &str) -> String {
    let mut encoded = String::with_capacity(url.len());
    for byte in url.bytes() {
        if byte.is_ascii() {
            encoded.push(char::from(byte));
        } else {
            encoded += &format!("%{byte:02X}");
        }
    }
    encoded
}

/// The URL parser accepts a port it cannot use, and the request would then go to the default port.
fn check_port(after_host: &str) -> Result<()> {
    if after_host.is_empty() {
        return Ok(());
    }
    let port = after_host.strip_prefix(':').and_then(|port| port.parse::<NonZeroU16>().ok());
    ensure!(port.is_some(), "url has an invalid port; use a number from 1 to {}", u16::MAX);
    Ok(())
}

#[cfg(test)]
mod tests;
