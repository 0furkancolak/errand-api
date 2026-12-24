use ureq::http::header;

use super::Noted;
use crate::form::{FieldContent, FormField};
use crate::mask::{is_sensitive, mask_user_info};
use crate::request::{Header, Method, SavedRequest};
use crate::shell_words::quote;
use crate::template;

const LINE_BREAK: &str = " \\\n  ";
/// curl gives these characters a meaning of its own in addresses.
const GLOB_CHARACTERS: [char; 4] = ['{', '}', '[', ']'];

/// Variables stay as `{{name}}`. A secret written into the request itself becomes a variable too.
pub fn export(request: &SavedRequest) -> Noted<String> {
    let mut notes = Vec::new();
    let mut parts = vec!["curl".to_owned()];
    parts.extend(method_option(request));
    parts.extend(request.headers.iter().map(|header| header_option(header, &mut notes)));
    if request.body.is_some() && !request.headers.iter().any(|h| h.is(&header::CONTENT_TYPE)) {
        // Without this curl would announce a type that the saved request does not have.
        parts.push(option("-H", "Content-Type:"));
    }
    parts.extend(request.body.iter().map(|body| option("--data-raw", body)));
    parts.extend(request.form.iter().map(|field| form_option(field, &mut notes)));
    parts.push(address(&request.url, &mut notes));
    Noted { value: parts.join(LINE_BREAK), notes }
}

fn option(name: &str, value: &str) -> String {
    format!("{name} {}", quote(value))
}

fn method_option(request: &SavedRequest) -> Option<String> {
    let has_content = request.body.is_some() || !request.form.is_empty();
    let implied = if has_content { Method::Post } else { Method::Get };
    match request.method {
        Method::Head => Some("--head".to_owned()),
        method if method == implied => None,
        method => Some(option("-X", &method.to_string())),
    }
}

fn header_option(header: &Header, notes: &mut Vec<String>) -> String {
    let value = hide_literal_secret(&header.name, &header.value, notes);
    if value.is_empty() {
        // curl removes a header that is written as `Name:`.
        return option("-H", &format!("{};", header.name));
    }
    option("-H", &format!("{}: {value}", header.name))
}

fn form_option(field: &FormField, notes: &mut Vec<String>) -> String {
    match &field.content {
        FieldContent::Text(text) => {
            let text = hide_literal_secret(&field.name, text, notes);
            option("--form-string", &format!("{}={text}", field.name))
        }
        FieldContent::File { .. } => option("-F", &String::from(field.clone())),
    }
}

fn address(url: &str, notes: &mut Vec<String>) -> String {
    let url = hide_query_secrets(&mask_user_info(url), notes);
    let globs = url.contains(GLOB_CHARACTERS);
    if globs { option("--globoff", &url) } else { quote(&url) }
}

fn hide_query_secrets(url: &str, notes: &mut Vec<String>) -> String {
    let Some((path, query)) = url.split_once('?') else {
        return url.to_owned();
    };
    let parameters: Vec<String> = query
        .split('&')
        .map(|parameter| match parameter.split_once('=') {
            Some((name, value)) => format!("{name}={}", hide_literal_secret(name, value, notes)),
            None => parameter.to_owned(),
        })
        .collect();
    format!("{path}?{}", parameters.join("&"))
}

fn hide_literal_secret(name: &str, value: &str, notes: &mut Vec<String>) -> String {
    if !is_sensitive(name) || value.is_empty() || template::has_variables(value) {
        return value.to_owned();
    }
    let placeholder = template::variable(&variable_name(name));
    notes.push(format!("the value of {name} is secret, so {placeholder} was written in its place"));
    placeholder
}

fn variable_name(name: &str) -> String {
    let name = name.to_ascii_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "_");
    if template::is_variable_name(&name) { name } else { format!("_{name}") }
}
