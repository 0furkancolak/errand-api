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
fn masks_secrets_inside_urls() {
    assert_eq!(
        mask_url("https://h.test/token=x?page=1&api_key=s1&key=s2#access_token=s3"),
        "https://h.test/token=x?page=1&api_key=***&key=***#access_token=***"
    );
    assert_eq!(mask_url("https://user:p@ss@h.test/a@b"), "https://***@h.test/a@b");
    assert_eq!(mask_header("Location", "/next?token=s1"), "/next?token=***");
}
