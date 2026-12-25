//! The environment files that can be switched between.

use std::path::{Path, PathBuf};

use crate::env_file::Variables;
use crate::workspace::Workspace;

pub struct Environment {
    pub name: String,
    path: PathBuf,
    /// The reason when the file cannot be read.
    pub variables: Result<Variables, String>,
}

/// The files next to the requests and the ones the user chose elsewhere.
#[derive(Default)]
pub struct Environments {
    all: Vec<Environment>,
    current: usize,
}

impl Environment {
    fn load(path: PathBuf) -> Self {
        let name = path.file_stem().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        let variables = Variables::load(&path).map_err(|error| format!("{error:#}"));
        Self { name, path, variables }
    }

    /// How many of these names have no value here.
    pub fn count_missing<'n>(&self, names: impl Iterator<Item = &'n String>) -> usize {
        let Ok(variables) = &self.variables else { return names.count() };
        names.filter(|name| variables.get(name).is_none()).count()
    }
}

impl Environments {
    pub fn open(workspace: &Workspace, chosen: Option<&Path>) -> Self {
        let mut environments = Self::default();
        environments.all.extend(workspace.all_env_files().into_iter().map(Environment::load));
        if let Some(chosen) = chosen {
            environments.choose(workspace.env_file(chosen));
        }
        environments
    }

    pub fn all(&self) -> &[Environment] {
        &self.all
    }

    pub fn current(&self) -> Option<&Environment> {
        self.all.get(self.current)
    }

    pub fn is_current(&self, index: usize) -> bool {
        self.current == index
    }

    pub fn switch_to(&mut self, index: usize) {
        if index < self.all.len() {
            self.current = index;
            self.reload();
        }
    }

    pub fn switch_to_next(&mut self) {
        if !self.all.is_empty() {
            self.switch_to((self.current + 1) % self.all.len());
        }
    }

    pub fn choose(&mut self, path: PathBuf) {
        self.current =
            self.all.iter().position(|environment| environment.path == path).unwrap_or(self.all.len());
        if self.current == self.all.len() {
            self.all.push(Environment::load(path));
        }
    }

    /// Files that appeared since, for example after an import.
    pub fn find_new(&mut self, workspace: &Workspace) {
        for path in workspace.all_env_files() {
            if !self.all.iter().any(|environment| environment.path == path) {
                self.all.push(Environment::load(path));
            }
        }
    }

    /// Reads the current file again, because it may have been edited in the meantime.
    pub fn reload(&mut self) {
        if let Some(environment) = self.all.get_mut(self.current) {
            *environment = Environment::load(environment.path.clone());
        }
    }
}

#[cfg(test)]
mod tests;
