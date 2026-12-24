use super::*;

fn request(url: &str) -> SavedRequest {
    SavedRequest { method: Method::Get, url: url.to_owned(), headers: Vec::new(), body: None }
}

fn header(line: &str) -> Result<Header> {
    Header::try_from(line.to_owned())
}

#[test]
fn splits_a_header_at_the_first_colon() {
    let parsed = header("X-Link:  http://a.test ").unwrap();
    assert_eq!((parsed.name.as_str(), parsed.value.as_str()), ("X-Link", "http://a.test"));
}

#[test]
fn rejects_bad_headers_without_echoing_them() {
    for line in ["hunter2", ": hunter2", "a b: hunter2", "X-A: hunter2\nX-B: 1", "Content-Length: 5"] {
        let message = format!("{:#}", header(line).unwrap_err());
        assert!(!message.contains("hunter2"), "{message}");
    }
}

#[test]
fn rejects_bad_urls_without_echoing_them() {
    for url in
        ["", "localhost/hunter2", "ftp://h/hunter2", "http://", "http://h/hunter 2", "http://me:hunter2@h/"]
    {
        let message = format!("{:#}", request(url).validate().unwrap_err());
        assert!(!message.contains("hunter"), "{message}");
    }
}

#[test]
fn accepts_an_unfinished_url_with_variables() {
    request("{{base_url}}/users").validate().unwrap();
}

#[test]
fn rejects_a_head_request_with_a_body() {
    let head = SavedRequest { method: Method::Head, body: Some(String::new()), ..request("http://h/") };
    assert!(head.validate().is_err());
}

#[test]
fn announces_an_empty_body_only_where_one_is_expected() {
    let body_of = |method| {
        let saved = SavedRequest { method, ..request("http://h/") };
        saved.resolve(&Variables::default()).unwrap().into_body()
    };
    assert_eq!(body_of(Method::Post), Some(String::new()));
    assert_eq!(body_of(Method::Delete), None);
}
