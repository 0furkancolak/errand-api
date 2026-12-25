//! What the large line at the top of the window understands.

use anyhow::{Context, Result};
use clap::ValueEnum;

use crate::curl::{self, Noted};
use crate::request::{Header, Method, SavedRequest};
use crate::template::starts_with_variable;

const CURL: &str = "curl";

#[derive(Debug, PartialEq)]
pub enum Input {
    /// Words to look for in the saved requests.
    Search,
    /// `POST {{base_url}}/users {"name": "Ada"}`, or only an address.
    Request,
    Curl,
}

pub fn recognize(line: &str) -> Input {
    let line = line.trim();
    let first = line.split_whitespace().next().unwrap_or_default();
    if first == CURL && line.len() > CURL.len() {
        Input::Curl
    } else if split_method(line).is_some_and(|(_, rest)| is_address(rest)) || is_address(line) {
        Input::Request
    } else {
        Input::Search
    }
}

/// Text after the address becomes the body.
pub fn read_request(line: &str) -> Result<Noted<SavedRequest>> {
    let line = line.trim();
    if recognize(line) == Input::Curl {
        return curl::import(&without_line_ends(line));
    }
    let (method, rest) = match split_method(line) {
        Some((method, rest)) => (Some(method), rest),
        None => (None, line),
    };
    let end = address_end(rest);
    let body = Some(rest[end..].trim()).filter(|body| !body.is_empty()).map(str::to_owned);
    let implied = if body.is_some() { Method::Post } else { Method::Get };
    // `curl` needs a header for this, but here nothing else can be meant.
    let is_json = body.as_deref().is_some_and(|body| serde_json::from_str::<serde_json::Value>(body).is_ok());
    let json_header = Header::try_from("Content-Type: application/json".to_owned())?;
    let request = SavedRequest {
        method: method.unwrap_or(implied),
        url: rest[..end].to_owned(),
        headers: is_json.then_some(json_header).into_iter().collect(),
        body,
        ..Default::default()
    };
    request.validate().context("cannot send this")?;
    Ok(Noted { value: request, notes: Vec::new() })
}

/// A name for a request that has none yet: `POST {{base_url}}/users/{{id}}?x=1` is `post-users`.
pub fn suggest_name(request: &SavedRequest) -> String {
    let path = request.url.split(['?', '#']).next().unwrap_or_default();
    let path = path.split_once("://").map_or(path, |(_, rest)| rest);
    let is_name = |part: &&str| part.starts_with(|c: char| c.is_ascii_alphabetic());
    // The first part is the host or the variable that stands for it.
    let last = path.split('/').skip(1).filter(is_name).last().unwrap_or("request");
    let plain: String =
        last.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).take(40).collect();
    format!("{}-{plain}", request.method).to_ascii_lowercase()
}

/// A field of one line turns the line ends of a pasted command into spaces, which leaves their
/// backslashes behind. Outside of quotes a backslash between spaces has no other meaning.
fn without_line_ends(command: &str) -> String {
    let mut quote = None;
    let mut previous = ' ';
    let mut cleaned = String::with_capacity(command.len());
    let mut characters = command.chars().peekable();
    while let Some(character) = characters.next() {
        let is_escaped = previous == '\\' && quote != Some('\'');
        match (quote, character) {
            (None, '"' | '\'') if !is_escaped => quote = Some(character),
            (Some(open), _) if open == character && !is_escaped => quote = None,
            _ => {}
        }
        let is_left_over = quote.is_none()
            && character == '\\'
            && previous.is_whitespace()
            && characters.peek().is_some_and(|next| next.is_whitespace());
        if !is_left_over {
            cleaned.push(character);
        }
        previous = if is_escaped || is_left_over { ' ' } else { character };
    }
    cleaned
}

fn split_method(line: &str) -> Option<(Method, &str)> {
    let (first, rest) = line.split_once(char::is_whitespace)?;
    Some((Method::from_str(first, true).ok()?, rest.trim_start()))
}

fn is_address(text: &str) -> bool {
    starts_with_variable(text) || text.starts_with("http://") || text.starts_with("https://")
}

/// The first space outside of `{{ name }}`.
fn address_end(text: &str) -> usize {
    let mut open = false;
    for (index, character) in text.char_indices() {
        if text[index..].starts_with("{{") {
            open = true;
        } else if text[index..].starts_with("}}") {
            open = false;
        } else if character.is_whitespace() && !open {
            return index;
        }
    }
    text.len()
}

#[cfg(test)]
mod tests;
