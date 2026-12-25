//! Saves an imported collection: its requests in a folder and its values in an environment file.

use std::path::Path;

use anyhow::{Result, bail};

use crate::collection;
use crate::env_file::Variables;
use crate::private_file;
use crate::store::{IfExists, RequestName};
use crate::workspace::Workspace;

pub struct ImportedFile {
    pub folder: String,
    pub count: usize,
    pub notes: Vec<String>,
}

/// Without a folder, the title of the collection becomes one.
pub fn import_into(
    workspace: &Workspace,
    file: &Path,
    folder: Option<&str>,
    if_exists: IfExists,
) -> Result<ImportedFile> {
    let collection = collection::read(file)?;
    let folder = folder.unwrap_or(&collection.title).to_owned();
    let store = workspace.store();
    let mut requests = Vec::new();
    for (name, request) in collection.requests {
        requests.push((RequestName::parse(&format!("{folder}/{name}"))?, request));
    }
    // Checked before anything is written, so that a refused import leaves nothing behind.
    if if_exists != IfExists::Replace {
        let saved = store.names()?;
        if let Some((name, _)) = requests.iter().find(|(name, _)| saved.contains(name)) {
            let hint = if_exists.hint("pass --force to replace it, or --into another folder");
            bail!("request `{name}` already exists{hint}");
        }
    }
    for (name, request) in &requests {
        store.save(name, request, if_exists)?;
    }
    let mut notes = collection.notes;
    notes.extend(save_variables(workspace, &folder, &collection.variables)?);
    Ok(ImportedFile { folder, count: requests.len(), notes })
}

/// Existing environment files are the user's own and stay as they are.
fn save_variables(
    workspace: &Workspace,
    folder: &str,
    variables: &[(String, String)],
) -> Result<Vec<String>> {
    let mut notes = Vec::new();
    let mut text = String::new();
    for (name, value) in variables {
        match env_line(name, value) {
            Some(line) => text += &line,
            None => notes.push(format!("the value of {name} does not fit into an environment file")),
        }
    }
    if text.is_empty() {
        return Ok(notes);
    }
    let environment = folder.replace('/', "-");
    let path = workspace.named_env_file(&environment);
    if path.exists() {
        let names: Vec<_> = variables.iter().map(|(name, _)| name.as_str()).collect();
        notes.push(format!("{} exists and was not changed; it needs {}", path.display(), names.join(", ")));
        return Ok(notes);
    }
    private_file::write_atomically(&path, &text)?;
    notes.push(format!("the values are in {}; use them with `--env {environment}`", path.display()));
    Ok(notes)
}

/// Quotes a value when that is needed to read the same value again.
fn env_line(name: &str, value: &str) -> Option<String> {
    let candidates =
        [format!("{name}={value}\n"), format!("{name}=\"{value}\"\n"), format!("{name}='{value}'\n")];
    candidates.into_iter().find(|line| {
        let is_one_line = line.lines().count() == 1;
        is_one_line && Variables::parse(line).is_ok_and(|variables| variables.get(name) == Some(value))
    })
}

#[cfg(test)]
mod tests;
