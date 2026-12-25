use super::*;

fn jar_after(url: &str, lines: &[&str]) -> CookieJar {
    let mut jar = CookieJar::default();
    let mut headers = HeaderMap::new();
    for line in lines {
        headers.append(header::SET_COOKIE, HeaderValue::from_str(line).unwrap());
    }
    jar.store(&url.parse().unwrap(), &headers);
    jar
}

fn sent(jar: &CookieJar, url: &str) -> Option<String> {
    let value = jar.header_for(&url.parse().unwrap())?;
    assert!(value.is_sensitive());
    Some(value.to_str().unwrap().to_owned())
}

#[test]
fn a_cookie_goes_back_only_where_it_came_from() {
    let jar = jar_after("http://a.test/api/login", &["id=7; Domain=test; HttpOnly", "all=1; Path=/"]);
    assert_eq!(sent(&jar, "http://A.test/api/users").unwrap(), "id=7; all=1");
    assert_eq!(sent(&jar, "http://a.test/apis").unwrap(), "all=1");
    assert_eq!(sent(&jar, "http://b.test/api/users"), None);
    assert_eq!(sent(&jar, "http://sub.a.test/api/users"), None);
}

#[test]
fn a_secure_cookie_needs_https() {
    let jar = jar_after("https://a.test/", &["id=7; Secure"]);
    assert_eq!(sent(&jar, "http://a.test/"), None);
    assert_eq!(sent(&jar, "https://a.test/").unwrap(), "id=7");
}

#[test]
fn servers_can_replace_and_delete_cookies() {
    let url = "http://a.test/";
    assert_eq!(sent(&jar_after(url, &["id=1", "id=2"]), url).unwrap(), "id=2");
    for ending in ["Max-Age=0", "Max-Age=-1", "Expires=Thu, 01 Jan 1970 00:00:00 GMT"] {
        assert!(jar_after(url, &["id=1", &format!("id=; {ending}")]).0.is_empty(), "{ending}");
    }
    let lasting = "id=1; Max-Age=60; Expires=Thu, 01 Jan 1970 00:00:00 GMT";
    assert!(!jar_after(url, &[lasting]).0.is_empty());
}

#[test]
fn ignores_broken_and_huge_cookies() {
    let huge = format!("big={}", "x".repeat(MAX_COOKIE_BYTES));
    assert!(jar_after("http://a.test/", &["novalue", "=x", &huge]).0.is_empty());
    let many: Vec<_> = (0..MAX_COOKIES + 5).map(|index| format!("c{index}=1")).collect();
    let many: Vec<_> = many.iter().map(String::as_str).collect();
    assert_eq!(jar_after("http://a.test/", &many).0.len(), MAX_COOKIES);
}
