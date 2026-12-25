use anyhow::Result;
use ureq::http::header;

use super::Noted;
use crate::code::secrets;
use crate::form::{FieldContent, FormField};
use crate::request::{Header, Method, PlainRequest, SavedRequest};
use crate::shell_words::quote;

const LINE_BREAK: &str = " \\\n  ";
/// curl gives these characters a meaning of its own in addresses.
const GLOB_CHARACTERS: [char; 4] = ['{', '}', '[', ']'];

/// Variables stay as `{{name}}`. A secret written into the request itself becomes a variable too.
pub fn export(request: &SavedRequest) -> Result<Noted<String>> {
    let mut notes = Vec::new();
    let request = secrets::hide(request.to_plain()?, &mut notes);
    let mut parts = vec!["curl".to_owned()];
    parts.extend(method_option(&request));
    parts.extend(request.basic.iter().map(|(user, password)| option("-u", &format!("{user}:{password}"))));
    parts.extend(request.headers.iter().map(header_option));
    if request.body.is_some() && !request.headers.iter().any(|h| h.is(&header::CONTENT_TYPE)) {
        // Without this curl would announce a type that the saved request does not have.
        parts.push(option("-H", "Content-Type:"));
    }
    parts.extend(request.body.iter().map(|body| option("--data-raw", body)));
    parts.extend(request.form.iter().map(form_option));
    parts.push(address(&request.url));
    Ok(Noted { value: parts.join(LINE_BREAK), notes })
}

fn option(name: &str, value: &str) -> String {
    format!("{name} {}", quote(value))
}

fn method_option(request: &PlainRequest) -> Option<String> {
    let has_content = request.body.is_some() || !request.form.is_empty();
    let implied = if has_content { Method::Post } else { Method::Get };
    match request.method {
        Method::Head => Some("--head".to_owned()),
        method if method == implied => None,
        method => Some(option("-X", &method.to_string())),
    }
}

fn header_option(header: &Header) -> String {
    if header.value.is_empty() {
        // curl removes a header that is written as `Name:`.
        return option("-H", &format!("{};", header.name));
    }
    option("-H", &format!("{}: {}", header.name, header.value))
}

fn form_option(field: &FormField) -> String {
    match &field.content {
        FieldContent::Text(text) => option("--form-string", &format!("{}={text}", field.name)),
        FieldContent::File { .. } => option("-F", &String::from(field.clone())),
    }
}

fn address(url: &str) -> String {
    let globs = url.contains(GLOB_CHARACTERS);
    if globs { option("--globoff", url) } else { quote(url) }
}
