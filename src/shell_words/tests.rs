use super::*;

#[test]
fn splits_like_a_shell() {
    for (command, expected) in [
        ("curl  a\tb", vec!["curl", "a", "b"]),
        ("a 'b \"c' \"d 'e\" f\\ g", vec!["a", "b \"c", "d 'e", "f g"]),
        ("a \\\n  b \\\r\n c", vec!["a", "b", "c"]),
        ("a'b'\"c\" ''", vec!["abc", ""]),
        (r#""a\"b\\c\nd""#, vec![r#"a"b\c\nd"#]),
        (r"$'a\n\'\u0131\xc5\x9f\101'", vec!["a\n'ışA"]),
    ] {
        assert_eq!(split(command).unwrap(), expected, "{command}");
    }
}

#[test]
fn turns_shell_variables_into_template_variables() {
    let words = split(r#"$A "x ${B_1}y" '$C' \$D 5$"#).unwrap();
    assert_eq!(words, ["{{A}}", "x {{B_1}}y", "$C", "$D", "5$"]);
}

#[test]
fn refuses_what_it_cannot_do() {
    for command in ["'a", "\"a", "$'a", "a\\", "a | b", "a; b", "a > b", "$(b)", "\"`b`\"", "${A:-b}", "$1"] {
        assert!(split(command).is_err(), "{command}");
    }
}

#[test]
fn quoted_words_come_back_unchanged() {
    for word in ["plain-1/x", "", "a b", "it's", "{{x}}", "$x\n\\", "ş"] {
        assert_eq!(split(&quote(word)).unwrap(), [word]);
    }
}
