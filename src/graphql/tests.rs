use super::*;

#[test]
fn becomes_a_json_body() {
    let request = GraphQl {
        query: "query($id: ID!) {\n  user(id: $id) { name(as: \"{{style}}\") }\n}".to_owned(),
        variables: Some(r#"{"id": "{{id|json}}"}"#.to_owned()),
    };
    let body = template::expand(&request.to_body().unwrap(), |_| Some("a\"b")).unwrap();
    check_body(&body).unwrap();
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["query"], "query($id: ID!) {\n  user(id: $id) { name(as: \"a\"b\") }\n}");
    assert_eq!(body["variables"]["id"], "a\"b");
}

#[test]
fn variables_must_be_an_object() {
    for variables in ["[1]", "7", "{\"id\": }", "{}, \"x\": 1, {"] {
        let request = GraphQl { query: "{ a }".to_owned(), variables: Some(variables.to_owned()) };
        assert!(check_body(&request.to_body().unwrap()).is_err(), "{variables}");
    }
    let without = GraphQl { query: "{ a }".to_owned(), variables: Some("  ".to_owned()) };
    assert_eq!(without.to_body().unwrap(), r#"{"query": "{ a }"}"#);
}
