//! Writes a saved request as a program. Variables become environment variables of that program.

mod javascript;
mod python;
mod rust;
pub mod secrets;

use anyhow::Result;
use clap::ValueEnum;

use crate::curl::{self, Noted};
use crate::request::SavedRequest;
use crate::template::{self, Segment, Variable};

#[derive(Debug, Clone, Copy, Default, PartialEq, ValueEnum)]
pub enum Language {
    #[default]
    Curl,
    /// JavaScript with fetch
    Fetch,
    /// Python with requests
    Python,
    /// Rust with reqwest
    Rust,
}

pub fn generate(request: &SavedRequest, language: Language) -> Result<Noted<String>> {
    let write = match language {
        Language::Curl => return curl::export(request),
        Language::Fetch => javascript::write,
        Language::Python => python::write,
        Language::Rust => rust::write,
    };
    let mut notes = Vec::new();
    let request = secrets::hide(request.to_plain()?, &mut notes);
    let value = write(&request, &mut notes)?;
    Ok(Noted { value, notes })
}

/// The pieces of a text as expressions: empty literals are left out, but one piece always remains.
fn pieces(
    text: &str,
    literal: impl Fn(&str) -> String,
    variable: impl Fn(Variable) -> String,
) -> Result<Vec<String>> {
    let segments = template::parse(text)?;
    let mut pieces: Vec<String> = segments
        .into_iter()
        .filter(|segment| *segment != Segment::Literal(""))
        .map(|segment| match segment {
            Segment::Literal(text) => literal(text),
            Segment::Variable(name) => variable(name),
        })
        .collect();
    if pieces.is_empty() {
        pieces.push(literal(""));
    }
    Ok(pieces)
}

/// JSON strings are also valid in JavaScript and Python.
fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

#[cfg(test)]
mod tests;
