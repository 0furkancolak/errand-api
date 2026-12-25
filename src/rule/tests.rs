use ureq::http::HeaderValue;

use super::*;

const BODY: &str = r#"{"user": {"name": "Ada", "token": "hunter2"}, "ids": [1, 2], "big": 12345678901234567890, "price": 1.50}"#;

fn check(rule: &str) -> Check {
    let mut headers = HeaderMap::new();
    headers.insert("content-type", HeaderValue::from_static("application/json; charset=utf-8"));
    headers.insert("set-cookie", HeaderValue::from_static("a=hunter2"));
    let evidence = Evidence::new(StatusCode::CREATED, Duration::from_millis(40), &headers, BODY.as_bytes());
    let expectation = Expectation::try_from(rule.to_owned()).unwrap();
    expectation.check(&evidence, |text| Ok(text.replace("{{name}}", "Ada")))
}

#[test]
fn accepts_what_holds() {
    for rule in [
        "status 201",
        "status 2xx",
        "status != 404",
        "time < 500 ms",
        "header Content-Type contains json",
        "header X-Other missing",
        "json $.user.name == Ada",
        "json $.user.name == \"Ada\"",
        "json $.user.name == {{name}}",
        "json $.ids contains 2",
        "json $.user contains name",
        "json $.big == 12345678901234567890",
        "json $.price == 1.5",
        "json $.price >= 1.5",
        "json $.ids == [1, 2]",
        "json $.user exists",
        "body contains hunter2",
    ] {
        assert_eq!(check(rule).verdict, Verdict::Passed, "{rule}");
    }
}

#[test]
fn tells_what_it_found_instead() {
    let failure = |rule: &str| match check(rule).verdict {
        Verdict::Failed(reason) => reason,
        Verdict::Passed => panic!("{rule} passed"),
    };
    assert_eq!(failure("status 200"), "got 201");
    assert_eq!(failure("status 4xx"), "got 201");
    assert_eq!(failure("json $.user.name == Bob"), "got \"Ada\"");
    assert_eq!(failure("json $.nope == 1"), "got nothing");
    assert_eq!(failure("json $.big == 12345678901234567891"), "got 12345678901234567890");
    assert_eq!(failure("json $.user.token == x"), "got ***");
    assert_eq!(failure("header Set-Cookie missing"), "got ***");
}

#[test]
fn rejects_rules_that_cannot_be_checked() {
    for rule in [
        "",
        "status",
        "status abc",
        "status 9xx",
        "time fast",
        "json $.a",
        "json a == 1",
        "header",
        "x == 1",
        "json $.a == {{",
    ] {
        assert!(Expectation::try_from(rule.to_owned()).is_err(), "{rule:?}");
    }
}

#[test]
fn captures_values_as_text() {
    let headers = HeaderMap::new();
    let evidence = Evidence::new(StatusCode::OK, Duration::ZERO, &headers, BODY.as_bytes());
    let capture = |text: &str| Capture::try_from(text.to_owned()).unwrap().read(&evidence);
    assert_eq!(capture("token = json $.user.token").unwrap(), "hunter2");
    assert_eq!(capture("id=json $.ids[1]").unwrap(), "2");
    assert_eq!(capture("all = json $.ids").unwrap(), "[1,2]");
    assert_eq!(capture("s = status").unwrap(), "200");
    let error = capture("x = header Location").unwrap_err().to_string();
    assert_eq!(error, "no header location in the response");
}

#[test]
fn a_capture_is_written_the_way_it_is_read() {
    let capture = Capture::try_from("  next=header Location ".to_owned()).unwrap();
    assert_eq!(String::from(capture), "next = header location");
    for text in ["token", "a b = status", "a = json x", "a = status 200"] {
        assert!(Capture::try_from(text.to_owned()).is_err(), "{text:?}");
    }
}
