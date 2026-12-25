//! OpenAPI 3 descriptions. Each operation becomes one request with example values.

use anyhow::{Context, Result};
use serde_json::Value;

use super::Import;
use super::openapi_example::{example_of, resolve};
use super::secret_values::VariableList;
use crate::auth::Auth;
use crate::code::secrets::variable_name;
use crate::form::{FieldContent, FormField};
use crate::percent;
use crate::request::{Header, Method, SavedRequest};
use crate::rule::{Expectation, plain_text};
use crate::template::{is_variable_name, variable};

const METHODS: [(&str, Method); 7] = [
    ("get", Method::Get),
    ("post", Method::Post),
    ("put", Method::Put),
    ("patch", Method::Patch),
    ("delete", Method::Delete),
    ("head", Method::Head),
    ("options", Method::Options),
];
const JSON_TYPE: &str = "application/json";
const MULTIPART_TYPE: &str = "multipart/form-data";
const FORM_TYPE: &str = "application/x-www-form-urlencoded";

pub fn read(document: &Value, import: &mut Import) -> Result<String> {
    let server = document["servers"][0]["url"].as_str().unwrap_or_default().trim_end_matches('/');
    if !server.contains("://") {
        import.notes.push("the file names no complete server address; set base_url yourself".to_owned());
    }
    import.variables.add("base_url", server);
    for (path, item) in document["paths"].as_object().context("the file has no paths")? {
        let item = resolve(document, item);
        for (name, method) in METHODS {
            let Some(operation) = item.get(name) else { continue };
            let title = operation["operationId"].as_str().map_or(format!("{name} {path}"), split_camel_case);
            let folder: Vec<String> = operation["tags"][0].as_str().map(str::to_owned).into_iter().collect();
            let mut reader = Reader { document, item, operation, variables: &mut import.variables };
            let request = reader.read(method, path);
            import.add(&folder, &title, request)?;
        }
    }
    Ok(document["info"]["title"].as_str().unwrap_or_default().to_owned())
}

/// `listUsers` becomes `list Users`, so that the words stay apart in the name.
fn split_camel_case(name: &str) -> String {
    let mut words = String::with_capacity(name.len() + 4);
    let mut after_lowercase = false;
    for character in name.chars() {
        if character.is_uppercase() && after_lowercase {
            words.push(' ');
        }
        after_lowercase = character.is_lowercase();
        words.push(character);
    }
    words
}

fn name_for(parameter: &str) -> String {
    if is_variable_name(parameter) { parameter.to_owned() } else { variable_name(parameter) }
}

struct Reader<'a> {
    document: &'a Value,
    item: &'a Value,
    operation: &'a Value,
    variables: &'a mut VariableList,
}

impl Reader<'_> {
    fn read(&mut self, method: Method, path: &str) -> Result<SavedRequest> {
        let mut request = SavedRequest {
            method,
            url: format!("{}{}", variable("base_url"), path.replace(' ', "%20")),
            expect: vec![Expectation::try_from("status 2xx".to_owned())?],
            ..Default::default()
        };
        self.read_parameters(&mut request)?;
        self.read_body(&mut request)?;
        request.auth = self.read_auth()?;
        Ok(request)
    }

    /// Only what must be sent is added. An operation can replace a parameter of its path.
    fn read_parameters(&mut self, request: &mut SavedRequest) -> Result<()> {
        let mut query = Vec::new();
        let lists = [&self.operation["parameters"], &self.item["parameters"]];
        let mut seen = Vec::new();
        for parameter in lists.into_iter().filter_map(Value::as_array).flatten() {
            let parameter = resolve(self.document, parameter);
            let (name, place) = (
                parameter["name"].as_str().unwrap_or_default(),
                parameter["in"].as_str().unwrap_or_default(),
            );
            if seen.contains(&(name, place)) || parameter["required"] != true {
                continue;
            }
            seen.push((name, place));
            let written = self.add_variable(name, parameter);
            match place {
                "path" => request.url = request.url.replace(&format!("{{{name}}}"), &written),
                "query" => query.push(format!("{}={written}", percent::encode(name))),
                // Headers that are set automatically are refused here and not needed.
                "header" => {
                    let value = variable(&name_for(name));
                    request.headers.extend(Header::try_from(format!("{name}: {value}")).ok());
                }
                _ => {}
            }
        }
        if !query.is_empty() {
            request.url = format!("{}?{}", request.url, query.join("&"));
        }
        Ok(())
    }

    /// Keeps the example of the file as the value, and returns the variable as it fits an address.
    fn add_variable(&mut self, name: &str, parameter: &Value) -> String {
        let variable = name_for(name);
        let example =
            [&parameter["example"], &parameter["schema"]["example"], &parameter["schema"]["default"]];
        if let Some(example) = example.into_iter().find(|example| !example.is_null()) {
            self.variables.add(&variable, &plain_text(example));
        }
        format!("{{{{{variable}|url}}}}")
    }

    fn read_body(&self, request: &mut SavedRequest) -> Result<()> {
        let content = &resolve(self.document, &self.operation["requestBody"])["content"];
        let Some(types) = content.as_object() else { return Ok(()) };
        let example = |kind: &str| example_of(self.document, &content[kind]);
        if let Some(json) = types.keys().find(|kind| kind.starts_with(JSON_TYPE) || kind.ends_with("+json")) {
            request.headers.push(Header::try_from(format!("Content-Type: {json}"))?);
            request.body = Some(serde_json::to_string_pretty(&example(json))?);
        } else if types.contains_key(MULTIPART_TYPE) {
            let schema = resolve(self.document, &content[MULTIPART_TYPE]["schema"]);
            for (name, value) in example(MULTIPART_TYPE).as_object().into_iter().flatten() {
                let is_file = schema["properties"][name]["format"] == "binary";
                let content = if is_file {
                    FieldContent::File { path: variable(&name_for(name)), content_type: None }
                } else {
                    FieldContent::Text(plain_text(value))
                };
                request.form.push(FormField { name: name.clone(), content });
            }
        } else if types.contains_key(FORM_TYPE) {
            let fields = example(FORM_TYPE);
            let pairs = fields.as_object().into_iter().flatten();
            let pairs = pairs.map(|(name, value)| {
                format!("{}={}", percent::encode(name), percent::encode(&plain_text(value)))
            });
            request.headers.push(Header::try_from(format!("Content-Type: {FORM_TYPE}"))?);
            request.body = Some(pairs.collect::<Vec<_>>().join("&"));
        }
        Ok(())
    }

    /// The first way to log in that the operation accepts.
    fn read_auth(&self) -> Result<Option<Auth>> {
        let requirements = self.operation.get("security").unwrap_or(&self.document["security"]);
        let Some(name) = requirements[0].as_object().and_then(|schemes| schemes.keys().next()) else {
            return Ok(None);
        };
        let scheme = resolve(self.document, &self.document["components"]["securitySchemes"][name]);
        let text = |key: &str| scheme[key].as_str().unwrap_or_default();
        let written = match (text("type"), text("in"), text("scheme")) {
            ("http", _, "basic") => "basic {{user}}:{{password}}".to_owned(),
            ("http", _, "bearer") | ("oauth2" | "openIdConnect", ..) => "bearer {{token}}".to_owned(),
            ("apiKey", "header", _) => format!("header {}: {{{{api_key}}}}", text("name")),
            ("apiKey", "query", _) => format!("query {}={{{{api_key|url}}}}", text("name")),
            _ => return Ok(None),
        };
        Auth::try_from(written).map(Some)
    }
}
