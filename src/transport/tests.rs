use super::*;

#[test]
fn a_refused_certificate_is_explained_without_debug_output() {
    let on_macos =
        "io: invalid peer certificate: Other(OtherError(\"“h.test” certificate is not trusted: -67843\"))";
    assert_eq!(
        readable(on_macos),
        "the certificate of the server was not accepted: “h.test” certificate is not trusted: -67843"
    );
    assert_eq!(
        readable("io: invalid peer certificate: UnknownIssuer"),
        "the certificate of the server was not accepted: UnknownIssuer"
    );
    assert_eq!(readable("io: Connection refused"), "io: Connection refused");
}
