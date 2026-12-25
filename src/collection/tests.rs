use super::*;
use crate::store::RequestName;

const POSTMAN: &str = r#"{
  "info": {"name": "Shop API", "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"},
  "auth": {"type": "bearer", "bearer": [{"key": "token", "value": "hunter2"}]},
  "variable": [{"key": "base_url", "value": "http://h.test"}],
  "event": [{"listen": "test"}],
  "item": [
    {"name": "Orders", "item": [
      {"name": "Get order!", "request": {"method": "GET",
        "header": [{"key": "Accept", "value": "a/b"}, {"key": "X-Off", "value": "1", "disabled": true},
                   {"key": "Content-Length", "value": "5"}, {"key": "X-Api-Key", "value": "hunter3"}],
        "url": {"raw": "{{base_url}}/orders/:id?a=b c", "variable": [{"key": "id", "value": ""}]}}},
      {"name": "Get order!", "request": {"auth": {"type": "noauth"}, "url": "h.test/x"}}
    ]},
    {"name": "Form", "request": {"method": "POST", "url": "http://h.test/f",
      "auth": {"type": "basic", "basic": {"username": "ada", "password": "hunter4"}},
      "body": {"mode": "urlencoded", "urlencoded": [{"key": "a b", "value": "1&2"}, {"key": "c", "value": "{{c}}"}]}}},
    {"name": "Query", "request": {"method": "POST", "url": "http://h.test/q",
      "auth": {"type": "apikey", "apikey": [{"key": "key", "value": "k"}, {"key": "in", "value": "query"}]},
      "body": {"mode": "graphql", "graphql": {"query": "{ a }", "variables": "{}"}}}},
    {"name": "Time", "request": {"url": "http://h.test/{{$timestamp}}"}}
  ]
}"#;

const OPENAPI: &str = r##"
openapi: 3.0.3
info: {title: Pets, version: "1"}
servers: [{url: "https://pets.test/v1/"}]
security: [{key: []}]
paths:
  /pets/{petId}:
    parameters:
      - {name: petId, in: path, required: true, schema: {type: integer}, example: 7}
    get:
      operationId: showPetById
      tags: [Pets]
      parameters:
        - {name: "a b", in: query, required: true, schema: {type: string}}
        - {name: page, in: query, schema: {type: integer}}
    put:
      security: []
      requestBody: {$ref: "#/components/requestBodies/Pet"}
components:
  securitySchemes:
    key: {type: apiKey, in: header, name: X-Key}
  requestBodies:
    Pet:
      content:
        application/json: {schema: {$ref: "#/components/schemas/Pet"}}
  schemas:
    Pet:
      type: object
      properties:
        id: {type: integer, readOnly: true}
        name: {type: string, example: Karabaş}
        born: {type: string, format: date}
        parents: {type: array, items: {$ref: "#/components/schemas/Pet"}}
"##;

fn find<'c>(collection: &'c Collection, name: &str) -> &'c SavedRequest {
    let name = RequestName::parse(name).unwrap();
    let found = collection.requests.iter().find(|(known, _)| *known == name);
    &found.unwrap_or_else(|| panic!("no {name}")).1
}

fn headers(request: &SavedRequest) -> Vec<String> {
    request.headers.iter().cloned().map(String::from).collect()
}

#[test]
fn reads_a_postman_collection() {
    let collection = parse(POSTMAN).unwrap();
    assert_eq!((collection.title.as_str(), collection.requests.len()), ("shop-api", 4));

    let order = find(&collection, "orders/get-order");
    assert_eq!(order.url, "{{base_url}}/orders/{{id}}?a=b%20c");
    assert_eq!(headers(order), ["Accept: a/b", "X-Api-Key: {{x_api_key}}"]);
    assert_eq!(order.auth.clone().map(String::from).unwrap(), "bearer {{token}}");
    let second = find(&collection, "orders/get-order-2");
    assert_eq!((second.url.as_str(), &second.auth), ("http://h.test/x", &None));

    let form = find(&collection, "form");
    assert_eq!(form.body.as_deref(), Some("a%20b=1%262&c={{c}}"));
    assert_eq!(form.auth.clone().map(String::from).unwrap(), "basic ada:{{password}}");
    let query = find(&collection, "query");
    assert_eq!(query.graphql.as_ref().unwrap().query, "{ a }");

    let secrets: Vec<_> =
        collection.variables.iter().map(|(name, value)| format!("{name}={value}")).collect();
    assert_eq!(secrets[..3], ["base_url=http://h.test", "x_api_key=hunter3", "token=hunter2"]);
    assert_eq!(collection.notes.len(), 2, "{:?}", collection.notes);
    assert!(collection.notes[0].starts_with("`Time` was left out"));
}

#[test]
fn reads_an_openapi_description() {
    let collection = parse(OPENAPI).unwrap();
    let show = find(&collection, "pets/show-pet-by-id");
    assert_eq!(show.url, "{{base_url}}/pets/{{petId|url}}?a%20b={{a_b|url}}");
    assert_eq!(show.auth.clone().map(String::from).unwrap(), "header X-Key: {{api_key}}");
    let put = find(&collection, "put-pets-petid");
    assert_eq!((put.method.to_string().as_str(), &put.auth), ("PUT", &None));
    let body: Value = serde_json::from_str(put.body.as_deref().unwrap()).unwrap();
    assert_eq!(
        (&body["name"], &body["born"], body.get("id")),
        (&"Karabaş".into(), &"2026-01-31".into(), None)
    );
    assert_eq!(body["parents"][0]["name"], "Karabaş");
    let variables = [("base_url", "https://pets.test/v1"), ("petId", "7")];
    assert_eq!(collection.variables, variables.map(|(name, value)| (name.to_owned(), value.to_owned())));
}

#[test]
fn explains_what_it_cannot_read() {
    for (text, expected) in [
        ("{\"a\": 1}", "expected a Postman collection"),
        ("swagger: '2.0'", "Swagger 2"),
        ("a: [hunter2", "neither JSON nor YAML"),
        ("openapi: 3.0.0\npaths: {}", "no usable request"),
    ] {
        let message = parse(text).err().unwrap().to_string();
        assert!(message.contains(expected) && !message.contains("hunter2"), "{message}");
    }
}
