use anyhow::{Result, bail};

const OPEN: &str = "{{";
const CLOSE: &str = "}}";

#[derive(Debug, PartialEq)]
enum Segment<'a> {
    Literal(&'a str),
    Variable(&'a str),
}

/// Replaces every `{{name}}`. Replaced values are not scanned again.
pub fn expand<'v>(template: &str, lookup: impl Fn(&str) -> Option<&'v str>) -> Result<String> {
    let mut expanded = String::with_capacity(template.len());
    for segment in parse(template)? {
        match segment {
            Segment::Literal(text) => expanded.push_str(text),
            Segment::Variable(name) => match lookup(name) {
                Some(value) => expanded.push_str(value),
                None => bail!("unknown variable `{name}`"),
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
        Segment::Variable(name) => variable(name),
    });
    Ok(mapped.collect())
}

pub fn variable(name: &str) -> String {
    format!("{OPEN}{name}{CLOSE}")
}

/// The text before the first variable, or all of it when there is none.
pub fn literal_start(template: &str) -> &str {
    template.split_once(OPEN).map_or(template, |(literal, _)| literal)
}

pub fn is_variable_name(name: &str) -> bool {
    let starts_well = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
    starts_well && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn parse(template: &str) -> Result<Vec<Segment<'_>>> {
    let mut segments = Vec::new();
    let mut rest = template;
    while let Some((literal, after_open)) = rest.split_once(OPEN) {
        // Messages give a position, not the text, because a template may hold a secret.
        let position = template.len() - after_open.len();
        let Some((name, after_close)) = after_open.split_once(CLOSE) else {
            bail!("`{OPEN}` at byte {position} is never closed");
        };
        let name = name.trim();
        if !is_variable_name(name) {
            bail!("invalid variable name at byte {position}; use letters, digits, `_`, `-` and `.`");
        }
        segments.push(Segment::Literal(literal));
        segments.push(Segment::Variable(name));
        rest = after_close;
    }
    segments.push(Segment::Literal(rest));
    Ok(segments)
}

#[cfg(test)]
mod tests;
