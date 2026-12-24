use super::*;

fn error_of(text: &str) -> String {
    Variables::parse(text).err().unwrap().to_string()
}

#[test]
fn reads_names_and_values() {
    let variables =
        Variables::parse("# comment\n\nbase_url = http://localhost\ntoken=\"a=b \"\nempty=\n").unwrap();
    assert_eq!(variables.get("base_url"), Some("http://localhost"));
    assert_eq!(variables.get("token"), Some("a=b "));
    assert_eq!(variables.get("empty"), Some(""));
    assert_eq!(variables.get("other"), None);
}

#[test]
fn keeps_an_unpaired_quote() {
    assert_eq!(parse_value("\""), "\"");
    assert_eq!(parse_value("\"a'"), "\"a'");
}

#[test]
fn drops_a_comment_after_the_value() {
    for (text, expected) in [
        ("x # note", "x"),
        ("x\t# note # more", "x"),
        (" # note", ""),
        ("\"x # y\" # it's a \"note\"", "x # y"),
        ("'x' # note", "x"),
        ("\"\" # note", ""),
    ] {
        assert_eq!(parse_value(text), expected, "{text}");
    }
}

#[test]
fn keeps_a_hash_that_is_part_of_the_value() {
    for (text, expected) in [("#fff", "#fff"), ("a#b", "a#b"), ("\"p #1\"", "p #1"), ("'a\"b'", "a\"b")] {
        assert_eq!(parse_value(text), expected, "{text}");
    }
}

#[test]
fn accepts_export_before_a_name() {
    let variables = Variables::parse("export token=x\nexport\turl=y\nexport=z\nexported=w").unwrap();
    for (name, value) in [("token", "x"), ("url", "y"), ("export", "z"), ("exported", "w")] {
        assert_eq!(variables.get(name), Some(value));
    }
}

#[test]
fn reports_the_line_but_not_its_content() {
    assert_eq!(error_of("a=1\nhunter2"), "line 2: expected NAME=value");
    assert_eq!(error_of("hunter 2=x"), "line 1: invalid variable name");
}

#[test]
fn rejects_a_repeated_name() {
    assert_eq!(error_of("a=1\na=2"), "line 2: `a` is defined twice");
}
