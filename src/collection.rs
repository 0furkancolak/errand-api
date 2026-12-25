//! Reads whole collections of requests that other programs wrote: Postman and OpenAPI files.

mod names;
mod openapi;
mod openapi_example;
mod postman;
mod secret_values;

use std::fs::File;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;

use self::names::NameList;
use self::secret_values::VariableList;
use crate::limited_read::read_text;
use crate::request::SavedRequest;
use crate::store::RequestName;

const MAX_COLLECTION_BYTES: u64 = 20 * 1024 * 1024;
const MAX_REQUESTS: usize = 5000;

pub struct Collection {
    /// Where the requests go when the user names no folder.
    pub title: String,
    /// The names are still without the folder that the user may choose.
    pub requests: Vec<(RequestName, SavedRequest)>,
    /// Values that belong into an environment file.
    pub variables: Vec<(String, String)>,
    pub notes: Vec<String>,
}

/// What the readers of the two formats fill in.
#[derive(Default)]
struct Import {
    names: NameList,
    requests: Vec<(RequestName, SavedRequest)>,
    variables: VariableList,
    notes: Vec<String>,
}

pub fn read(path: &Path) -> Result<Collection> {
    let text = File::open(path)
        .map_err(Into::into)
        .and_then(|file| read_text(file, MAX_COLLECTION_BYTES))
        .with_context(|| format!("cannot read {}", path.display()))?;
    parse(&text).with_context(|| format!("cannot import {}", path.display()))
}

fn parse(text: &str) -> Result<Collection> {
    let document: Value = match serde_json::from_str(text) {
        Ok(document) => document,
        // The message of the parser could quote a secret.
        Err(_) => serde_saphyr::from_str(text).ok().context("neither JSON nor YAML")?,
    };
    let mut import = Import::default();
    let title = if document["item"].is_array() {
        postman::read(&document, &mut import)?
    } else if document["openapi"].as_str().is_some_and(|version| version.starts_with("3.")) {
        openapi::read(&document, &mut import)?
    } else if document["swagger"].is_string() {
        bail!("Swagger 2 is not supported; convert it to OpenAPI 3 first")
    } else {
        bail!("expected a Postman collection (version 2) or an OpenAPI 3 description")
    };
    ensure!(!import.requests.is_empty(), "no usable request found\n{}", import.notes.join("\n"));
    Ok(Collection {
        title: names::slug(&title),
        requests: import.requests,
        variables: import.variables.into_values(),
        notes: import.notes,
    })
}

impl Import {
    /// Adds a request, or a note that says why it was left out.
    fn add(&mut self, folders: &[String], title: &str, request: Result<SavedRequest>) -> Result<()> {
        ensure!(self.requests.len() < MAX_REQUESTS, "more than {MAX_REQUESTS} requests");
        let request = request.and_then(|request| request.validate().map(|()| request));
        match request {
            Ok(mut request) => {
                request.order = u32::try_from(self.requests.len() + 1).ok();
                self.requests.push((self.names.next(folders, title)?, request));
            }
            Err(error) => self.notes.push(format!("`{title}` was left out: {error:#}")),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
