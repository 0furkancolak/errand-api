//! The last responses of each saved request, kept in a file next to the requests.
//!
//! Headers and JSON fields with secret names are masked before anything is written, and so are the
//! values that the program knows to be secret.

use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::calendar;
use crate::display::header_line;
use crate::limited_read::read_text;
use crate::mask::{MASK, is_sensitive, mask_url};
use crate::private_file;
use crate::secrets::Secrets;
use crate::store::RequestName;
use crate::transport::Response;

const MAX_ENTRIES: usize = 20;
const MAX_BODY_BYTES: usize = 128 * 1024;
/// JSON escapes can make a body six times as long.
const MAX_HISTORY_FILE_BYTES: u64 = 32 * 1024 * 1024;
const EXTENSION: &str = "json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Seconds since 1970.
    pub at: u64,
    /// The code with its name, like `200 OK`.
    pub status: String,
    pub milliseconds: u64,
    /// Size of the whole body in bytes.
    pub size: usize,
    /// `name: value` lines, with secrets masked.
    pub headers: Vec<String>,
    /// `None` when the body is not text.
    pub body: Option<String>,
    pub is_cut: bool,
}

/// Newest first.
#[derive(Default, Serialize, Deserialize)]
struct Entries(VecDeque<Entry>);

pub struct History {
    folder: PathBuf,
}

impl Entry {
    pub fn new(response: &Response, secrets: &Secrets) -> Self {
        // Cut only after masking, so that no secret is cut in two.
        let body = masked_body(&response.body, secrets);
        let shown = body.as_deref().map(|text| &text[..text.floor_char_boundary(MAX_BODY_BYTES)]);
        Self {
            at: calendar::now(),
            status: response.status.to_string(),
            milliseconds: response.timing.total().as_millis() as u64,
            size: response.body.len(),
            headers: masked_headers(response, secrets),
            is_cut: shown.map(str::len) != body.as_deref().map(str::len),
            body: shown.map(str::to_owned),
        }
    }
}

impl History {
    pub fn new(dir: &Path) -> Self {
        Self { folder: dir.join("history") }
    }

    pub fn entries(&self, name: &RequestName) -> Result<VecDeque<Entry>> {
        let path = self.path_of(name);
        let file = match File::open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(VecDeque::new()),
            Err(error) => return Err(error).with_context(|| format!("cannot read {}", path.display())),
        };
        let text = read_text(file, MAX_HISTORY_FILE_BYTES)
            .with_context(|| format!("cannot read {}", path.display()))?;
        let entries: Option<Entries> = serde_json::from_str(&text).ok();
        Ok(entries.with_context(|| format!("{} is damaged; `history --clear` removes it", path.display()))?.0)
    }

    /// The `number`th newest response, counted from 1.
    pub fn entry(&self, name: &RequestName, number: usize) -> Result<Entry> {
        let mut entries = self.entries(name)?;
        let count = entries.len();
        match number.checked_sub(1).and_then(|index| entries.remove(index)) {
            Some(entry) => Ok(entry),
            None if count == 0 => bail!("`{name}` has no history yet"),
            None => bail!("`{name}` has {count} kept response(s)"),
        }
    }

    pub fn record(&self, name: &RequestName, entry: Entry) -> Result<()> {
        let mut entries = self.entries(name)?;
        entries.push_front(entry);
        entries.truncate(MAX_ENTRIES);
        let path = self.path_of(name);
        let text = serde_json::to_string(&Entries(entries))?;
        private_file::create_dir(path.parent().unwrap_or(&self.folder))
            .and_then(|()| private_file::write_atomically(&path, &text))
            .with_context(|| format!("cannot write {}", path.display()))
    }

    pub fn rename(&self, from: &RequestName, to: &RequestName) -> Result<()> {
        let (from, to) = (self.path_of(from), self.path_of(to));
        private_file::create_dir(to.parent().unwrap_or(&self.folder))?;
        ignore_missing(fs::rename(from, to)).context("cannot move the history")
    }

    pub fn clear(&self, name: &RequestName) -> Result<()> {
        ignore_missing(fs::remove_file(self.path_of(name))).context("cannot delete the history")
    }

    pub fn clear_all(&self) -> Result<()> {
        ignore_missing(fs::remove_dir_all(&self.folder)).context("cannot delete the history")
    }

    fn path_of(&self, name: &RequestName) -> PathBuf {
        name.file_in(&self.folder, EXTENSION)
    }
}

fn ignore_missing(result: std::io::Result<()>) -> std::io::Result<()> {
    match result {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

fn masked_headers(response: &Response, secrets: &Secrets) -> Vec<String> {
    let headers = response.headers.iter().map(|(name, value)| {
        let value = secrets.hide(&String::from_utf8_lossy(value.as_bytes()));
        header_line(name.as_str(), &value)
    });
    headers.collect()
}

fn masked_body(body: &[u8], secrets: &Secrets) -> Option<String> {
    let text = secrets.hide(std::str::from_utf8(body).ok()?);
    // The whole body can be one captured value, which would not be found in its parts.
    if text.trim() == MASK {
        return Some(text);
    }
    match serde_json::from_slice(body) {
        Ok(mut json) => {
            mask_json(&mut json, secrets);
            serde_json::to_string_pretty(&json).ok()
        }
        Err(_) => Some(text),
    }
}

fn mask_json(value: &mut Value, secrets: &Secrets) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(|item| mask_json(item, secrets)),
        Value::Object(fields) => *fields = masked_fields(std::mem::take(fields), secrets),
        Value::String(text) => {
            *text = secrets.hide(text);
            if text.contains("://") {
                *text = mask_url(text);
            }
        }
        Value::Number(number) => {
            let text = number.to_string();
            if secrets.hide(&text) != text {
                *value = MASK.into();
            }
        }
        Value::Null | Value::Bool(_) => {}
    }
}

fn masked_fields(fields: Map<String, Value>, secrets: &Secrets) -> Map<String, Value> {
    let masked = fields.into_iter().map(|(name, mut value)| {
        if is_sensitive(&name) {
            hide_values(&mut value)
        } else {
            mask_json(&mut value, secrets)
        }
        (secrets.hide(&name), value)
    });
    masked.collect()
}

/// Keeps the shape and hides everything inside.
fn hide_values(value: &mut Value) {
    match value {
        Value::Null => {}
        Value::Array(items) => items.iter_mut().for_each(hide_values),
        Value::Object(fields) => fields.values_mut().for_each(hide_values),
        single => *single = MASK.into(),
    }
}

#[cfg(test)]
mod tests;
