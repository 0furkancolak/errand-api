use super::*;

fn no_secrets() -> Secrets {
    Secrets::new([])
}

#[test]
fn hides_secrets_in_json_bodies() {
    let body = br#"{"access_token": "hunter2", "user": {"password": 7, "name": "Ada", "session": null},
        "tokens": ["hunter2"], "next": "https://h.test/?page=2&token=hunter2"}"#;
    let masked: Value = serde_json::from_str(&masked_body(body, &no_secrets()).unwrap()).unwrap();
    assert_eq!(masked["access_token"], MASK);
    assert_eq!(masked["user"], serde_json::json!({"password": MASK, "name": "Ada", "session": null}));
    assert_eq!(masked["next"], "https://h.test/?page=2&token=***");
    assert!(!masked.to_string().contains("hunter2"), "{masked}");
}

#[test]
fn keeps_text_and_skips_binary_data() {
    assert_eq!(masked_body(b"plain", &no_secrets()).unwrap(), "plain");
    assert_eq!(masked_body(b"\xff\x00", &no_secrets()), None);
}

#[test]
fn hides_known_values_in_any_field() {
    let secrets = Secrets::new(["hunter\"2", "123456"]);
    let body = br#"{"data": {"i": "hunter\"2", "nested": "{\"i\": \"hunter\\\"2\"}"},
        "pin": 123456, "count": 12, "hunter\"2": true, "log": ["got aHVudGVyIjI="]}"#;
    let masked: Value = serde_json::from_str(&masked_body(body, &secrets).unwrap()).unwrap();
    let expected = serde_json::json!({"data": {"i": MASK, "nested": "{\"i\": \"***\"}"},
        "pin": MASK, "count": 12, MASK: true, "log": ["got ***"]});
    assert_eq!(masked, expected);
}

#[test]
fn hides_a_body_that_is_the_secret() {
    let secrets = Secrets::new([r#""hunter2""#]);
    assert_eq!(masked_body(b"\"hunter2\"\n", &secrets).unwrap(), "***\n");
}
