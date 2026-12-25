use super::*;

#[test]
fn hides_secrets_in_json_bodies() {
    let body = br#"{"access_token": "hunter2", "user": {"password": 7, "name": "Ada", "session": null},
        "tokens": ["hunter2"], "next": "https://h.test/?page=2&token=hunter2"}"#;
    let masked: Value = serde_json::from_str(&masked_body(body).unwrap()).unwrap();
    assert_eq!(masked["access_token"], MASK);
    assert_eq!(masked["user"], serde_json::json!({"password": MASK, "name": "Ada", "session": null}));
    assert_eq!(masked["next"], "https://h.test/?page=2&token=***");
    assert!(!masked.to_string().contains("hunter2"), "{masked}");
}

#[test]
fn keeps_text_and_skips_binary_data() {
    assert_eq!(masked_body(b"plain").unwrap(), "plain");
    assert_eq!(masked_body(b"\xff\x00"), None);
}
