use super::*;

fn request(url: &str) -> SavedRequest {
    SavedRequest {
        method: Method::Get,
        url: url.to_owned(),
        headers: Vec::new(),
        body: None,
        form: Vec::new(),
    }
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
fn rejects_a_port_that_does_not_exist() {
    for url in ["http://h:99999/x", "http://h:80800", "http://h:0/", "http://h:/", "http://[::1]:70000/"] {
        assert!(request(url).validate().unwrap_err().to_string().contains("invalid port"), "{url}");
    }
    for url in ["http://h:65535/x", "http://h", "http://[::1]:8080/", "http://[::1]/"] {
        request(url).validate().unwrap();
    }
}

#[test]
fn says_when_the_scheme_is_missing() {
    for url in ["localhost:8000/x", "example.com/x", "127.0.0.1:8000", "/x", "", "localhost:8000/{{id}}"] {
        let message = request(url).validate().unwrap_err().to_string();
        assert_eq!(message, "url must start with http:// or https://", "{url}");
    }
    assert!(request("http://h/a b").validate().unwrap_err().to_string().contains("%20"));
    request("HTTP://h/").validate().unwrap();
}

#[test]
fn rejects_a_host_that_is_not_ascii() {
    for url in ["http://şehir.test/", "http://h.test:８０/", "http://ş"] {
        let message = request(url).validate().unwrap_err().to_string();
        assert!(message.contains("url host must be ASCII"), "{message}");
    }
    request("http://h.test?q=ş").validate().unwrap();
}

#[test]
fn checks_the_host_part_before_a_later_variable() {
    assert!(request("http://h:99999/{{id}}").validate().is_err());
    for url in ["http://h:80/{{id}}", "http://h:{{port}}/", "http://{{host}}/a", "{{scheme}}://h/"] {
        request(url).validate().unwrap();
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
    assert_eq!(body_of(Method::Post), Some(Vec::new()));
    assert_eq!(body_of(Method::Delete), None);
}

#[test]
fn a_form_excludes_what_it_replaces() {
    let form = vec![FormField::try_from("a=b".to_owned()).unwrap()];
    let with_form = SavedRequest { method: Method::Post, form, ..request("http://h/") };
    with_form.validate().unwrap();

    let typed = SavedRequest { headers: vec![header("content-type: x/y").unwrap()], ..with_form.clone() };
    let with_body = SavedRequest { body: Some(String::new()), ..with_form.clone() };
    let head = SavedRequest { method: Method::Head, ..with_form };
    for wrong in [typed, with_body, head] {
        assert!(wrong.validate().is_err());
    }
}

#[test]
fn marks_headers_that_may_be_secret() {
    let headers = ["X-Api-Key: 1", "X-A: {{id}}", "X-B: 1"].map(|line| header(line).unwrap()).to_vec();
    let saved = SavedRequest { headers, ..request("http://h/") };
    let resolved = saved.resolve(&Variables::parse("id=1").unwrap()).unwrap();
    let marked = ["x-api-key", "x-a", "x-b"].map(|name| resolved.headers()[name].is_sensitive());
    assert_eq!(marked, [true, true, false]);
}
