//! What the response side of the window shows, from sending to the answer.

use std::path::PathBuf;

use anyhow::Result;

use crate::display::{escape_controls, header_lines, pretty_json, status_line};
use crate::request::SavedRequest;
use crate::transport::{Client, Response};
use crate::workspace::Workspace;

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
    Answered(Answer),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ticket(u64);

#[derive(Debug)]
pub struct Answer {
    pub status: String,
    pub outcome: Outcome,
    /// Redirects that were followed, and remarks about the body.
    pub notes: Vec<String>,
    pub headers: String,
    pub shown_body: String,
    /// The whole body as text, or `None` when it is binary.
    pub full_body: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome {
    Success,
    Redirect,
    Error,
}

impl Exchange {
    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn is_running(&self) -> bool {
        matches!(self.state, State::Running(_))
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
            Ok(answer) => State::Answered(answer),
            Err(error) => State::Failed(format!("{error:#}")),
        };
        true
    }

    pub fn cancel(&mut self) {
        if let State::Running(client) = &self.state {
            client.cancel();
            self.state = State::Cancelled;
        }
    }

    pub fn clear(&mut self) {
        self.cancel();
        self.state = State::Idle;
    }
}

/// Everything that may take time: reading files, waiting for the server and formatting.
pub fn perform(
    client: &Client,
    workspace: &Workspace,
    env: Option<PathBuf>,
    request: &SavedRequest,
) -> Result<Answer> {
    let variables = workspace.load_variables(env.as_deref())?;
    let response = client.send(request.resolve(&variables)?)?;
    Ok(Answer::from(&response))
}

impl From<&Response> for Answer {
    fn from(response: &Response) -> Self {
        let hops = response.hops.iter();
        let mut notes: Vec<String> =
            hops.map(|hop| format!("{}, continued at {}", hop.status, hop.masked_target)).collect();
        let full_body = pretty_json(&response.body)
            .or_else(|| String::from_utf8(response.body.clone()).ok())
            .map(|text| text.replace("\r\n", "\n"));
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
            status: status_line(response),
            outcome: Outcome::from(response.status),
            notes,
            headers: header_lines(response).collect::<Vec<_>>().join("\n"),
            shown_body,
            full_body,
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
