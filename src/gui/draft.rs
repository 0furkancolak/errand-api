//! The request in the editor, which may still be incomplete or wrong.

use anyhow::{Context, Result, ensure};

use crate::auth::Auth;
use crate::form::FormField;
use crate::graphql::GraphQl;
use crate::request::{Header, Method, SavedRequest};
use crate::rule::{Capture, Expectation};
use crate::template::{self, Segment};

/// A header or a form field, exactly as typed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub name: String,
    pub value: String,
}

/// The parts of an `Auth` as typed. Without a kind the texts are ignored.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AuthDraft {
    pub kind: AuthKind,
    /// The user, header or parameter.
    pub name: String,
    pub secret: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum AuthKind {
    #[default]
    None,
    Bearer,
    Basic,
    Header,
    Query,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draft {
    pub method: Method,
    pub url: String,
    pub headers: Vec<Row>,
    pub body: String,
    pub form: Vec<Row>,
    pub auth: AuthDraft,
    pub query: String,
    pub query_variables: String,
    /// Variable names and what they are taken from.
    pub captures: Vec<Row>,
    /// Only the values of the rows are used.
    pub expectations: Vec<Row>,
    pub order: Option<u32>,
}

impl Row {
    pub fn is_blank(&self) -> bool {
        self.name.trim().is_empty() && self.value.is_empty()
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
        let graphql_variables = request.graphql.as_ref().and_then(|graphql| graphql.variables.clone());
        let graphql_variables = graphql_variables.unwrap_or_default();
        Self {
            method: request.method,
            url: request.url.clone(),
            headers: headers.collect(),
            body: request.body.clone().unwrap_or_default(),
            form: form.collect(),
            auth: request.auth.as_ref().map(AuthDraft::from).unwrap_or_default(),
            query: request.graphql.as_ref().map(|graphql| graphql.query.clone()).unwrap_or_default(),
            query_variables: graphql_variables,
            captures: request.capture.iter().map(capture_row).collect(),
            expectations: request.expect.iter().map(expectation_row).collect(),
            order: request.order,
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
            auth: self.auth.to_auth()?,
            capture: rows(&self.captures).into_iter().map(to_capture).collect::<Result<_>>()?,
            expect: rows(&self.expectations).into_iter().map(to_expectation).collect::<Result<_>>()?,
            order: self.order,
            graphql: self.graphql()?,
        };
        request.validate()?;
        Ok(request)
    }

    /// The editor keeps an empty row for the next field, which does not count.
    pub fn has_form(&self) -> bool {
        self.form.iter().any(|row| !row.is_blank())
    }

    /// Every variable in the texts, in the order of appearance. A half typed text has none.
    pub fn variable_names(&self) -> Vec<String> {
        let rows = [&self.headers, &self.form, &self.expectations].into_iter().flatten();
        let mut texts = vec![&self.url];
        texts.extend(rows.map(|row| &row.value));
        texts.extend([&self.body, &self.query, &self.query_variables]);
        if self.auth.kind != AuthKind::None {
            texts.extend([&self.auth.name, &self.auth.secret]);
        }
        let mut names: Vec<String> = Vec::new();
        for segment in texts.into_iter().flat_map(|text| template::parse(text).unwrap_or_default()) {
            if let Segment::Variable(variable) = segment
                && !names.iter().any(|name| name == variable.name)
            {
                names.push(variable.name.to_owned());
            }
        }
        names
    }

    fn graphql(&self) -> Result<Option<GraphQl>> {
        let variables = Some(self.query_variables.clone()).filter(|text| !text.trim().is_empty());
        if self.query.trim().is_empty() {
            ensure!(variables.is_none(), "the GraphQL variables need a query");
            return Ok(None);
        }
        Ok(Some(GraphQl { query: self.query.clone(), variables }))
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
        draft.captures.retain(|row| !row.is_blank());
        draft.expectations.retain(|row| !row.is_blank());
        if draft.auth.kind == AuthKind::None {
            draft.auth = AuthDraft::default();
        }
        draft
    }
}

impl AuthDraft {
    fn to_auth(&self) -> Result<Option<Auth>> {
        let (name, secret) = (self.name.trim(), self.secret.trim());
        let written = match self.kind {
            AuthKind::None => return Ok(None),
            AuthKind::Bearer => format!("bearer {secret}"),
            AuthKind::Basic => format!("basic {name}:{secret}"),
            AuthKind::Header => format!("header {name}: {secret}"),
            AuthKind::Query => format!("query {name}={secret}"),
        };
        Auth::try_from(written).context("login").map(Some)
    }
}

impl From<&Auth> for AuthDraft {
    fn from(auth: &Auth) -> Self {
        let (kind, name, secret) = match auth.clone() {
            Auth::Bearer(token) => (AuthKind::Bearer, String::new(), token),
            Auth::Basic { user, password } => (AuthKind::Basic, user, password),
            Auth::Header { name, value } => (AuthKind::Header, name, value),
            Auth::Query { name, value } => (AuthKind::Query, name, value),
        };
        Self { kind, name, secret }
    }
}

fn capture_row(capture: &Capture) -> Row {
    Row { name: capture.name.clone(), value: capture.source.to_string() }
}

fn to_capture(row: Row) -> Result<Capture> {
    ensure!(!row.name.contains('='), "a variable name cannot contain `=`");
    let name = row.name.trim();
    Capture::try_from(format!("{name} = {}", row.value)).with_context(|| format!("capture {name}"))
}

fn expectation_row(expectation: &Expectation) -> Row {
    Row { name: String::new(), value: expectation.text().to_owned() }
}

fn to_expectation(row: Row) -> Result<Expectation> {
    Expectation::try_from(row.value).context("expectation")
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
