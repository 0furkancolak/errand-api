use super::*;
use crate::form::FormField;
use crate::request::{Header, Method, SavedRequest};

/// Importing makes a path absolute, and this one is already.
const PICTURE: &str = if cfg!(windows) { r"C:\x y\z.png" } else { "/x y/z.png" };

fn request(command: &str) -> SavedRequest {
    import(command).unwrap().value
}

fn header_lines(request: &SavedRequest) -> Vec<String> {
    request.headers.iter().cloned().map(String::from).collect()
}

fn error_of(command: &str) -> String {
    format!("{:#}", import(command).err().unwrap())
}

#[test]
fn imports_a_command_copied_from_a_browser() {
    let command = r#"curl 'https://h.test/a?x=1' \
      -X 'PUT' \
      -H 'accept: application/json' \
      -H 'accept-encoding: gzip, br' \
      -b 'sid=1' \
      --data-raw $'{"a":"it\'s"}' --compressed"#;
    let imported = import(command).unwrap();
    let request = imported.value;
    assert_eq!((request.method, request.url.as_str()), (Method::Put, "https://h.test/a?x=1"));
    let expected =
        ["accept: application/json", "Cookie: sid=1", "Content-Type: application/x-www-form-urlencoded"];
    assert_eq!(header_lines(&request), expected);
    assert_eq!(request.body.as_deref(), Some(r#"{"a":"it's"}"#));
    assert!(imported.notes.iter().any(|note| note.contains("accept-encoding")));
    assert!(imported.notes.iter().any(|note| note.contains("Cookie")));
}

#[test]
fn understands_the_forms_options_come_in() {
    let combined = request("curl -sSLXPOST -HX-A:1 h.test/a");
    assert_eq!((combined.method, combined.url.as_str()), (Method::Post, "http://h.test/a"));
    assert_eq!(header_lines(&combined), ["X-A: 1"]);

    let query = request("curl -G h.test/a?x=1#f -d y=2 --data-urlencode 'z=a b&{{v}}'");
    assert_eq!((query.method, query.body.as_ref()), (Method::Get, None));
    assert_eq!(query.url, "http://h.test/a?x=1&y=2&z=a%20b%26{{v}}#f");

    let json = request("curl --json '{}' h.test");
    assert_eq!(header_lines(&json), ["Accept: application/json", "Content-Type: application/json"]);

    let basic = request("curl -u me:pw -I h.test");
    assert_eq!(
        (basic.method, header_lines(&basic)),
        (Method::Head, vec!["Authorization: Basic bWU6cHc=".into()])
    );

    let command = format!("curl h.test -F a=b -F 'f=@\"{PICTURE}\"' --form-string 'g=@h'");
    let form = request(&command);
    let fields: Vec<String> = form.form.into_iter().map(String::from).collect();
    assert_eq!(fields, ["a=b", &format!("f=@{PICTURE}"), "g=\\@h"]);
}

#[test]
fn shell_variables_keep_secrets_out() {
    let imported = import(r#"curl $URL/a -H "Authorization: Bearer $TOKEN""#).unwrap();
    assert_eq!(imported.value.url, "{{URL}}/a");
    assert_eq!(header_lines(&imported.value), ["Authorization: Bearer {{TOKEN}}"]);
    assert!(imported.notes.is_empty());
}

#[test]
fn refuses_what_it_would_get_wrong_without_echoing_secrets() {
    for (command, expected) in [
        ("wget h.test", "start with `curl`"),
        ("curl", "no address"),
        ("curl h.test other.test", "more than one address"),
        ("curl h.test --proxy hunter2", "--proxy"),
        ("curl h.test -x hunter2", "-x is not supported"),
        ("curl h.test -H", "needs a value"),
        ("curl h.test -H hunter2", "Name: value"),
        ("curl h.test -u hunter2", "password is expected"),
        ("curl h.test -b hunter2", "cookie files"),
        ("curl h.test -X hunter2", "unknown method"),
        ("curl h.test -F 'a=@b;filename=hunter2'", "file name"),
        ("curl ftp://h.test/hunter2", "http:// or https://"),
        ("curl h.test -d @/no/such/file", "/no/such/file"),
    ] {
        let message = error_of(command);
        assert!(message.contains(expected), "{command}: {message}");
        assert!(!message.contains("hunter2"), "{message}");
    }
}

#[test]
fn exports_variables_by_name() {
    let command =
        r#"curl '{{base}}/a' -X PATCH -H 'Authorization: Bearer {{token}}' -H 'Content-Type: x/y' -d "it's""#;
    let exported = export(&request(command)).unwrap();
    let expected = r"curl \
  -X PATCH \
  -H 'Authorization: Bearer {{token}}' \
  -H 'Content-Type: x/y' \
  --data-raw 'it'\''s' \
  --globoff '{{base}}/a'";
    assert_eq!(exported.value, expected);
    assert!(exported.notes.is_empty());
}

#[test]
fn exports_literal_secrets_as_variables() {
    let secret = request(
        "curl 'h.test/?a=1&api_key=hunter2&b=2' -H 'X-Auth-Token: hunter2' --form-string password=hunter2",
    );
    let exported = export(&secret).unwrap();
    assert!(!exported.value.contains("hunter2"), "{}", exported.value);
    for expected in ["a=1&api_key={{api_key}}&b=2", "X-Auth-Token: {{x_auth_token}}", "password={{password}}"]
    {
        assert!(exported.value.contains(expected), "{}", exported.value);
    }
    assert_eq!(exported.notes.len(), 3);
}

#[test]
fn an_exported_request_can_be_imported_again() {
    let header = |line: &str| Header::try_from(line.to_owned()).unwrap();
    let field = |text: &str| FormField::try_from(text.to_owned()).unwrap();
    let plain = SavedRequest {
        method: Method::Get,
        url: "https://h.test/a?b=[1]&c=ş".to_owned(),
        headers: vec![header("X-Empty:"), header("X-A: 'b' \"c\" $d")],
        ..Default::default()
    };
    let with_body = SavedRequest { body: Some("@a\n`b`".to_owned()), method: Method::Post, ..plain.clone() };
    let empty_body = SavedRequest { body: Some(String::new()), method: Method::Delete, ..plain.clone() };
    let form = vec![field("a=\\@b;type=c"), field(&format!("f=@{PICTURE};type=image/png"))];
    let with_form = SavedRequest { form, method: Method::Post, ..plain.clone() };
    let head = SavedRequest { method: Method::Head, ..plain.clone() };
    for request in [plain, with_body, empty_body, with_form, head] {
        let command = export(&request).unwrap().value;
        assert_eq!(import(&command).unwrap().value, request, "{command}");
    }
}
