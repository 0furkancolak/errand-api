use super::*;

fn joined(location: &str) -> String {
    join(&parse_url("http://h.test:81/a/b?x=1").unwrap(), location).unwrap().to_string()
}

#[test]
fn joins_every_form_of_location() {
    for (location, expected) in [
        ("https://other.test/c", "https://other.test/c"),
        ("//other.test/c", "http://other.test/c"),
        ("/c?y=2#part", "http://h.test:81/c?y=2"),
        ("c", "http://h.test:81/a/c"),
        ("../c/./d/..", "http://h.test:81/c/"),
        ("../../../c", "http://h.test:81/c"),
        ("?y=2", "http://h.test:81/a/b?y=2"),
        ("", "http://h.test:81/a/b?x=1"),
        ("/c?next=http://z.test/", "http://h.test:81/c?next=http://z.test/"),
        ("/ş", "http://h.test:81/%C5%9F"),
    ] {
        assert_eq!(joined(location), expected, "{location:?}");
    }
}

#[test]
fn refuses_a_location_that_is_not_http() {
    let base = parse_url("http://h.test/").unwrap();
    for location in ["ftp://h.test/", "file:///etc/passwd", "javascript:1", "http://me:pw@h.test/"] {
        assert!(join(&base, location).is_err(), "{location}");
    }
}

#[test]
fn compares_scheme_host_and_port() {
    let same = |left: &str, right: &str| same_origin(&parse_url(left).unwrap(), &parse_url(right).unwrap());
    assert!(same("http://h.test/a", "http://H.test:80/b"));
    assert!(same("https://h.test/", "https://h.test:443/"));
    assert!(!same("https://h.test/", "http://h.test/"));
    assert!(!same("http://h.test/", "http://h.test:81/"));
    assert!(!same("http://h.test/", "http://www.h.test/"));
}
