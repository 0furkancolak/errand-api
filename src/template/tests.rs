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

#[test]
fn a_filter_makes_a_value_fit_its_place() {
    let lookup = |_: &str| Some("a \"b\"&c/ğ");
    assert_eq!(expand("{{x|url}}", lookup).unwrap(), "a%20%22b%22%26c%2F%C4%9F");
    assert_eq!(expand("{{ x | json }}", lookup).unwrap(), "a \\\"b\\\"&c/ğ");
    assert_eq!(expand("{{x}}", lookup).unwrap(), "a \"b\"&c/ğ");
    assert!(error_of("{{host|nope}}").contains("unknown filter at byte 2"));
}

#[test]
fn keeps_filters_when_the_text_around_them_changes() {
    assert_eq!(map_literals("a{{x|url}}b", str::to_uppercase).unwrap(), "A{{x|url}}B");
    assert_eq!(into_json_string("\"{{x}}{{y|url}}").unwrap(), "\\\"{{x|json}}{{y|url}}");
}
