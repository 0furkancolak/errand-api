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
        if template::has_variables(&self.url) {
            template::check_syntax(&self.url).context("url")?;
        } else {
            parse_url(&self.url)?;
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

/// Errors never repeat the address, because a variable may have put a secret in it.
fn parse_url(url: &str) -> Result<Uri> {
    let uri: Uri = url.parse().ok().context("url is not valid; spaces must be written as %20")?;
    if !matches!(uri.scheme_str(), Some("http" | "https")) {
        bail!("url must start with http:// or https://");
    }
    let authority = uri.authority().context("url has no host")?;
    ensure!(!authority.host().is_empty(), "url has no host");
    ensure!(!authority.as_str().contains('@'), "url must not hold a password; use an Authorization header");
    Ok(uri)
}

#[cfg(test)]
mod tests;
