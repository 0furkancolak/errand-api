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
    assert_eq!(unquote("\""), "\"");
    assert_eq!(unquote("\"a'"), "\"a'");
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
