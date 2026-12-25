use super::*;

#[test]
fn tells_a_search_from_a_request() {
    for (line, expected) in [
        ("", Input::Search),
        ("get order", Input::Search),
        ("curl", Input::Search),
        ("list {{base", Input::Search),
        ("post {{base_url}}/x", Input::Request),
        ("https://h.test", Input::Request),
        ("{{base_url}}/x", Input::Request),
        ("curl h.test", Input::Curl),
    ] {
        assert_eq!(recognize(line), expected, "{line}");
    }
}

#[test]
fn reads_method_address_and_body() {
    let read = |line: &str| {
        let request = read_request(line).unwrap().value;
        (request.method.to_string(), request.url, request.body)
    };
    let body = Some(r#"{"a": "{{x}}"}"#.to_owned());
    assert_eq!(read(r#"put {{ base }}/u  {"a": "{{x}}"}"#), ("PUT".into(), "{{ base }}/u".into(), body));
    assert_eq!(read("http://h.test/ text").0, "POST");
    assert_eq!(read(" http://h.test/ "), ("GET".into(), "http://h.test/".into(), None));
    assert_eq!(read("curl -d x h.test").1, "http://h.test");
    assert!(read_request("HEAD http://h.test/ body").is_err());
}

#[test]
fn suggests_a_name() {
    let name = |line: &str| suggest_name(&read_request(line).unwrap().value);
    assert_eq!(name("POST {{base_url}}/api/users/{{id}}?x=1"), "post-users");
    assert_eq!(name("https://h.test/User_List.json"), "get-user-list-json");
    assert_eq!(name("https://h.test"), "get-request");
}

#[test]
fn a_json_body_gets_its_content_type() {
    let headers = |line: &str| read_request(line).unwrap().value.headers.len();
    assert_eq!(headers(r#"POST {{base}}/ {"a": "{{x}}"}"#), 1);
    assert_eq!([headers("POST {{base}}/ plain text"), headers("{{base}}/")], [0, 0]);
}

#[test]
fn reads_a_pasted_command_that_lost_its_line_ends() {
    let request = read_request(r#"curl http://h.test/ \   -H 'X-A: a \ b' \ -d "c \"\ d""#).unwrap().value;
    assert_eq!(request.url, "http://h.test/");
    assert_eq!(request.headers[0].value, r"a \ b");
    assert_eq!(request.body.unwrap(), r#"c "\ d"#);
}
