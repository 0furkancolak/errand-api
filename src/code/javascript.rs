use std::fmt::Write;

use anyhow::Result;

use super::{pieces, quoted};
use crate::form::{FieldContent, FormField};
use crate::request::{Method, PlainRequest};
use crate::template::{Filter, Variable, has_variables};

const VARIABLE_HELPER: &str = "\
const variable = (name) => {
  if (process.env[name] === undefined) throw new Error(`set the environment variable ${name}`);
  return process.env[name];
};
";

pub fn write(request: &PlainRequest, notes: &mut Vec<String>) -> Result<String> {
    if request.method == Method::Get && (request.body.is_some() || !request.form.is_empty()) {
        notes.push("fetch refuses to send a body with GET".to_owned());
    }
    let mut code = String::from("// Node 18 or newer. Save it as request.mjs.\n");
    if request.form.iter().any(|field| matches!(field.content, FieldContent::File { .. })) {
        code += "import { readFile } from \"node:fs/promises\";\nimport { basename } from \"node:path\";\n";
    }
    let call = write_call(request)?;
    if call.contains("variable(") {
        write!(code, "\n{VARIABLE_HELPER}")?;
    }
    write!(code, "\n{call}\nconsole.log(response.status, await response.text());")?;
    Ok(code)
}

fn write_call(request: &PlainRequest) -> Result<String> {
    let mut code = String::new();
    if !request.form.is_empty() {
        code += "const form = new FormData();\n";
        for field in &request.form {
            code += &append_field(field)?;
        }
    }
    writeln!(code, "const response = await fetch({}, {{", text(&request.url)?)?;
    writeln!(code, "  method: {},", quoted(&request.method.to_string()))?;
    if !request.headers.is_empty() || request.basic.is_some() {
        code += "  headers: [\n";
        for header in &request.headers {
            writeln!(code, "    [{}, {}],", quoted(&header.name), text(&header.value)?)?;
        }
        if let Some((user, password)) = &request.basic {
            let credentials = text(&format!("{user}:{password}"))?;
            writeln!(
                code,
                "    [\"Authorization\", \"Basic \" + Buffer.from({credentials}).toString(\"base64\")],"
            )?;
        }
        code += "  ],\n";
    }
    if let Some(body) = &request.body {
        writeln!(code, "  body: {},", text(body)?)?;
    } else if !request.form.is_empty() {
        code += "  body: form,\n";
    }
    code += "  redirect: \"manual\",\n});";
    Ok(code)
}

fn append_field(field: &FormField) -> Result<String> {
    let name = quoted(&field.name);
    Ok(match &field.content {
        FieldContent::Text(value) => format!("form.append({name}, {});\n", text(value)?),
        FieldContent::File { path, content_type } => {
            let path = text(path)?;
            let options = match content_type {
                Some(kind) => format!(", {{ type: {} }}", quoted(kind)),
                None => String::new(),
            };
            format!("form.append({name}, new Blob([await readFile({path})]{options}), basename({path}));\n")
        }
    })
}

/// A plain string, or a template literal when it holds variables.
fn text(value: &str) -> Result<String> {
    if !has_variables(value) {
        return Ok(quoted(value));
    }
    let literal = |text: &str| {
        text.replace('\\', "\\\\").replace('`', "\\`").replace("${", "\\${").replace('\r', "\\r")
    };
    Ok(format!("`{}`", pieces(value, literal, |variable| format!("${{{}}}", read(variable)))?.concat()))
}

fn read(variable: Variable) -> String {
    let value = format!("variable({})", quoted(variable.name));
    match variable.filter {
        Some(Filter::Url) => format!("encodeURIComponent({value})"),
        Some(Filter::Json) => format!("JSON.stringify({value}).slice(1, -1)"),
        None => value,
    }
}
