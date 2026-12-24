#[cfg(feature = "gui")]
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use crate::env_file::Variables;
use crate::store::RequestStore;

const DIR_VARIABLE: &str = "ERRAND_API_DIR";
const DEFAULT_ENV_FILE: &str = "default.env";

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

    pub fn store(&self) -> RequestStore {
        RequestStore::new(&self.dir)
    }

    /// Without a chosen file, `default.env` is used when it exists.
    pub fn load_variables(&self, chosen: Option<&Path>) -> Result<Variables> {
        if let Some(path) = chosen {
            return Variables::load(path);
        }
        let default = self.dir.join(DEFAULT_ENV_FILE);
        if default.try_exists().with_context(|| format!("cannot read {}", default.display()))? {
            return Variables::load(&default);
        }
        Ok(Variables::default())
    }

    /// The `.env` files next to the requests, except the default one. An unreadable folder has none.
    #[cfg(feature = "gui")]
    pub fn env_files(&self) -> Vec<PathBuf> {
        let entries = fs::read_dir(&self.dir).into_iter().flatten().flatten();
        let is_choice = |path: &PathBuf| {
            path.extension().is_some_and(|extension| extension == "env") && !path.ends_with(DEFAULT_ENV_FILE)
        };
        let mut files: Vec<_> = entries.map(|entry| entry.path()).filter(is_choice).collect();
        files.sort();
        files
    }
}

fn dir_from_environment() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os(DIR_VARIABLE) {
        ensure!(!dir.is_empty(), "{DIR_VARIABLE} is empty; set it to a folder or unset it");
        return Ok(dir.into());
    }
    let home = std::env::home_dir().context("home folder not found; pass --dir")?;
    Ok(home.join(".config").join("errand-api"))
}
