use std::collections::HashMap;
use std::fs::File;
use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::limited_read::read_text;
use crate::template::is_variable_name;

const MAX_ENV_FILE_BYTES: u64 = 1024 * 1024;
const QUOTES: [char; 2] = ['"', '\''];

#[derive(Default)]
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

    /// Errors mention only the line number, because the line may hold a secret.
    fn parse(text: &str) -> Result<Self> {
        let mut values = HashMap::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let number = index + 1;
            let (name, value) =
                line.split_once('=').with_context(|| format!("line {number}: expected NAME=value"))?;
            let name = name.trim();
            if !is_variable_name(name) {
                bail!("line {number}: invalid variable name");
            }
            if values.insert(name.to_owned(), unquote(value.trim()).to_owned()).is_some() {
                bail!("line {number}: `{name}` is defined twice");
            }
        }
        Ok(Self(values))
    }
}

fn unquote(value: &str) -> &str {
    QUOTES.iter().find_map(|&quote| value.strip_prefix(quote)?.strip_suffix(quote)).unwrap_or(value)
}

#[cfg(test)]
mod tests;
