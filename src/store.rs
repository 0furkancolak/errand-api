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
const MAX_FOLDER_DEPTH: usize = 4;
const EXTENSION: &str = "toml";
const SEPARATOR: char = '/';

/// A name that is safe to use as a file name, or as a path below the request folder: `users/create`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RequestName(String);

impl RequestName {
    pub fn parse(name: &str) -> Result<Self> {
        ensure!(
            name.split(SEPARATOR).all(is_plain_name),
            "invalid request name; use up to {MAX_NAME_LENGTH} letters, digits, `-`, `_` and `.`, \
             starting with a letter or digit, and `{SEPARATOR}` after a folder"
        );
        let folders = name.matches(SEPARATOR).count();
        ensure!(folders <= MAX_FOLDER_DEPTH, "invalid request name; use up to {MAX_FOLDER_DEPTH} folders");
        ensure!(
            !cfg!(windows) || !name.split(SEPARATOR).any(is_special_on_windows),
            "invalid request name; Windows uses names like `con` and `nul` for devices, and a name \
             cannot end with a dot there"
        );
        Ok(Self(name.to_owned()))
    }

    /// The folder, or an empty text for a request outside of folders.
    pub fn folder(&self) -> &str {
        self.0.rsplit_once(SEPARATOR).map_or("", |(folder, _)| folder)
    }

    pub fn is_in(&self, folder: &str) -> bool {
        folder.is_empty() || self.0.strip_prefix(folder).is_some_and(|rest| rest.starts_with(SEPARATOR))
    }

    /// The file for this name below `root`. The name cannot leave it.
    pub fn file_in(&self, root: &Path, extension: &str) -> PathBuf {
        root.join(format!("{self}.{extension}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A folder that ends in `.toml` could take the place of a request file.
fn is_plain_name(name: &str) -> bool {
    name.len() <= MAX_NAME_LENGTH
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !name.ends_with(".toml")
}

impl fmt::Display for RequestName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Windows would write to a device instead of a file, whatever the extension is, and it leaves out a
/// dot at the end of a folder.
fn is_special_on_windows(name: &str) -> bool {
    const DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];
    const NUMBERED_DEVICES: [&str; 2] = ["com", "lpt"];
    let stem = name.split('.').next().unwrap_or(name).to_ascii_lowercase();
    let has_number =
        |device: &str| matches!(stem.strip_prefix(device).map(str::as_bytes), Some([b'1'..=b'9']));
    let is_device = DEVICES.contains(&stem.as_str()) || NUMBERED_DEVICES.into_iter().any(has_number);
    is_device || name.ends_with('.')
}

#[derive(Clone, Copy, PartialEq)]
pub enum IfExists {
    Fail,
    /// Fails too, for commands that have the option.
    SuggestForce,
    Replace,
}

impl IfExists {
    pub fn from_force(force: bool) -> Self {
        if force { Self::Replace } else { Self::SuggestForce }
    }

    /// The end of the message for a name that is taken.
    pub fn hint(self, advice: &str) -> String {
        if self == Self::SuggestForce { format!("; {advice}") } else { String::new() }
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
        if if_exists != IfExists::Replace && path.try_exists()? {
            let hint = if_exists.hint("pass --force to replace it");
            bail!("request `{name}` already exists{hint}");
        }
        let text = toml::to_string_pretty(request)?;
        ensure!(
            text.len() as u64 <= MAX_REQUEST_FILE_BYTES,
            "request is larger than {MAX_REQUEST_FILE_BYTES} bytes"
        );
        private_file::create_dir(path.parent().unwrap_or(&self.folder))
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
        fs::remove_file(self.path_of(name)).map_err(|error| describe(error, name))?;
        for folder in Path::new(name.folder()).ancestors().filter(|folder| *folder != Path::new("")) {
            // Fails when the folder still holds something, and then it has to stay.
            let _ = fs::remove_dir(self.folder.join(folder));
        }
        Ok(())
    }

    pub fn names(&self) -> Result<Vec<RequestName>> {
        let mut names = Vec::new();
        self.collect_names("", MAX_FOLDER_DEPTH, &mut names)?;
        names.sort();
        Ok(names)
    }

    /// The requests of a folder and the folders in it, in the order in which they run.
    /// An unreadable request comes last in its folder, so that running it reports the problem.
    pub fn in_run_order(&self, folder: &str) -> Result<Vec<RequestName>> {
        let mut names: Vec<_> = self.names()?.into_iter().filter(|name| name.is_in(folder)).collect();
        names.sort_by_cached_key(|name| {
            let order = self.load(name).ok().and_then(|request| request.order).unwrap_or(u32::MAX);
            (name.folder().to_owned(), order, name.clone())
        });
        Ok(names)
    }

    fn collect_names(&self, prefix: &str, depth_left: usize, names: &mut Vec<RequestName>) -> Result<()> {
        let folder = self.folder.join(prefix);
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error).with_context(|| format!("cannot read {}", folder.display())),
        };
        for entry in entries {
            let path = entry?.path();
            if !path.is_dir() {
                names.extend(name_of(prefix, &path));
                continue;
            }
            let folder_name =
                path.file_name().and_then(|name| name.to_str()).filter(|name| is_plain_name(name));
            if let (Some(name), Some(depth_left)) = (folder_name, depth_left.checked_sub(1)) {
                self.collect_names(&format!("{prefix}{name}{SEPARATOR}"), depth_left, names)?;
            }
        }
        Ok(())
    }

    fn path_of(&self, name: &RequestName) -> PathBuf {
        name.file_in(&self.folder, EXTENSION)
    }
}

fn describe(error: std::io::Error, name: &RequestName) -> anyhow::Error {
    match error.kind() {
        ErrorKind::NotFound => anyhow!("no saved request named `{name}`"),
        _ => anyhow!(error).context(format!("request `{name}`")),
    }
}

/// Files that this program could not have written are ignored.
fn name_of(prefix: &str, path: &Path) -> Option<RequestName> {
    if path.extension()? != EXTENSION {
        return None;
    }
    RequestName::parse(&format!("{prefix}{}", path.file_stem()?.to_str()?)).ok()
}

/// The TOML parser quotes the broken line, which may hold a secret, so only its number is kept.
fn parse(text: &str) -> Result<SavedRequest> {
    toml::from_str(text).map_err(|error| {
        let start = error.span().map_or(0, |span| span.start);
        let line = text.as_bytes()[..start].iter().filter(|&&byte| byte == b'\n').count() + 1;
        anyhow!(
            "line {line} is not valid; expected `method`, `url`, and optionally `headers` \
             (a list of \"Name: value\"), `body`, `form` or `graphql`, `auth`, `capture` and `expect`"
        )
    })
}

#[cfg(test)]
mod tests;
