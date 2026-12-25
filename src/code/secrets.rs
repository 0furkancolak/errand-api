//! Replaces secrets that were written into a request by variables, so that it can be shared.

use crate::form::{FieldContent, FormField};
use crate::mask::{is_sensitive, mask_user_info};
use crate::request::PlainRequest;
use crate::template;

pub fn hide(mut request: PlainRequest, notes: &mut Vec<String>) -> PlainRequest {
    for header in &mut request.headers {
        header.value = hide_literal(&header.name, &header.value, notes);
    }
    for field in &mut request.form {
        hide_in_field(field, notes);
    }
    request.url = hide_in_query(&mask_user_info(&request.url), notes);
    request
}

fn hide_in_field(field: &mut FormField, notes: &mut Vec<String>) {
    if let FieldContent::Text(text) = &mut field.content {
        *text = hide_literal(&field.name, text, notes);
    }
}

fn hide_in_query(url: &str, notes: &mut Vec<String>) -> String {
    let Some((path, query)) = url.split_once('?') else {
        return url.to_owned();
    };
    let parameters: Vec<String> = query
        .split('&')
        .map(|parameter| match parameter.split_once('=') {
            Some((name, value)) => format!("{name}={}", hide_literal(name, value, notes)),
            None => parameter.to_owned(),
        })
        .collect();
    format!("{path}?{}", parameters.join("&"))
}

fn hide_literal(name: &str, value: &str, notes: &mut Vec<String>) -> String {
    if !is_sensitive(name) || value.is_empty() || template::has_variables(value) {
        return value.to_owned();
    }
    let placeholder = template::variable(&variable_name(name));
    notes.push(format!("the value of {name} is secret, so {placeholder} was written in its place"));
    placeholder
}

pub fn variable_name(name: &str) -> String {
    let name = name.to_ascii_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "_");
    if template::is_variable_name(&name) { name } else { format!("_{name}") }
}
