//! `multipart/form-data` bodies, written the way curl's `-F` takes them.

use std::fs::File;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::{Path, absolute};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::limited_read::read_up_to;
use crate::template;

pub const MAX_UPLOAD_BYTES: u64 = 100 * 1024 * 1024;
const TYPE_OPTION: &str = ";type=";
const DEFAULT_FILE_TYPE: &str = "application/octet-stream";

/// One field: `name=text`, `name=@path` or `name=@path;type=image/png`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct FormField {
    pub name: String,
    pub content: FieldContent,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FieldContent {
    Text(String),
    File { path: String, content_type: Option<String> },
}

pub struct EncodedForm {
    pub content_type: String,
    pub body: Vec<u8>,
}

impl FormField {
    pub fn check_syntax(&self) -> Result<()> {
        let template = match &self.content {
            FieldContent::Text(text) => text,
            FieldContent::File { path, .. } => path,
        };
        template::check_syntax(template).with_context(|| format!("form field {}", self.name))
    }

    /// The part that may hold variables.
    pub fn into_template(self) -> String {
        match self.content {
            FieldContent::Text(text) => text,
            FieldContent::File { path, .. } => path,
        }
    }

    /// A saved request can be sent from any folder, so its files need whole paths.
    pub fn with_absolute_path(mut self) -> Result<Self> {
        if let FieldContent::File { path, .. } = &mut self.content
            && !template::starts_with_variable(path)
        {
            let whole = absolute(&*path).context("form file path is empty")?;
            *path = whole.to_str().context("form file path is not valid UTF-8")?.to_owned();
        }
        Ok(self)
    }
}

impl TryFrom<String> for FormField {
    type Error = anyhow::Error;

    /// Errors never repeat the field, because it may hold a secret.
    fn try_from(field: String) -> Result<Self> {
        let (name, value) = field.split_once('=').context("a form field must look like `name=value`")?;
        ensure!(!name.is_empty(), "a form field needs a name before `=`");
        let content = match value.strip_prefix('@') {
            Some(file) => parse_file(file).with_context(|| format!("form field {name}"))?,
            None => FieldContent::Text(unescape_text(value).to_owned()),
        };
        Ok(Self { name: name.to_owned(), content })
    }
}

impl From<FormField> for String {
    fn from(field: FormField) -> Self {
        let name = field.name;
        match field.content {
            FieldContent::Text(text) if text.starts_with(['@', '\\']) => format!("{name}=\\{text}"),
            FieldContent::Text(text) => format!("{name}={text}"),
            FieldContent::File { path, content_type: None } => format!("{name}=@{path}"),
            FieldContent::File { path, content_type: Some(kind) } => {
                format!("{name}=@{path}{TYPE_OPTION}{kind}")
            }
        }
    }
}

fn parse_file(file: &str) -> Result<FieldContent> {
    let (path, content_type) = match file.rsplit_once(TYPE_OPTION) {
        Some((path, kind)) => (path, Some(kind)),
        None => (file, None),
    };
    ensure!(!path.is_empty(), "a file path is expected after `@`");
    if let Some(kind) = content_type {
        let is_type = kind.contains('/') && kind.chars().all(|c| c.is_ascii_graphic() || c == ' ');
        ensure!(is_type, "the file type must look like `image/png`");
    }
    Ok(FieldContent::File { path: path.to_owned(), content_type: content_type.map(str::to_owned) })
}

/// Text that starts with `@` is written as `\@`, so that it is not taken for a file.
fn unescape_text(value: &str) -> &str {
    match value.strip_prefix('\\') {
        Some(rest) if rest.starts_with(['@', '\\']) => rest,
        _ => value,
    }
}

/// Reads the files and builds the body. `expand` replaces the variables of a text.
pub fn encode(fields: &[FormField], expand: impl Fn(&str) -> Result<String>) -> Result<EncodedForm> {
    let boundary = random_boundary();
    let mut body = Vec::new();
    for field in fields {
        let name = escape_parameter(&field.name);
        body.extend(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"").bytes());
        append_content(&mut body, &field.content, &expand)
            .with_context(|| format!("form field {}", field.name))?;
        body.extend(b"\r\n");
    }
    body.extend(format!("--{boundary}--\r\n").bytes());
    Ok(EncodedForm { content_type: format!("multipart/form-data; boundary={boundary}"), body })
}

fn append_content(
    body: &mut Vec<u8>,
    content: &FieldContent,
    expand: impl Fn(&str) -> Result<String>,
) -> Result<()> {
    match content {
        FieldContent::Text(text) => {
            body.extend(b"\r\n\r\n");
            body.extend(expand(text)?.bytes());
        }
        FieldContent::File { path, content_type } => {
            let path = expand(path)?;
            let path = Path::new(&path);
            let file_name = path.file_name().unwrap_or_default().to_string_lossy();
            let kind = content_type.as_deref().unwrap_or_else(|| guess_type(path));
            let room = MAX_UPLOAD_BYTES.saturating_sub(body.len() as u64);
            body.extend(format!("; filename=\"{}\"\r\n", escape_parameter(&file_name)).bytes());
            body.extend(format!("Content-Type: {kind}\r\n\r\n").bytes());
            body.extend(read_file(path, room)?);
        }
    }
    Ok(())
}

fn read_file(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let content = File::open(path)
        .and_then(|file| read_up_to(file, limit))
        .with_context(|| format!("cannot read {}", path.display()))?;
    match content {
        Some(content) => Ok(content),
        None => bail!("the files of a form must not be larger than {MAX_UPLOAD_BYTES} bytes in total"),
    }
}

fn guess_type(path: &Path) -> &'static str {
    let extension = path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    match extension.as_str() {
        "csv" => "text/csv",
        "gif" => "image/gif",
        "htm" | "html" => "text/html",
        "jpeg" | "jpg" => "image/jpeg",
        "json" => "application/json",
        "pdf" => "application/pdf",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "txt" => "text/plain",
        "webp" => "image/webp",
        "xml" => "application/xml",
        "zip" => "application/zip",
        _ => DEFAULT_FILE_TYPE,
    }
}

/// The escapes that browsers use, so that a name cannot end its header early.
fn escape_parameter(value: &str) -> String {
    value.replace('"', "%22").replace('\r', "%0D").replace('\n', "%0A")
}

/// Random enough not to appear in a file by accident. The standard hasher has a random key.
fn random_boundary() -> String {
    let random = || RandomState::new().build_hasher().finish();
    format!("errand-api-{:016x}{:016x}", random(), random())
}

#[cfg(test)]
mod tests;
