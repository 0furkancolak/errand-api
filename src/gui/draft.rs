//! The request in the editor, which may still be incomplete or wrong.

use anyhow::{Context, Result, ensure};

use crate::form::FormField;
use crate::request::{Header, Method, SavedRequest};

/// A header or a form field, exactly as typed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub method: Method,
    pub url: String,
    pub headers: Vec<Row>,
    pub body: String,
    pub form: Vec<Row>,
}

impl Row {
    pub fn is_blank(&self) -> bool {
        self.name.trim().is_empty() && self.value.is_empty()
    }
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            method: Method::Get,
            url: String::new(),
            headers: Vec::new(),
            body: String::new(),
            form: Vec::new(),
        }
    }
}

impl From<&SavedRequest> for Draft {
    fn from(request: &SavedRequest) -> Self {
        let headers = request
            .headers
            .iter()
            .map(|header| Row { name: header.name.clone(), value: header.value.clone() });
        let form = request.form.iter().map(|field| {
            let value = String::from(field.clone())[field.name.len() + "=".len()..].to_owned();
            Row { name: field.name.clone(), value }
        });
        Self {
            method: request.method,
            url: request.url.clone(),
            headers: headers.collect(),
            body: request.body.clone().unwrap_or_default(),
            form: form.collect(),
        }
    }
}

impl Draft {
    /// Blank rows are skipped, and an empty body means no body.
    pub fn to_request(&self) -> Result<SavedRequest> {
        let rows = |rows: &[Row]| rows.iter().filter(|row| !row.is_blank()).cloned().collect::<Vec<_>>();
        let headers = rows(&self.headers).into_iter().map(to_header).collect::<Result<_>>()?;
        let form = rows(&self.form).into_iter().map(to_field).collect::<Result<_>>()?;
        let request = SavedRequest {
            method: self.method,
            url: self.url.trim().to_owned(),
            headers,
            body: (!self.body.is_empty()).then(|| self.body.clone()),
            form,
        };
        request.validate()?;
        Ok(request)
    }

    /// Whether leaving the editor would lose something that `saved` does not hold.
    pub fn differs_from(&self, saved: Option<&SavedRequest>) -> bool {
        let saved = saved.map(Draft::from).unwrap_or_default();
        self.without_blank_rows() != saved.without_blank_rows()
    }

    fn without_blank_rows(&self) -> Self {
        let mut draft = self.clone();
        draft.headers.retain(|row| !row.is_blank());
        draft.form.retain(|row| !row.is_blank());
        draft
    }
}

fn to_header(row: Row) -> Result<Header> {
    // A `:` in the name would silently move a part of it into the value.
    ensure!(!row.name.contains(':'), "a header name cannot contain `:`");
    Header::try_from(format!("{}:{}", row.name.trim(), row.value))
}

fn to_field(row: Row) -> Result<FormField> {
    ensure!(!row.name.contains('='), "a form field name cannot contain `=`");
    FormField::try_from(format!("{}={}", row.name.trim(), row.value))?
        .with_absolute_path()
        .with_context(|| format!("form field {}", row.name.trim()))
}

#[cfg(test)]
mod tests;
