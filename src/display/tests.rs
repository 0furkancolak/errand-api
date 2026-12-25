use super::*;

fn shown(body: &[u8], target: BodyTarget) -> Vec<u8> {
    let mut out = Vec::new();
    write_body(&mut out, body, target).unwrap();
    out
}

#[test]
fn indents_json_and_keeps_order_and_numbers() {
    let body = br#"{"b":12345678901234567890123,"a":[1.10]}"#;
    let expected = "{\n  \"b\": 12345678901234567890123,\n  \"a\": [\n    1.10\n  ]\n}\n";
    assert_eq!(shown(body, BodyTarget::Pipe), expected.as_bytes());
}

#[test]
fn passes_other_bodies_to_a_pipe_untouched() {
    for body in [&b"{\"broken\": "[..], b"\xff\x00\x1b", b"line\r\n"] {
        assert_eq!(shown(body, BodyTarget::Pipe), body);
    }
}

#[test]
fn protects_the_terminal() {
    assert_eq!(shown(b"a\x1b[2Jb\r\nc", BodyTarget::Terminal), b"a\\u{1b}[2Jb\nc\n");
    assert!(shown(b"\xff\x00", BodyTarget::Terminal).starts_with(b"[binary body"));
}

#[test]
fn prints_nothing_for_an_empty_body() {
    assert_eq!(shown(b"", BodyTarget::Terminal), b"");
}
