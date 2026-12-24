use super::*;

fn lookup(name: &str) -> Option<&'static str> {
    match name {
        "host" => Some("localhost"),
        "id" => Some("7"),
        "nested" => Some("{{host}}"),
        _ => None,
    }
}

fn error_of(template: &str) -> String {
    expand(template, lookup).unwrap_err().to_string()
}

#[test]
fn replaces_every_variable() {
    assert_eq!(expand("http://{{host}}/{{ id }}/x", lookup).unwrap(), "http://localhost/7/x");
}

#[test]
fn leaves_text_without_variables_alone() {
    let json = r#"{"a":{"b":1}}"#;
    assert_eq!(expand(json, lookup).unwrap(), json);
}

#[test]
fn does_not_expand_values_again() {
    assert_eq!(expand("{{nested}}", lookup).unwrap(), "{{host}}");
}

#[test]
fn names_the_unknown_variable() {
    assert_eq!(error_of("{{host}}/{{missing}}"), "unknown variable `missing`");
}

#[test]
fn rejects_broken_syntax_without_echoing_it() {
    assert!(error_of("abc{{host").contains("byte 5 is never closed"));
    assert!(error_of("{{}}").contains("invalid variable name"));
    let message = error_of("{{pass word}}");
    assert!(message.contains("invalid variable name") && !message.contains("pass word"));
}
