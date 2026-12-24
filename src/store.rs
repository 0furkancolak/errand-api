use std::fmt;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail, ensure};

use crate::limited_read::read_text;
use crate::private_file;
use crate::request::SavedRequest;

pub const MAX_REQUEST_FILE_BYTES: u64 = 10 * 1024 * 1024;
const MAX_NAME_LENGTH: usize = 64;
const EXTENSION: &str = "toml";

/// A name that is safe to use as a file name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RequestName(String);

impl RequestName {
    pub fn parse(name: &str) -> Result<Self> {
        let valid = name.len() <= MAX_NAME_LENGTH
            && name.starts_with(|c: char| c.is_ascii_alphanumeric())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        ensure!(
            valid,
            "invalid request name; use up to {MAX_NAME_LENGTH} letters, digits, `-`, `_` and `.`, \
             starting with a letter or digit"
        );
        Ok(Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RequestName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum IfExists {
    Fail,
    Replace,
}

impl IfExists {
    pub fn from_force(force: bool) -> Self {
        if force { Self::Replace } else { Self::Fail }
    }
}

/// Keeps each request in its own `requests/<name>.toml` file.
pub struct RequestStore {
    folder: PathBuf,
}

impl RequestStore {
    pub fn new(dir: &Path) -> Self {
        Self { folder: dir.join("requests") }
    }

    pub fn save(&self, name: &RequestName, request: &SavedRequest, if_exists: IfExists) -> Result<PathBuf> {
        let path = self.path_of(name);
        if if_exists == IfExists::Fail && path.try_exists()? {
            bail!("request `{name}` already exists; pass --force to replace it");
        }
        let text = toml::to_string_pretty(request)?;
        ensure!(
            text.len() as u64 <= MAX_REQUEST_FILE_BYTES,
            "request is larger than {MAX_REQUEST_FILE_BYTES} bytes"
        );
        private_file::create_dir(&self.folder)
            .and_then(|()| private_file::write_atomically(&path, &text))
            .with_context(|| format!("cannot write {}", path.display()))?;
        Ok(path)
    }

    pub fn load(&self, name: &RequestName) -> Result<SavedRequest> {
        let path = self.path_of(name);
        let file = File::open(&path).map_err(|error| describe(error, name))?;
        read_text(file, MAX_REQUEST_FILE_BYTES)
            .and_then(|text| parse(&text))
            .with_context(|| format!("cannot read {}", path.display()))
    }

    /// Saves under a new name first, so that an interruption leaves two copies and never none.
    pub fn rename(&self, from: &RequestName, to: &RequestName, request: &SavedRequest) -> Result<PathBuf> {
        let path = self.save(to, request, IfExists::Fail)?;
        self.delete(from)?;
        Ok(path)
    }

    pub fn delete(&self, name: &RequestName) -> Result<()> {
        fs::remove_file(self.path_of(name)).map_err(|error| describe(error, name))
    }

    pub fn names(&self) -> Result<Vec<RequestName>> {
        let entries = match fs::read_dir(&self.folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => {
                return Err(error).with_context(|| format!("cannot read {}", self.folder.display()));
            }
        };
        let mut names = Vec::new();
        for entry in entries {
            names.extend(name_of(&entry?.path()));
        }
        names.sort();
        Ok(names)
    }

    fn path_of(&self, name: &RequestName) -> PathBuf {
        self.folder.join(format!("{name}.{EXTENSION}"))
    }
}

fn describe(error: std::io::Error, name: &RequestName) -> anyhow::Error {
    match error.kind() {
        ErrorKind::NotFound => anyhow!("no saved request named `{name}`"),
        _ => anyhow!(error).context(format!("request `{name}`")),
    }
}

/// Files that this program could not have written are ignored.
fn name_of(path: &Path) -> Option<RequestName> {
    if path.extension()? != EXTENSION {
        return None;
    }
    RequestName::parse(path.file_stem()?.to_str()?).ok()
}

/// The TOML parser quotes the broken line, which may hold a secret, so only its number is kept.
fn parse(text: &str) -> Result<SavedRequest> {
    toml::from_str(text).map_err(|error| {
        let start = error.span().map_or(0, |span| span.start);
        let line = text.as_bytes()[..start].iter().filter(|&&byte| byte == b'\n').count() + 1;
        anyhow!(
            "line {line} is not valid; expected `method`, `url`, and optionally `headers` \
             (a list of \"Name: value\") and `body` or `form`"
        )
    })
}

#[cfg(test)]
mod tests;
