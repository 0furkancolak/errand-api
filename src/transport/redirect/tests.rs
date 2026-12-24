use ureq::http::HeaderValue;

use super::*;
use crate::address::parse_url;

fn request(method: Method) -> ResolvedRequest {
    let mut request = ResolvedRequest::new(Some(b"body".to_vec()));
    *request.method_mut() = method;
    *request.uri_mut() = parse_url("http://h.test/a").unwrap();
    let mut token = HeaderValue::from_static("hunter2");
    token.set_sensitive(true);
    request.headers_mut().insert("x-custom", token);
    request.headers_mut().insert(header::HOST, HeaderValue::from_static("virtual.test"));
    request.headers_mut().insert(header::ACCEPT, HeaderValue::from_static("text/plain"));
    request.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain"));
    request
}

fn next(request: &ResolvedRequest, status: u16, location: &'static str) -> Option<ResolvedRequest> {
    let mut headers = HeaderMap::new();
    headers.insert(header::LOCATION, HeaderValue::from_static(location));
    next_request(request, StatusCode::from_u16(status).unwrap(), &headers).unwrap()
}

#[test]
fn keeps_everything_on_the_same_server() {
    let next = next(&request(Method::POST), 307, "/b").unwrap();
    assert_eq!((next.method(), next.uri().path()), (&Method::POST, "/b"));
    assert_eq!(next.body().as_deref(), Some(&b"body"[..]));
    assert!(next.headers().contains_key("x-custom") && next.headers().contains_key(header::HOST));
}

#[test]
fn drops_private_headers_for_another_server() {
    for location in ["http://other.test/", "https://h.test/", "http://h.test:81/", "//other.test"] {
        let next = next(&request(Method::POST), 303, location).unwrap();
        assert!(!next.headers().contains_key("x-custom"), "{location}");
        assert!(!next.headers().contains_key(header::HOST), "{location}");
        assert!(next.headers().contains_key(header::ACCEPT));
    }
}

#[test]
fn never_carries_a_body_to_another_server() {
    assert!(next(&request(Method::POST), 307, "http://other.test/").is_none());
    assert!(next(&request(Method::PUT), 302, "http://other.test/").is_none());
}

#[test]
fn turns_a_post_into_a_get_where_browsers_do() {
    for (method, status, expected) in [
        (Method::POST, 301, Method::GET),
        (Method::POST, 302, Method::GET),
        (Method::PUT, 303, Method::GET),
        (Method::HEAD, 303, Method::HEAD),
        (Method::PUT, 301, Method::PUT),
        (Method::DELETE, 308, Method::DELETE),
    ] {
        let next = next(&request(method), status, "/b").unwrap();
        assert_eq!(next.method(), expected);
        let is_get = expected == Method::GET;
        assert_eq!(next.body().is_none(), is_get);
        assert_eq!(!next.headers().contains_key(header::CONTENT_TYPE), is_get);
    }
}

#[test]
fn other_responses_are_final() {
    assert!(next(&request(Method::GET), 200, "/b").is_none());
    assert!(next(&request(Method::GET), 304, "/b").is_none());
    let no_location = next_request(&request(Method::GET), StatusCode::FOUND, &HeaderMap::new());
    assert!(no_location.unwrap().is_none());
}
