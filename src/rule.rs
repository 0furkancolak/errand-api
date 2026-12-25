//! What to look at in a response: values to keep and expectations to check.

mod capture;
mod expectation;

use std::fmt;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::Value;
use ureq::http::{HeaderMap, HeaderName, StatusCode};

use crate::json_path::JsonPath;
use crate::mask::{MASK, is_sensitive};

pub use capture::Capture;
pub use expectation::Expectation;

const LONGEST_SHOWN_VALUE: usize = 80;

/// The part of a response that a rule looks at.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Status,
    Time,
    Header(HeaderName),
    Json(JsonPath),
    Body,
}

/// A response with its body already read as JSON, when it is JSON.
pub struct Evidence<'r> {
    pub status: StatusCode,
    pub duration: Duration,
    pub headers: &'r HeaderMap,
    pub body: &'r [u8],
    json: Option<Value>,
}

/// What came out of one rule. The text never holds a value that looks secret.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub rule: String,
    pub verdict: Verdict,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Passed,
    Failed(String),
}

impl Check {
    pub fn has_passed(&self) -> bool {
        self.verdict == Verdict::Passed
    }
}

impl<'r> Evidence<'r> {
    pub fn new(status: StatusCode, duration: Duration, headers: &'r HeaderMap, body: &'r [u8]) -> Self {
        Self { status, duration, headers, body, json: serde_json::from_slice(body).ok() }
    }
}

impl Source {
    /// Reads a source and returns the text after it.
    fn parse_start(text: &str) -> Result<(Self, &str)> {
        let text = text.trim_start();
        let (kind, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
        let rest = rest.trim_start();
        Ok(match kind {
            "status" => (Self::Status, rest),
            "time" => (Self::Time, rest),
            "body" => (Self::Body, rest),
            "header" => {
                let (name, rest) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
                let name = HeaderName::from_bytes(name.as_bytes());
                (Self::Header(name.ok().context("a header name is expected after `header`")?), rest)
            }
            "json" => {
                let (path, rest) = JsonPath::parse_start(rest)?;
                (Self::Json(path), rest)
            }
            _ => bail!("start with `status`, `time`, `header NAME`, `json $.path` or `body`"),
        })
    }

    fn read(&self, evidence: &Evidence) -> Option<Value> {
        match self {
            Self::Status => Some(evidence.status.as_u16().into()),
            Self::Time => Some((evidence.duration.as_millis() as u64).into()),
            Self::Header(name) => {
                let value = evidence.headers.get(name)?;
                Some(String::from_utf8_lossy(value.as_bytes()).into_owned().into())
            }
            Self::Json(path) => path.find(evidence.json.as_ref()?).cloned(),
            Self::Body => std::str::from_utf8(evidence.body).ok().map(Value::from),
        }
    }

    fn is_secret(&self) -> bool {
        match self {
            Self::Header(name) => is_sensitive(name.as_str()),
            Self::Json(path) => path.last_key().is_some_and(is_sensitive),
            _ => false,
        }
    }

    /// The value for a message, short and without secrets.
    fn describe(&self, value: Option<&Value>) -> String {
        let Some(value) = value else { return "nothing".to_owned() };
        if self.is_secret() {
            return MASK.to_owned();
        }
        let text = value.to_string();
        let shown = &text[..text.floor_char_boundary(LONGEST_SHOWN_VALUE)];
        if shown.len() < text.len() { format!("{shown}…") } else { text }
    }
}

impl fmt::Display for Source {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Status => formatter.write_str("status"),
            Self::Time => formatter.write_str("time"),
            Self::Header(name) => write!(formatter, "header {name}"),
            Self::Json(path) => write!(formatter, "json {path}"),
            Self::Body => formatter.write_str("body"),
        }
    }
}

/// Strings are used as they are, everything else in its JSON form.
pub fn plain_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests;
