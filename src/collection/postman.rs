//! Postman collections, versions 2.0 and 2.1.

use anyhow::{Context, Result, bail};
use clap::ValueEnum;
use serde_json::Value;
use ureq::http::header;

use super::Import;
use super::secret_values::VariableList;
use crate::auth::Auth;
use crate::form::{FieldContent, FormField};
use crate::graphql::GraphQl;
use crate::percent;
use crate::request::{Header, Method, SavedRequest};
use crate::rule::plain_text;
use crate::template::{map_literals, starts_with_variable, variable};

const FORM_TYPE: &str = "application/x-www-form-urlencoded";
const JSON_TYPE: &str = "application/json";

pub fn read(document: &Value, import: &mut Import) -> Result<String> {
    for entry in items(&document["variable"]) {
        import.variables.add(text(&entry["key"]), &plain_text(&entry["value"]));
    }
    let mut scripts = 0;
    read_items(&document["item"], &mut Vec::new(), &document["auth"], &mut scripts, import)?;
    if scripts > 0 || !items(&document["event"]).is_empty() {
        import
            .notes
            .push("scripts were left out; `--expect` and `--capture` can replace most of them".to_owned());
    }
    Ok(text(&document["info"]["name"]).to_owned())
}

/// Folders pass their way to log in on to what they hold.
fn read_items(
    list: &Value,
    folders: &mut Vec<String>,
    outer_auth: &Value,
    scripts: &mut usize,
    import: &mut Import,
) -> Result<()> {
    for item in items(list) {
        let title = text(&item["name"]);
        *scripts += usize::from(!items(&item["event"]).is_empty());
        if item["item"].is_array() {
            let auth = if item["auth"].is_object() { &item["auth"] } else { outer_auth };
            folders.push(title.to_owned());
            read_items(&item["item"], folders, auth, scripts, import)?;
            folders.pop();
        } else {
            let request = read_request(&item["request"], outer_auth, &mut import.variables);
            import.add(folders, title, request)?;
        }
    }
    Ok(())
}

fn read_request(request: &Value, outer_auth: &Value, variables: &mut VariableList) -> Result<SavedRequest> {
    let method = match text(&request["method"]) {
        "" => Method::Get,
        name => Method::from_str(name, true).ok().context("its method is not supported")?,
    };
    let mut read = SavedRequest { method, url: read_url(&request["url"])?, ..Default::default() };
    for header in items(&request["header"]).iter().filter(|header| is_enabled(header)) {
        let name = text(&header["key"]);
        let value = variables.move_in_if_secret(name, text(&header["value"]));
        // Headers that are set automatically are refused here and not needed.
        read.headers.extend(Header::try_from(format!("{name}: {value}")).ok());
    }
    read_body(&request["body"], &mut read, variables)?;
    let auth = if request["auth"].is_object() { &request["auth"] } else { outer_auth };
    if !read.headers.iter().any(|header| header.is(&header::AUTHORIZATION)) {
        read.auth = read_auth(auth, variables)?;
    }
    Ok(read)
}

fn read_url(url: &Value) -> Result<String> {
    let raw = url.as_str().or(url["raw"].as_str()).context("it has no address")?;
    let address = map_literals(raw.trim(), |text| text.replace(' ', "%20"))?;
    let path_end = address.find(['?', '#']).unwrap_or(address.len());
    let mut path = address[..path_end].to_owned();
    for parameter in items(&url["variable"]) {
        let name = text(&parameter["key"]);
        let value = match text(&parameter["value"]) {
            "" => variable(name),
            value => value.to_owned(),
        };
        let fill = |part| if str::strip_prefix(part, ':') == Some(name) { value.as_str() } else { part };
        path = path.split('/').map(fill).collect::<Vec<_>>().join("/");
    }
    let address = path + &address[path_end..];
    let is_complete = address.contains("://") || starts_with_variable(&address);
    Ok(if is_complete { address } else { format!("http://{address}") })
}

fn read_body(body: &Value, request: &mut SavedRequest, variables: &mut VariableList) -> Result<()> {
    match text(&body["mode"]) {
        "" => {}
        "raw" => {
            let raw = text(&body["raw"]);
            request.body = Some(raw.to_owned()).filter(|raw| !raw.is_empty());
            if request.body.is_some() && body["options"]["raw"]["language"] == "json" {
                add_type(request, JSON_TYPE)?;
            }
        }
        "urlencoded" => {
            let mut pairs = Vec::new();
            for field in items(&body["urlencoded"]).iter().filter(|field| is_enabled(field)) {
                let name = text(&field["key"]);
                let value = variables.move_in_if_secret(name, text(&field["value"]));
                pairs.push(format!("{}={}", percent::encode(name), map_literals(&value, percent::encode)?));
            }
            request.body = Some(pairs.join("&"));
            add_type(request, FORM_TYPE)?;
        }
        "formdata" => {
            for field in items(&body["formdata"]).iter().filter(|field| is_enabled(field)) {
                request.form.push(read_form_field(field, variables)?);
            }
            request.headers.retain(|header| !header.is(&header::CONTENT_TYPE));
        }
        "graphql" => {
            let variables = text(&body["graphql"]["variables"]);
            request.graphql = Some(GraphQl {
                query: text(&body["graphql"]["query"]).to_owned(),
                variables: Some(variables.to_owned()).filter(|variables| !variables.is_empty()),
            });
        }
        _ => bail!("its kind of body is not supported"),
    }
    Ok(())
}

fn read_form_field(field: &Value, variables: &mut VariableList) -> Result<FormField> {
    let name = text(&field["key"]).to_owned();
    let content = if field["type"] == "file" {
        let path = field["src"].as_str().or(field["src"][0].as_str()).unwrap_or_default();
        // Postman does not always keep the path. The variable then asks for it.
        let path = if path.is_empty() { variable("file") } else { path.to_owned() };
        FieldContent::File { path, content_type: None }
    } else {
        FieldContent::Text(variables.move_in_if_secret(&name, text(&field["value"])))
    };
    Ok(FormField { name, content })
}

fn read_auth(auth: &Value, variables: &mut VariableList) -> Result<Option<Auth>> {
    let kind = text(&auth["type"]);
    let settings = &auth[kind];
    let mut secret = |name: &str| match setting(settings, name).as_str() {
        "" => variable(name),
        value => variables.move_in(name, value),
    };
    let written = match kind {
        "" | "noauth" => return Ok(None),
        "bearer" => format!("bearer {}", secret("token")),
        "basic" => {
            let password = secret("password");
            format!("basic {}:{password}", setting(settings, "username"))
        }
        "apikey" => {
            let (name, value) = (setting(settings, "key"), secret("value"));
            if setting(settings, "in") == "query" {
                format!("query {name}={value}")
            } else {
                format!("header {name}: {value}")
            }
        }
        _ => bail!("its way to log in is not supported"),
    };
    Auth::try_from(written).map(Some)
}

/// Version 2.1 writes a list of keys and values, version 2.0 an object.
fn setting(settings: &Value, name: &str) -> String {
    let listed = items(settings).iter().find(|entry| entry["key"] == name).map(|entry| &entry["value"]);
    let value = listed.or(settings.get(name)).unwrap_or(&Value::Null);
    if value.is_null() { String::new() } else { plain_text(value) }
}

fn add_type(request: &mut SavedRequest, content_type: &str) -> Result<()> {
    if !request.headers.iter().any(|header| header.is(&header::CONTENT_TYPE)) {
        request.headers.push(Header::try_from(format!("Content-Type: {content_type}"))?);
    }
    Ok(())
}

fn items(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn is_enabled(entry: &Value) -> bool {
    entry["disabled"] != true
}
