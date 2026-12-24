use std::io::{self, Write};

use serde_json::Value;

use crate::mask::{mask_header, mask_url};
use crate::request::{Method, SavedRequest};
use crate::store::RequestName;
use crate::transport::Response;
use ureq::http;

const LONGEST_METHOD: usize = "OPTIONS".len();

#[derive(Clone, Copy, PartialEq)]
pub enum BodyTarget {
    Terminal,
    Pipe,
}

pub fn list_line(name: &RequestName, name_width: usize, request: &SavedRequest) -> String {
    let url = escape_controls(&mask_url(&request.url));
    let method = method_name(request.method);
    format!("{:name_width$}  {method:LONGEST_METHOD$}  {url}", name.as_str())
}

/// Shows the request as saved: a variable's value may be secret, so only its name appears.
pub fn write_request(out: &mut impl Write, request: &SavedRequest) -> io::Result<()> {
    let url = escape_controls(&mask_url(&request.url));
    writeln!(out, "> {} {url}", method_name(request.method))?;
    for header in &request.headers {
        writeln!(out, "> {}: {}", header.name, mask_header(&header.name, &header.value))?;
    }
    writeln!(out)
}

pub fn write_response_head(out: &mut impl Write, response: &Response) -> io::Result<()> {
    let milliseconds = response.duration.as_millis();
    writeln!(out, "< {} ({milliseconds} ms, {} bytes)", response.status, response.body.len())?;
    for (name, value) in &response.headers {
        let value = String::from_utf8_lossy(value.as_bytes());
        writeln!(out, "< {name}: {}", escape_controls(&mask_header(name.as_str(), &value)))?;
    }
    writeln!(out)
}

/// JSON is indented. Anything else goes to a pipe untouched and to a terminal only if it is safe text.
pub fn write_body(out: &mut impl Write, body: &[u8], target: BodyTarget) -> io::Result<()> {
    if body.is_empty() {
        return Ok(());
    }
    let pretty = pretty_json(body);
    match (target, pretty) {
        (BodyTarget::Pipe, Some(json)) => writeln!(out, "{json}")?,
        (BodyTarget::Pipe, None) => out.write_all(body)?,
        (BodyTarget::Terminal, Some(json)) => writeln!(out, "{}", escape_controls(&json))?,
        (BodyTarget::Terminal, None) => match std::str::from_utf8(body) {
            Ok(text) => writeln!(out, "{}", escape_controls(&text.replace("\r\n", "\n")))?,
            Err(_) => writeln!(out, "[binary body not shown; redirect the output to a file to keep it]")?,
        },
    }
    out.flush()
}

fn method_name(method: Method) -> String {
    http::Method::from(method).to_string()
}

fn pretty_json(body: &[u8]) -> Option<String> {
    let value: Value = serde_json::from_slice(body).ok()?;
    serde_json::to_string_pretty(&value).ok()
}

/// A server must not be able to send commands to the terminal.
fn escape_controls(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_control() && !matches!(character, '\n' | '\t') {
            escaped.extend(character.escape_default());
        } else {
            escaped.push(character);
        }
    }
    escaped
}

#[cfg(test)]
mod tests;
