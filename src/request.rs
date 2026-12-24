use std::fmt;

use anyhow::{Context, Result, ensure};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use ureq::http::{self, HeaderName, HeaderValue, header};

use crate::address::parse_url;
use crate::env_file::Variables;
use crate::form::{self, FormField};
use crate::mask::is_sensitive;
use crate::template;

/// These describe the size of the body, which only the transport knows.
const MANAGED_HEADERS: [HeaderName; 2] = [header::CONTENT_LENGTH, header::TRANSFER_ENCODING];

/// A request as written in its file, with variables still unreplaced.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedRequest {
    pub method: Method,
    pub url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<Header>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// Sent as `multipart/form-data` in place of a body.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub form: Vec<FormField>,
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
/// Header values that may be secret are marked with `HeaderValue::set_sensitive`.
pub type ResolvedRequest = http::Request<Option<Vec<u8>>>;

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
        self.validate_form()
    }

    fn validate_form(&self) -> Result<()> {
        if self.form.is_empty() {
            return Ok(());
        }
        ensure!(self.method != Method::Head, "a HEAD request cannot have a form");
        ensure!(self.body.is_none(), "a request can have a body or a form, not both");
        let sets_type = self.headers.iter().any(|header| header.is(&header::CONTENT_TYPE));
        ensure!(!sets_type, "header Content-Type is set automatically for a form");
        self.form.iter().try_for_each(FormField::check_syntax)
    }

    /// Replaces the variables and reads the files of a form.
    pub fn resolve(&self, variables: &Variables) -> Result<ResolvedRequest> {
        self.validate()?;
        let expand = |text: &str| template::expand(text, |name| variables.get(name));

        let url = parse_url(&expand(&self.url).context("url")?)?;
        let body = self.body.as_deref().map(expand).transpose().context("body")?;
        let body = body.map(String::into_bytes).or_else(|| self.method.empty_body());
        let mut request = http::Request::new(body);
        *request.method_mut() = self.method.into();
        *request.uri_mut() = url;
        for header in &self.headers {
            let in_header = || format!("header {}", header.name);
            let value = expand(&header.value).with_context(in_header)?;
            let mut value = HeaderValue::from_bytes(value.as_bytes()).with_context(in_header)?;
            value.set_sensitive(is_sensitive(&header.name) || template::has_variables(&header.value));
            request.headers_mut().append(parse_header_name(&header.name)?, value);
        }
        if !self.form.is_empty() {
            let encoded = form::encode(&self.form, expand)?;
            let content_type = HeaderValue::from_str(&encoded.content_type)?;
            request.headers_mut().insert(header::CONTENT_TYPE, content_type);
            *request.body_mut() = Some(encoded.body);
        }
        Ok(request)
    }
}

impl Method {
    /// Servers expect `Content-Length: 0` from these methods when there is nothing to send.
    fn empty_body(self) -> Option<Vec<u8>> {
        matches!(self, Self::Post | Self::Put | Self::Patch).then(Vec::new)
    }
}

impl fmt::Display for Method {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(http::Method::from(*self).as_str())
    }
}

impl Header {
    pub fn is(&self, name: &HeaderName) -> bool {
        self.name.eq_ignore_ascii_case(name.as_str())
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

#[cfg(test)]
mod tests;
