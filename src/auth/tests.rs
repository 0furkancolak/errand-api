use super::*;

#[test]
fn is_written_the_way_it_is_read() {
    for text in [
        "bearer {{token}}",
        "basic ada:{{password}}",
        "basic {{user}}:{{password}}",
        "header X-API-Key: {{key}}",
        "query api_key={{key|url}}",
    ] {
        assert_eq!(String::from(Auth::try_from(text.to_owned()).unwrap()), text);
    }
}

#[test]
fn refuses_a_secret_written_into_the_request() {
    for text in ["bearer hunter2", "basic {{user}}:hunter2", "header X-Key: hunter2", "query key=hunter2"] {
        let message = Auth::try_from(text.to_owned()).unwrap_err().to_string();
        assert!(message.contains("must come from a variable") && !message.contains("hunter2"), "{message}");
    }
}

#[test]
fn explains_the_form() {
    for text in ["", "digest {{x}}", "basic {{x}}", "header {{x}}", "bearer {{x"] {
        assert!(Auth::try_from(text.to_owned()).is_err(), "{text:?}");
    }
}
