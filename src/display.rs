use std::io::{self, Write};

use serde_json::Value;

use crate::form::{FieldContent, FormField};
use crate::mask::{MASK, is_sensitive, mask_header, mask_url};
use crate::request::SavedRequest;
use crate::rule::{Check, Verdict};
use crate::store::RequestName;
use crate::transport::{Response, Timing};

pub const PASSED: &str = "ok  ";
pub const FAILED: &str = "FAIL";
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
    if let Some(auth) = &request.auth {
        // Its secret is always the name of a variable.
        summary += &format!("> auth {}\n", escape_controls(&String::from(auth.clone())));
    }
    if request.graphql.is_some() {
        summary += "> graphql query\n";
    }
    summary
}

pub fn response_summary(response: &Response) -> String {
    let mut summary = String::new();
    for hop in &response.hops {
        summary += &format!("< {}, continued at {}\n", hop.status, escape_controls(&hop.masked_target));
    }
    summary += &format!("< {}\n", status_line(response));
    summary += &format!("< time: {}\n", timing_line(&response.timing));
    for line in header_lines(response) {
        summary += &format!("< {line}\n");
    }
    summary
}

pub fn status_line(response: &Response) -> String {
    let milliseconds = response.timing.total().as_millis();
    format!("{} ({milliseconds} ms, {} bytes)", response.status, response.body.len())
}

fn timing_line(timing: &Timing) -> String {
    let steps =
        [("connect", timing.connect), ("first byte", timing.first_byte), ("download", timing.download)];
    let redirects = Some(("redirects", timing.redirects)).filter(|(_, time)| !time.is_zero());
    let steps = redirects.into_iter().chain(steps);
    steps.map(|(name, time)| format!("{name} {} ms", time.as_millis())).collect::<Vec<_>>().join(", ")
}

/// One line for each checked rule and each captured value. Values are not shown, as they may be secret.
pub fn rule_lines(checks: &[Check], captured: &[(String, String)]) -> String {
    let checks = checks.iter().map(|check| match &check.verdict {
        Verdict::Passed => format!("{PASSED} {}", check.rule),
        Verdict::Failed(reason) => format!("{FAILED} {}: {reason}", check.rule),
    });
    let captured = captured.iter().map(|(name, _)| format!("= captured {{{{{name}}}}}"));
    checks.chain(captured).map(|line| escape_controls(&line) + "\n").collect()
}

/// The response headers, with secret values hidden.
pub fn header_lines(response: &Response) -> impl Iterator<Item = String> {
    response
        .headers
        .iter()
        .map(|(name, value)| header_line(name.as_str(), &String::from_utf8_lossy(value.as_bytes())))
}

pub fn header_line(name: &str, value: &str) -> String {
    format!("{name}: {}", escape_controls(&mask_header(name, value)))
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
