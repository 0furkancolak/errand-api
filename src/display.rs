use std::io::{self, Write};

use serde_json::Value;

use crate::form::{FieldContent, FormField};
use crate::mask::{MASK, is_sensitive, mask_header, mask_url};
use crate::request::SavedRequest;
use crate::store::RequestName;
use crate::transport::Response;

const LONGEST_METHOD: usize = "OPTIONS".len();

#[derive(Clone, Copy, PartialEq)]
pub enum BodyTarget {
    Terminal,
    Pipe,
}

pub fn list_line(name: &RequestName, name_width: usize, request: &SavedRequest) -> String {
    let url = escape_controls(&mask_url(&request.url));
    let method = request.method.to_string();
    format!("{:name_width$}  {method:LONGEST_METHOD$}  {url}", name.as_str())
}

/// Shows the request as saved: a variable's value may be secret, so only its name appears.
pub fn request_summary(request: &SavedRequest) -> String {
    let url = escape_controls(&mask_url(&request.url));
    let mut summary = format!("> {} {url}\n", request.method);
    for field in &request.form {
        summary += &format!("> form {}\n", form_field(field));
    }
    for header in &request.headers {
        summary += &format!("> {}: {}\n", header.name, mask_header(&header.name, &header.value));
    }
    summary
}

pub fn response_summary(response: &Response) -> String {
    let mut summary = String::new();
    for hop in &response.hops {
        summary += &format!("< {}, continued at {}\n", hop.status, escape_controls(&hop.masked_target));
    }
    summary += &format!("< {}\n", status_line(response));
    for line in header_lines(response) {
        summary += &format!("< {line}\n");
    }
    summary
}

pub fn status_line(response: &Response) -> String {
    let milliseconds = response.duration.as_millis();
    format!("{} ({milliseconds} ms, {} bytes)", response.status, response.body.len())
}

/// The response headers, with secret values hidden.
pub fn header_lines(response: &Response) -> impl Iterator<Item = String> {
    response.headers.iter().map(|(name, value)| {
        let value = String::from_utf8_lossy(value.as_bytes());
        format!("{name}: {}", escape_controls(&mask_header(name.as_str(), &value)))
    })
}

fn form_field(field: &FormField) -> String {
    match &field.content {
        FieldContent::Text(text) if is_sensitive(&field.name) && !text.is_empty() => {
            format!("{}={MASK}", field.name)
        }
        _ => escape_controls(&String::from(field.clone())),
    }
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

pub fn pretty_json(body: &[u8]) -> Option<String> {
    let value: Value = serde_json::from_slice(body).ok()?;
    serde_json::to_string_pretty(&value).ok()
}

/// A server must not be able to send commands to the terminal.
pub fn escape_controls(text: &str) -> String {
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
