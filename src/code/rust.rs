use std::fmt::Write;

use anyhow::Result;

use super::pieces;
use crate::form::{FieldContent, FormField};
use crate::request::PlainRequest;
use crate::template::{Filter, Variable};

const VARIABLE_HELPER: &str = r#"
fn variable(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("set the environment variable {name}"))
}
"#;
const URL_HELPER: &str = r#"
fn encode_for_url(text: String) -> String {
    let keep = |byte: u8| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte);
    text.bytes().map(|byte| if keep(byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect()
}
"#;
const JSON_HELPER: &str = r#"
fn escape_for_json(text: String) -> String {
    let escape = |c: char| match c {
        '"' | '\\' => format!("\\{c}"),
        c if c < ' ' => format!("\\u{:04x}", u32::from(c)),
        c => c.to_string(),
    };
    text.chars().map(escape).collect()
}
"#;
const HELPERS: [(&str, &str); 3] =
    [("variable(", VARIABLE_HELPER), ("encode_for_url(", URL_HELPER), ("escape_for_json(", JSON_HELPER)];

pub fn write(request: &PlainRequest, _: &mut Vec<String>) -> Result<String> {
    let features = if request.form.is_empty() { "\"blocking\"" } else { "\"blocking\", \"multipart\"" };
    let mut main = String::from("fn main() -> Result<(), Box<dyn std::error::Error>> {\n");
    main += "    let no_redirects = reqwest::redirect::Policy::none();\n";
    main += "    let client = reqwest::blocking::Client::builder().redirect(no_redirects).build()?;\n";
    if !request.form.is_empty() {
        main += "    let form = reqwest::blocking::multipart::Form::new()";
        for field in &request.form {
            write!(main, "\n        {}", form_part(field)?)?;
        }
        main += ";\n";
    }
    let method = request.method;
    writeln!(
        main,
        "    let response = client\n        .request(reqwest::Method::{method}, {})",
        text(&request.url)?
    )?;
    for header in &request.headers {
        writeln!(main, "        .header({:?}, {})", header.name, text(&header.value)?)?;
    }
    if let Some((user, password)) = &request.basic {
        writeln!(main, "        .basic_auth({}, Some({}))", text(user)?, text(password)?)?;
    }
    if let Some(body) = &request.body {
        writeln!(main, "        .body({})", text(body)?)?;
    } else if !request.form.is_empty() {
        main += "        .multipart(form)\n";
    }
    main += "        .send()?;\n    println!(\"{}\", response.status());\n    println!(\"{}\", response.text()?);\n    Ok(())\n}";

    let helpers: String =
        HELPERS.iter().filter(|(call, _)| main.contains(call)).map(|(_, helper)| *helper).collect();
    let gap = if helpers.is_empty() { "\n" } else { "" };
    Ok(format!(
        "// Cargo.toml: reqwest = {{ version = \"0.12\", features = [{features}] }}\n{gap}{helpers}{}{main}",
        if helpers.is_empty() { "" } else { "\n" }
    ))
}

fn form_part(field: &FormField) -> Result<String> {
    Ok(match &field.content {
        FieldContent::Text(value) => format!(".text({:?}, {})", field.name, text(value)?),
        FieldContent::File { path, content_type: None } => {
            format!(".file({:?}, {})?", field.name, text(path)?)
        }
        FieldContent::File { path, content_type: Some(kind) } => format!(
            ".part({:?}, reqwest::blocking::multipart::Part::file({})?.mime_str({kind:?})?)",
            field.name,
            text(path)?
        ),
    })
}

fn text(value: &str) -> Result<String> {
    let mut pieces = pieces(value, |text| format!("{text:?}"), read)?;
    if pieces.len() == 1 {
        return Ok(pieces.remove(0));
    }
    // An array needs items of one type.
    let borrowed =
        pieces.into_iter().map(|piece| if piece.starts_with('"') { piece } else { format!("&{piece}") });
    Ok(format!("[{}].concat()", borrowed.collect::<Vec<_>>().join(", ")))
}

fn read(variable: Variable) -> String {
    let value = format!("variable({:?})", variable.name);
    match variable.filter {
        Some(Filter::Url) => format!("encode_for_url({value})"),
        Some(Filter::Json) => format!("escape_for_json({value})"),
        None => value,
    }
}
