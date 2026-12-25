use std::fmt;

use anyhow::{Result, bail};

use crate::percent;

const OPEN: &str = "{{";
const CLOSE: &str = "}}";

const FILTER_MARK: char = '|';

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment<'a> {
    Literal(&'a str),
    Variable(Variable<'a>),
}

/// `{{name}}`, or `{{name|url}}` when the value is changed to fit its place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Variable<'a> {
    pub name: &'a str,
    pub filter: Option<Filter>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Filter {
    /// Percent encoding, for one part of an address.
    Url,
    /// JSON escapes, for the inside of a quoted JSON string.
    Json,
}

impl Filter {
    const ALL: [Self; 2] = [Self::Url, Self::Json];

    fn name(self) -> &'static str {
        match self {
            Self::Url => "url",
            Self::Json => "json",
        }
    }

    fn apply(self, value: &str) -> String {
        match self {
            Self::Url => percent::encode(value),
            Self::Json => escape_json(value),
        }
    }
}

impl fmt::Display for Variable<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.filter {
            Some(filter) => write!(formatter, "{OPEN}{}{FILTER_MARK}{}{CLOSE}", self.name, filter.name()),
            None => write!(formatter, "{OPEN}{}{CLOSE}", self.name),
        }
    }
}

/// The text between the quotes of a JSON string.
pub fn escape_json(text: &str) -> String {
    let quoted = serde_json::Value::from(text).to_string();
    quoted[1..quoted.len() - 1].to_owned()
}

/// Replaces every `{{name}}`. Replaced values are not scanned again.
pub fn expand<'v>(template: &str, lookup: impl Fn(&str) -> Option<&'v str>) -> Result<String> {
    let mut expanded = String::with_capacity(template.len());
    for segment in parse(template)? {
        match segment {
            Segment::Literal(text) => expanded.push_str(text),
            Segment::Variable(Variable { name, filter }) => match (lookup(name), filter) {
                (Some(value), Some(filter)) => expanded.push_str(&filter.apply(value)),
                (Some(value), None) => expanded.push_str(value),
                (None, _) => bail!("unknown variable `{name}`"),
            },
        }
    }
    Ok(expanded)
}

pub fn check_syntax(template: &str) -> Result<()> {
    parse(template).map(drop)
}

pub fn has_variables(template: &str) -> bool {
    template.contains(OPEN)
}

pub fn starts_with_variable(template: &str) -> bool {
    template.starts_with(OPEN)
}

/// Changes the text around the variables and leaves the variables alone.
pub fn map_literals(template: &str, change: impl Fn(&str) -> String) -> Result<String> {
    let mapped = parse(template)?.into_iter().map(|segment| match segment {
        Segment::Literal(text) => change(text),
        Segment::Variable(variable) => variable.to_string(),
    });
    Ok(mapped.collect())
}

/// Makes a template fit into a JSON string: its text now, the values of its variables later.
pub fn into_json_string(template: &str) -> Result<String> {
    let mapped = parse(template)?.into_iter().map(|segment| match segment {
        Segment::Literal(text) => escape_json(text),
        Segment::Variable(variable) => {
            Variable { filter: variable.filter.or(Some(Filter::Json)), ..variable }.to_string()
        }
    });
    Ok(mapped.collect())
}

pub fn variable(name: &str) -> String {
    Variable { name, filter: None }.to_string()
}

/// The text before the first variable, or all of it when there is none.
pub fn literal_start(template: &str) -> &str {
    template.split_once(OPEN).map_or(template, |(literal, _)| literal)
}

pub fn is_variable_name(name: &str) -> bool {
    let starts_well = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
    starts_well && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

pub fn parse(template: &str) -> Result<Vec<Segment<'_>>> {
    let mut segments = Vec::new();
    let mut rest = template;
    while let Some((literal, after_open)) = rest.split_once(OPEN) {
        // Messages give a position, not the text, because a template may hold a secret.
        let position = template.len() - after_open.len();
        let Some((name, after_close)) = after_open.split_once(CLOSE) else {
            bail!("`{OPEN}` at byte {position} is never closed");
        };
        let (name, filter) = match name.split_once(FILTER_MARK) {
            Some((name, filter)) => (name.trim(), Some(filter.trim())),
            None => (name.trim(), None),
        };
        if !is_variable_name(name) {
            bail!("invalid variable name at byte {position}; use letters, digits, `_`, `-` and `.`");
        }
        let filter = match filter {
            Some(filter) => match Filter::ALL.into_iter().find(|known| known.name() == filter) {
                Some(filter) => Some(filter),
                None => {
                    bail!("unknown filter at byte {position}; use `{{{{name|url}}}}` or `{{{{name|json}}}}`")
                }
            },
            None => None,
        };
        segments.push(Segment::Literal(literal));
        segments.push(Segment::Variable(Variable { name, filter }));
        rest = after_close;
    }
    segments.push(Segment::Literal(rest));
    Ok(segments)
}

#[cfg(test)]
mod tests;
