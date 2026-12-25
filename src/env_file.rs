use std::collections::HashMap;
use std::fs::File;
use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::limited_read::read_text;
use crate::template::is_variable_name;

const MAX_ENV_FILE_BYTES: u64 = 1024 * 1024;
const QUOTES: [char; 2] = ['"', '\''];

#[derive(Clone, Default)]
pub struct Variables(HashMap<String, String>);

impl Variables {
    pub fn load(path: &Path) -> Result<Self> {
        File::open(path)
            .map_err(Into::into)
            .and_then(|file| read_text(file, MAX_ENV_FILE_BYTES))
            .and_then(|text| Self::parse(&text))
            .with_context(|| format!("cannot read environment file {}", path.display()))
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(name, value)| (name.as_str(), value.as_str()))
    }

    pub fn set(&mut self, name: &str, value: &str) {
        self.0.insert(name.to_owned(), value.to_owned());
    }

    /// Errors mention only the line number, because the line may hold a secret.
    pub fn parse(text: &str) -> Result<Self> {
        let mut values = HashMap::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let number = index + 1;
            let (name, value) =
                line.split_once('=').with_context(|| format!("line {number}: expected NAME=value"))?;
            let name = without_export(name.trim());
            if !is_variable_name(name) {
                bail!("line {number}: invalid variable name");
            }
            if values.insert(name.to_owned(), parse_value(value).to_owned()).is_some() {
                bail!("line {number}: `{name}` is defined twice");
            }
        }
        Ok(Self(values))
    }
}

/// Lines are often copied from shell files, where they start with `export`.
fn without_export(name: &str) -> &str {
    match name.strip_prefix("export") {
        Some(rest) if rest.starts_with(char::is_whitespace) => rest.trim_start(),
        _ => name,
    }
}

fn parse_value(text: &str) -> &str {
    quoted_value(text.trim_start()).unwrap_or_else(|| without_comment(text))
}

/// The closing quote is the first one with nothing but a comment after it.
fn quoted_value(text: &str) -> Option<&str> {
    let quote = text.chars().next().filter(|first| QUOTES.contains(first))?;
    let inner = &text[quote.len_utf8()..];
    inner.match_indices(quote).find_map(|(end, _)| {
        let after = &inner[end + quote.len_utf8()..];
        without_comment(after).is_empty().then_some(&inner[..end])
    })
}

/// A `#` starts a comment only after a space, so `color=#fff` and `url=/a#b` keep theirs.
fn without_comment(text: &str) -> &str {
    let comment = text.match_indices('#').find(|(start, _)| text[..*start].ends_with(char::is_whitespace));
    comment.map_or(text, |(start, _)| &text[..start]).trim()
}

#[cfg(test)]
mod tests;
