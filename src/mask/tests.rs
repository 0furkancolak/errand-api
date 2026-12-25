use super::*;

#[test]
fn masks_sensitive_headers_in_any_case() {
    for name in ["Authorization", "COOKIE", "set-cookie", "Proxy-Authorization", "X-Api-Key", "x_auth_token"]
    {
        assert_eq!(mask_header(name, "hunter2"), MASK, "{name}");
    }
}

#[test]
fn keeps_ordinary_headers() {
    for (name, value) in [
        ("Content-Type", "text/html; charset=utf-8"),
        ("WWW-Authenticate", "Bearer realm=\"api\""),
        ("Location", "https://example.test/a?page=2"),
    ] {
        assert_eq!(mask_header(name, value), value);
    }
}

#[test]
fn hides_everything_after_a_sensitive_parameter() {
    for (url, expected) in [
        ("https://h.test/?page=1&api_key=s1&page=2", "https://h.test/?page=1&api_key=***"),
        ("/?password=ab;TAIL&token=ab?TAIL", "/?password=***"),
        ("/cb?token=AAA;TAIL", "/cb?token=***"),
        ("/#access_token=AAA#TAIL", "/#access_token=***"),
        ("/?api%5Fkey=TAIL", "/?api%5Fkey=***"),
        ("/?user[password]=TAIL", "/?user[password]=***"),
        ("/?key%5B%5D=TAIL", "/?key%5B%5D=***"),
        ("/?next=https%3A%2F%2Fh.test%2F%3Ftoken%3dTAIL", "/?next=https%3A%2F%2Fh.test%2F%3Ftoken%3d***"),
    ] {
        assert_eq!(mask_url(url), expected);
        assert_eq!(mask_header("Location", url), expected);
    }
}

#[test]
fn masks_the_password_of_every_address() {
    for (text, expected) in [
        ("https://user:p@ss@h.test/a@b", "https://***@h.test/a@b"),
        ("<http://a:s1@h.test/>, <http://b:s2@h.test/>", "<http://***@h.test/>, <http://***@h.test/>"),
        ("http://h.test,http://b:s,2@h.test", "http://h.test,http://***@h.test"),
        ("//user:s1@h.test/", "//***@h.test/"),
        ("http://user:s/1@h.test/", "http://***@h.test/"),
        ("http://h.test:80/@scope/pkg", "http://h.test:80/@scope/pkg"),
    ] {
        assert_eq!(mask_url(text), expected);
    }
}

#[test]
fn copes_with_broken_percent_signs() {
    for text in ["/?a=%", "/?%zz=1", "/?ğ%=ş", "%3", "%ğ"] {
        assert_eq!(mask_url(text), text);
    }
}
