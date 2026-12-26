use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use crate::env_file::Variables;
use crate::history::History;
use crate::store::{RequestName, RequestStore};

const DIR_VARIABLE: &str = "ERRAND_API_DIR";
const DEFAULT_ENV_FILE: &str = "default.env";
const ENV_EXTENSION: &str = "env";

/// The folder that holds the saved requests and the environment files.
#[derive(Clone)]
pub struct Workspace {
    dir: PathBuf,
}

impl Workspace {
    pub fn open(chosen: Option<PathBuf>) -> Result<Self> {
        let dir = match chosen {
            Some(dir) => dir,
            None => dir_from_environment()?,
        };
        Ok(Self { dir })
    }

    pub fn history(&self) -> History {
        History::new(&self.dir)
    }

    /// The file of a named session, whether it exists or not.
    pub fn session_file(&self, name: &str) -> Result<PathBuf> {
        let name = RequestName::parse(name).ok().filter(|name| name.folder().is_empty());
        let name = name.context("invalid session name; use letters, digits, `-`, `_` and `.`")?;
        Ok(name.file_in(&self.dir.join("sessions"), "json"))
    }

    pub fn store(&self) -> RequestStore {
        RequestStore::new(&self.dir)
    }

    /// Without a chosen file, `default.env` is used when it exists. A plain name such as `staging`
    /// stands for `staging.env` next to the requests.
    pub fn load_variables(&self, chosen: Option<&Path>) -> Result<Variables> {
        if let Some(path) = chosen {
            return Variables::load(&self.env_file(path));
        }
        let default = self.dir.join(DEFAULT_ENV_FILE);
        if default.try_exists().with_context(|| format!("cannot read {}", default.display()))? {
            return Variables::load(&default);
        }
        Ok(Variables::default())
    }

    pub fn env_file(&self, chosen: &Path) -> PathBuf {
        let is_plain_name = chosen.components().count() == 1 && chosen.extension().is_none();
        if is_plain_name && !chosen.exists() {
            return self.named_env_file(&chosen.to_string_lossy());
        }
        chosen.to_owned()
    }

    pub fn named_env_file(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.{ENV_EXTENSION}"))
    }

    /// The `.env` files next to the requests, the default one first. An unreadable folder has none.
    pub fn all_env_files(&self) -> Vec<PathBuf> {
        let entries = fs::read_dir(&self.dir).into_iter().flatten().flatten();
        let is_env_file =
            |path: &PathBuf| path.extension().is_some_and(|extension| extension == ENV_EXTENSION);
        let mut files: Vec<_> = entries.map(|entry| entry.path()).filter(is_env_file).collect();
        files.sort_by_key(|path| (!path.ends_with(DEFAULT_ENV_FILE), path.clone()));
        files
    }
}

fn dir_from_environment() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os(DIR_VARIABLE) {
        ensure!(!dir.is_empty(), "{DIR_VARIABLE} is empty; set it to a folder or unset it");
        return Ok(dir.into());
    }
    let settings = settings_folder().context("home folder not found; pass --dir")?;
    // A relative folder would depend on where the program was started.
    ensure!(settings.is_absolute(), "home folder not found; pass --dir");
    Ok(settings.join("errand-api"))
}

/// The place where all programs of the user keep their settings.
#[cfg(unix)]
fn settings_folder() -> Option<PathBuf> {
    std::env::home_dir().map(|home| home.join(".config"))
}

#[cfg(windows)]
fn settings_folder() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}
