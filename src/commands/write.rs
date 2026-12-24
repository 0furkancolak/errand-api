//! `save` and `edit`, which build a request from the same options.

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

use anyhow::{Context, Result, ensure};

use super::{print_note, read_standard_input};
use crate::cli::{EditArgs, RequestParts, SaveArgs};
use crate::form::FormField;
use crate::limited_read::read_text;
use crate::request::{Header, Method, SavedRequest};
use crate::store::{IfExists, MAX_REQUEST_FILE_BYTES, RequestName, RequestStore};

const STANDARD_INPUT: &str = "-";

pub fn save(store: &RequestStore, args: SaveArgs) -> Result<()> {
    let name = RequestName::parse(&args.name)?;
    let has_content = args.parts.has_content();
    let default_method = if has_content { Method::Post } else { Method::Get };
    let mut request = SavedRequest {
        method: default_method,
        url: args.url,
        headers: Vec::new(),
        body: None,
        form: Vec::new(),
    };
    let body_hint = args.parts.body_hint();
    args.parts.apply_to(&mut request)?;
    request.validate()?;

    let path = store.save(&name, &request, IfExists::from_force(args.force))?;
    body_hint.map(print_note);
    writeln!(io::stdout(), "Saved {name} to {}", path.display())?;
    Ok(())
}

pub fn edit(store: &RequestStore, args: EditArgs) -> Result<()> {
    let name = RequestName::parse(&args.name)?;
    let new_name = args.rename.as_deref().map(RequestName::parse).transpose()?;
    let saved = store.load(&name)?;
    let body_hint = args.parts.body_hint();
    let edited = apply_edits(saved.clone(), args)?;

    let new_name = new_name.filter(|new_name| *new_name != name);
    ensure!(edited != saved || new_name.is_some(), "nothing to change; see `errand-api edit --help`");
    edited.validate()?;
    let path = match &new_name {
        Some(new_name) => store.rename(&name, new_name, &edited)?,
        None => store.save(&name, &edited, IfExists::Replace)?,
    };
    body_hint.map(print_note);
    writeln!(io::stdout(), "Saved {} to {}", new_name.as_ref().unwrap_or(&name), path.display())?;
    Ok(())
}

fn apply_edits(mut request: SavedRequest, args: EditArgs) -> Result<SavedRequest> {
    if let Some(url) = args.url {
        request.url = url;
    }
    for name in &args.remove_header {
        let count = request.headers.len();
        request.headers.retain(|header| !header.name.eq_ignore_ascii_case(name));
        ensure!(request.headers.len() < count, "the request has no header {name}");
    }
    if args.no_body {
        request.body = None;
        request.form.clear();
    }
    args.parts.apply_to(&mut request)?;
    Ok(request)
}

impl RequestParts {
    fn has_content(&self) -> bool {
        self.body.is_some() || self.body_file.is_some() || !self.form.is_empty()
    }

    /// curl reads `-d @file` from a file, which this program does not.
    fn body_hint(&self) -> Option<&'static str> {
        let looks_like_file = self.body.as_ref().is_some_and(|body| body.len() > 1 && body.starts_with('@'));
        looks_like_file
            .then_some("note: the body was saved as written; to save the content of a file, use --body-file")
    }

    fn apply_to(self, request: &mut SavedRequest) -> Result<()> {
        if let Some(method) = self.method {
            request.method = method;
        }
        let headers = self.headers.into_iter().map(Header::try_from).collect::<Result<Vec<_>>>()?;
        let is_replaced = |old: &Header| headers.iter().any(|new| new.name.eq_ignore_ascii_case(&old.name));
        request.headers.retain(|header| !is_replaced(header));
        request.headers.extend(headers);

        let body = match self.body_file {
            Some(path) => Some(read_body_file(&path)?),
            None => self.body,
        };
        if body.is_some() {
            request.body = body;
            request.form.clear();
        }
        if !self.form.is_empty() {
            let fields = self.form.into_iter().map(FormField::try_from);
            request.form = fields.map(|field| field?.with_absolute_path()).collect::<Result<_>>()?;
            request.body = None;
        }
        Ok(())
    }
}

fn read_body_file(path: &Path) -> Result<String> {
    if path == Path::new(STANDARD_INPUT) {
        return read_standard_input();
    }
    File::open(path)
        .map_err(Into::into)
        .and_then(|file| read_text(file, MAX_REQUEST_FILE_BYTES))
        .with_context(|| format!("cannot read {}", path.display()))
}
