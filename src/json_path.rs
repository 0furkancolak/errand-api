//! A way to name one value inside a JSON document: `$.orders[0].id` or `$["odd name"]`.

use std::fmt;

use anyhow::{Context, Result, ensure};
use serde_json::Value;

const ROOT: char = '$';

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Step {
    Key(String),
    Index(usize),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct JsonPath(Vec<Step>);

impl JsonPath {
    pub fn parse(text: &str) -> Result<Self> {
        let (path, rest) = Self::parse_start(text.trim())?;
        ensure!(rest.is_empty(), "a JSON path must look like `$.orders[0].id`");
        Ok(path)
    }

    /// Reads a path and returns the text after it, which starts at the first space outside of quotes.
    pub fn parse_start(text: &str) -> Result<(Self, &str)> {
        let mut rest = text.strip_prefix(ROOT).context("a JSON path starts with `$`")?;
        let mut steps = Vec::new();
        loop {
            let (step, after) = if let Some(after) = rest.strip_prefix('.') {
                let end = after.find(|c: char| !is_name_character(c)).unwrap_or(after.len());
                ensure!(end > 0, "a name is expected after `.` in a JSON path");
                (Step::Key(after[..end].to_owned()), &after[end..])
            } else if let Some(after) = rest.strip_prefix('[') {
                parse_brackets(after)?
            } else {
                let ends_here = rest.is_empty() || rest.starts_with(char::is_whitespace);
                ensure!(ends_here, "a JSON path must look like `$.orders[0].id`");
                return Ok((Self(steps), rest.trim_start()));
            };
            steps.push(step);
            rest = after;
        }
    }

    pub fn find<'v>(&self, document: &'v Value) -> Option<&'v Value> {
        self.0.iter().try_fold(document, |value, step| match step {
            Step::Key(key) => value.as_object()?.get(key),
            Step::Index(index) => value.as_array()?.get(*index),
        })
    }

    pub fn child(&self, step: Step) -> Self {
        let mut steps = self.0.clone();
        steps.push(step);
        Self(steps)
    }

    /// The last name on the way, which tells what the value is about.
    pub fn last_key(&self) -> Option<&str> {
        self.0.iter().rev().find_map(|step| match step {
            Step::Key(key) => Some(key.as_str()),
            Step::Index(_) => None,
        })
    }
}

impl fmt::Display for JsonPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{ROOT}")?;
        for step in &self.0 {
            match step {
                Step::Key(key) if !key.is_empty() && key.chars().all(is_name_character) => {
                    write!(formatter, ".{key}")?;
                }
                Step::Key(key) => write!(formatter, "[{}]", Value::from(key.as_str()))?,
                Step::Index(index) => write!(formatter, "[{index}]")?,
            }
        }
        Ok(())
    }
}

/// The inside of `[0]` or `["name"]`, and the text after the bracket.
fn parse_brackets(text: &str) -> Result<(Step, &str)> {
    const HINT: &str = "brackets in a JSON path hold a number or a quoted name";
    if text.starts_with('"') {
        let mut names = serde_json::Deserializer::from_str(text).into_iter::<String>();
        let name = names.next().and_then(Result::ok).context(HINT)?;
        let rest = text[names.byte_offset()..].strip_prefix(']').context(HINT)?;
        return Ok((Step::Key(name), rest));
    }
    let (index, rest) = text.split_once(']').context(HINT)?;
    Ok((Step::Index(index.trim().parse().ok().context(HINT)?), rest))
}

fn is_name_character(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | '-')
}

#[cfg(test)]
mod tests;
