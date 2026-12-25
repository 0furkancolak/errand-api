//! What one request leaves for the next: captured values and cookies.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::cookies::CookieJar;
use crate::env_file::Variables;
use crate::limited_read::read_text;
use crate::private_file;
use crate::transport::SharedCookies;

const MAX_SESSION_FILE_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq)]
pub enum Cookies {
    Keep,
    Ignore,
}

#[cfg_attr(feature = "gui", derive(Default))]
/// Lives in memory, and in a file only when the user gave the session a name.
pub struct Session {
    pub captured: BTreeMap<String, String>,
    pub cookies: SharedCookies,
    file: Option<PathBuf>,
}

#[derive(Default, Serialize, Deserialize)]
struct SavedSession {
    captured: BTreeMap<String, String>,
    cookies: CookieJar,
}

impl Session {
    pub fn open(file: Option<PathBuf>) -> Result<Self> {
        let saved = match &file {
            Some(path) => read(path)?,
            None => SavedSession::default(),
        };
        Ok(Self { captured: saved.captured, cookies: Arc::new(Mutex::new(saved.cookies)), file })
    }

    pub fn save(&self) -> Result<()> {
        let Some(path) = &self.file else { return Ok(()) };
        let cookies = self.cookies.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let text = serde_json::to_string_pretty(&SavedSession { captured: self.captured.clone(), cookies })?;
        ensure!(text.len() as u64 <= MAX_SESSION_FILE_BYTES, "the session is too large to be kept");
        path.parent()
            .map_or(Ok(()), private_file::create_dir)
            .and_then(|()| private_file::write_atomically(path, &text))
            .with_context(|| format!("cannot write {}", path.display()))
    }

    pub fn has_file(&self) -> bool {
        self.file.is_some()
    }

    pub fn keep(&mut self, captured: &[(String, String)]) {
        self.captured.extend(captured.iter().cloned());
    }

    #[cfg(feature = "gui")]
    pub fn clear(&mut self) {
        self.captured.clear();
        self.cookies.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }

    /// Captured values are newer than the environment file, so they win.
    pub fn add_to(&self, mut variables: Variables) -> Variables {
        for (name, value) in &self.captured {
            variables.set(name, value);
        }
        variables
    }
}

fn read(path: &PathBuf) -> Result<SavedSession> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(SavedSession::default()),
        Err(error) => return Err(error).with_context(|| format!("cannot read {}", path.display())),
    };
    let text =
        read_text(file, MAX_SESSION_FILE_BYTES).with_context(|| format!("cannot read {}", path.display()))?;
    // The message of the parser could quote a secret.
    serde_json::from_str(&text).ok().with_context(|| format!("{} is damaged", path.display()))
}

pub fn forget(path: &PathBuf) -> Result<()> {
    fs::remove_file(path).with_context(|| format!("cannot delete {}", path.display()))
}
