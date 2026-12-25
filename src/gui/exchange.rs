//! What the response side of the window shows, from sending to the answer.

use std::time::Duration;

use anyhow::Result;
use serde_json::Value;

use super::json_tree::JsonTree;
use crate::display::{escape_controls, header_lines, pretty_json};
use crate::env_file::Variables;
use crate::history::{Entry, History};
use crate::request::SavedRequest;
use crate::rule::Check;
use crate::runner;
use crate::store::RequestName;
use crate::transport::{Client, Response, Timing};

/// More text than this makes the editor slow. Copying still takes the whole body.
const MAX_SHOWN_BYTES: usize = 1024 * 1024;
/// Very long lines are slow to draw, so they are broken up for display.
const MAX_SHOWN_LINE: usize = 2000;

#[derive(Default)]
pub struct Exchange {
    state: State,
    /// Tells a late answer to an earlier request apart from the one that is awaited.
    latest: u64,
}

#[derive(Default)]
pub enum State {
    #[default]
    Idle,
    Running(Client),
    Cancelled,
    Failed(String),
    Answered(Box<Answer>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ticket(u64);

#[derive(Debug)]
pub struct Answer {
    /// The code with its name, like `200 OK`.
    pub status: String,
    pub duration: String,
    pub size: String,
    pub outcome: Outcome,
    /// Redirects that were followed, and remarks about the body.
    pub notes: Vec<String>,
    pub headers: String,
    pub shown_body: String,
    pub body_kind: BodyKind,
    /// The whole body as text, or `None` when it is binary.
    pub full_body: Option<String>,
    pub document: Option<Value>,
    pub tree: JsonTree,
    pub timing: Timing,
    pub checks: Vec<Check>,
    /// The names of the values that were kept.
    pub captured: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome {
    Success,
    Redirect,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BodyKind {
    Json,
    Text,
    Binary,
}

impl Answer {
    /// The status without its name.
    pub fn code(&self) -> &str {
        self.status.split_whitespace().next().unwrap_or_default()
    }

    pub fn has_failed_checks(&self) -> bool {
        self.checks.iter().any(|check| !check.has_passed())
    }
}

/// A few words about an error, to stand above the reason itself.
pub fn failure_heading(error: &str) -> &'static str {
    const HEADINGS: [(&str, &str); 9] = [
        ("timed out", "Timed out"),
        ("certificate of the server", "Certificate not accepted"),
        ("host not found", "Server not found"),
        ("failed to lookup address", "Server not found"),
        ("Connection refused", "No connection"),
        ("disconnected", "Connection lost"),
        ("raise --max-size", "Response too large"),
        ("unknown variable", "Not sent, a value is missing"),
        ("url ", "Not sent, the address is not valid"),
    ];
    let found = HEADINGS.iter().find(|(words, _)| error.contains(words));
    found.map_or("Request failed", |(_, heading)| heading)
}

impl Exchange {
    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn is_running(&self) -> bool {
        matches!(self.state, State::Running(_))
    }

    pub fn answer_mut(&mut self) -> Option<&mut Answer> {
        match &mut self.state {
            State::Answered(answer) => Some(answer),
            _ => None,
        }
    }

    pub fn answer(&self) -> Option<&Answer> {
        match &self.state {
            State::Answered(answer) => Some(answer),
            _ => None,
        }
    }

    pub fn start(&mut self, client: Client) -> Ticket {
        self.cancel();
        self.latest += 1;
        self.state = State::Running(client);
        Ticket(self.latest)
    }

    /// Returns whether the result was the awaited one.
    pub fn finish(&mut self, ticket: Ticket, result: Result<Answer>) -> bool {
        if ticket != Ticket(self.latest) || !self.is_running() {
            return false;
        }
        self.state = match result {
            Ok(answer) => State::Answered(Box::new(answer)),
            Err(error) => State::Failed(format!("{error:#}")),
        };
        true
    }

    /// The request could not even be sent.
    pub fn fail(&mut self, error: &anyhow::Error) {
        self.cancel();
        self.state = State::Failed(format!("{error:#}"));
    }

    pub fn cancel(&mut self) {
        if let State::Running(client) = &self.state {
            client.cancel();
            self.state = State::Cancelled;
        }
    }
}

/// In a run an error status counts as a failure, as it does for `run`.
#[derive(Clone, Copy, PartialEq)]
pub enum Purpose {
    Single,
    Run,
}

/// One request with all that sending it needs.
pub struct Job {
    pub client: Client,
    pub variables: Variables,
    pub request: SavedRequest,
    pub purpose: Purpose,
    /// Where to keep the response, when it belongs to a saved request.
    pub history: Option<(History, RequestName)>,
}

pub struct Finished {
    pub answer: Answer,
    pub captured: Vec<(String, String)>,
}

impl Job {
    /// Everything that may take time: reading files, waiting for the server and formatting.
    pub fn perform(&self) -> Result<Finished> {
        let performed = runner::perform(&self.client, &self.variables, &self.request)?;
        let mut answer = Answer::from(&performed.response);
        answer.checks = performed.checks;
        if self.purpose == Purpose::Run {
            answer.checks.extend(runner::check_error_status(&self.request, &performed.response));
        }
        answer.captured = performed.captured.iter().map(|(name, _)| name.clone()).collect();
        if let Some((history, name)) = &self.history
            && let Err(error) = history.record(name, Entry::new(&performed.response, &performed.secrets))
        {
            answer.notes.push(format!("{error:#}"));
        }
        Ok(Finished { answer, captured: performed.captured })
    }
}

impl From<&Response> for Answer {
    fn from(response: &Response) -> Self {
        let hops = response.hops.iter();
        let mut notes: Vec<String> =
            hops.map(|hop| format!("{}, continued at {}", hop.status, hop.masked_target)).collect();
        let (body_kind, full_body) = read_body(&response.body);
        let document: Option<Value> = serde_json::from_slice(&response.body).ok();
        let tree = document.as_ref().map(JsonTree::new).unwrap_or_default();
        if tree.is_cut() {
            notes.push("The tree shows only the first part; the text tab has more".to_owned());
        }
        let shown_body = match &full_body {
            Some(text) => {
                let shown = first_bytes(text, MAX_SHOWN_BYTES);
                if shown.len() < text.len() {
                    notes.push("Only the first part of the body is shown; Copy takes all of it".to_owned());
                }
                break_long_lines(&escape_controls(shown))
            }
            None => {
                notes.push(
                    "The body is not text; send it from the command line to keep it in a file".to_owned(),
                );
                String::new()
            }
        };
        Self {
            status: response.status.to_string(),
            duration: format_duration(response.timing.total()),
            size: format_size(response.body.len()),
            outcome: Outcome::from(response.status),
            notes,
            headers: header_lines(response).collect::<Vec<_>>().join("\n"),
            shown_body,
            body_kind,
            full_body,
            document,
            tree,
            timing: response.timing,
            checks: Vec::new(),
            captured: Vec::new(),
        }
    }
}

impl From<ureq::http::StatusCode> for Outcome {
    fn from(status: ureq::http::StatusCode) -> Self {
        if status.is_client_error() || status.is_server_error() {
            Self::Error
        } else if status.is_redirection() {
            Self::Redirect
        } else {
            Self::Success
        }
    }
}

fn read_body(body: &[u8]) -> (BodyKind, Option<String>) {
    if let Some(json) = pretty_json(body) {
        return (BodyKind::Json, Some(json));
    }
    match String::from_utf8(body.to_vec()) {
        Ok(text) => (BodyKind::Text, Some(text.replace("\r\n", "\n"))),
        Err(_) => (BodyKind::Binary, None),
    }
}

pub fn format_duration(duration: Duration) -> String {
    if duration < Duration::from_secs(1) {
        format!("{} ms", duration.as_millis())
    } else {
        format!("{:.2} s", duration.as_secs_f64())
    }
}

pub fn format_size(bytes: usize) -> String {
    const KILOBYTE: usize = 1000;
    const MEGABYTE: usize = 1000 * KILOBYTE;
    if bytes < KILOBYTE {
        format!("{bytes} B")
    } else if bytes < MEGABYTE {
        format!("{:.1} KB", bytes as f64 / KILOBYTE as f64)
    } else {
        format!("{:.1} MB", bytes as f64 / MEGABYTE as f64)
    }
}

fn first_bytes(text: &str, limit: usize) -> &str {
    &text[..text.floor_char_boundary(limit)]
}

fn break_long_lines(text: &str) -> String {
    if text.lines().all(|line| line.len() <= MAX_SHOWN_LINE) {
        return text.to_owned();
    }
    let mut broken = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let mut rest = line;
        while rest.trim_end_matches('\n').len() > MAX_SHOWN_LINE {
            let (part, after) = rest.split_at(rest.floor_char_boundary(MAX_SHOWN_LINE));
            broken.push_str(part);
            broken.push('\n');
            rest = after;
        }
        broken.push_str(rest);
    }
    broken
}

#[cfg(test)]
mod tests;
