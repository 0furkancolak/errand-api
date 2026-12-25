use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use super::{Evidence, Source, plain_text};
use crate::template::is_variable_name;

const MAX_CAPTURED_BYTES: usize = 64 * 1024;

/// Keeps a part of the response as a variable: `token = json $.access_token`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Capture {
    pub name: String,
    pub source: Source,
}

impl Capture {
    pub fn read(&self, evidence: &Evidence) -> Result<String> {
        let value =
            self.source.read(evidence).with_context(|| format!("no {} in the response", self.source))?;
        let text = plain_text(&value);
        ensure!(text.len() <= MAX_CAPTURED_BYTES, "the value is larger than {MAX_CAPTURED_BYTES} bytes");
        Ok(text)
    }
}

impl TryFrom<String> for Capture {
    type Error = anyhow::Error;

    fn try_from(text: String) -> Result<Self> {
        let (name, source) = text.split_once('=').context("write it as `name = json $.path`")?;
        let name = name.trim();
        ensure!(is_variable_name(name), "invalid variable name; use letters, digits, `_`, `-` and `.`");
        let (source, rest) = Source::parse_start(source)?;
        ensure!(rest.is_empty(), "nothing is expected after `{source}`");
        Ok(Self { name: name.to_owned(), source })
    }
}

impl From<Capture> for String {
    fn from(capture: Capture) -> Self {
        format!("{} = {}", capture.name, capture.source)
    }
}
