use std::fmt::Write;

use anyhow::Result;
use ureq::http::HeaderName;

use super::{pieces, quoted};
use crate::form::{FieldContent, FormField};
use crate::request::{Header, PlainRequest};
use crate::template::{Filter, Variable};

pub fn write(request: &PlainRequest, _: &mut Vec<String>) -> Result<String> {
    let mut call = String::from("response = requests.request(\n");
    writeln!(call, "    {},", quoted(&request.method.to_string()))?;
    writeln!(call, "    {},", text(&request.url)?)?;
    if !request.headers.is_empty() {
        call += "    headers={\n";
        for (name, value) in join_repeated(&request.headers) {
            writeln!(call, "        {}: {},", quoted(&name), text(&value)?)?;
        }
        call += "    },\n";
    }
    if let Some((user, password)) = &request.basic {
        writeln!(call, "    auth=(({}).encode(), ({}).encode()),", text(user)?, text(password)?)?;
    }
    if let Some(body) = &request.body {
        writeln!(call, "    data=({}).encode(),", text(body)?)?;
    }
    if !request.form.is_empty() {
        call += "    files=[\n";
        for field in &request.form {
            writeln!(call, "        ({}, {}),", quoted(&field.name), form_content(field)?)?;
        }
        call += "    ],\n";
    }
    call += "    allow_redirects=False,\n    timeout=30,\n)\nprint(response.status_code, response.text)";

    let modules = [("json", "json."), ("os", "os."), ("urllib.parse", "urllib.parse.")];
    let used = modules.iter().filter(|(_, prefix)| call.contains(prefix));
    let imports: String = used.map(|(module, _)| format!("import {module}\n")).collect();
    let gap = if imports.is_empty() { "" } else { "\n" };
    Ok(format!("# Needs the package `requests`.\n{imports}{gap}import requests\n\n{call}"))
}

/// A dictionary holds each name once, and HTTP allows to join the values.
fn join_repeated(headers: &[Header]) -> Vec<(String, String)> {
    let mut joined: Vec<(String, String)> = Vec::new();
    for header in headers {
        let is_same = |name: &str| HeaderName::from_bytes(name.as_bytes()).is_ok_and(|name| header.is(&name));
        match joined.iter_mut().find(|(name, _)| is_same(name)) {
            Some((_, value)) => *value = format!("{value}, {}", header.value),
            None => joined.push((header.name.clone(), header.value.clone())),
        }
    }
    joined
}

fn form_content(field: &FormField) -> Result<String> {
    Ok(match &field.content {
        FieldContent::Text(value) => format!("(None, {})", text(value)?),
        FieldContent::File { path, content_type } => {
            let path = text(path)?;
            let kind = content_type.as_deref().map(|kind| format!(", {}", quoted(kind))).unwrap_or_default();
            format!("(os.path.basename({path}), open({path}, \"rb\"){kind})")
        }
    })
}

fn text(value: &str) -> Result<String> {
    Ok(pieces(value, quoted, read)?.join(" + "))
}

fn read(variable: Variable) -> String {
    let value = format!("os.environ[{}]", quoted(variable.name));
    match variable.filter {
        Some(Filter::Url) => format!("urllib.parse.quote({value}, safe=\"\")"),
        Some(Filter::Json) => format!("json.dumps({value})[1:-1]"),
        None => value,
    }
}
