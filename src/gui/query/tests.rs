use super::*;

fn row(name: &str, value: &str) -> Row {
    Row { name: name.to_owned(), value: value.to_owned() }
}

#[test]
fn reads_the_parameters_as_written() {
    assert_eq!(
        parameters("{{base}}/a?page=1&q=a%20b&token={{t}}&flag&&x=1=2#top"),
        [row("page", "1"), row("q", "a%20b"), row("token", "{{t}}"), row("flag", ""), row("x", "1=2")]
    );
    assert_eq!(parameters("http://a/b#c?d=e"), []);
    assert_eq!(parameters(""), []);
}

#[test]
fn writes_the_parameters_back() {
    let url = "{{base}}/a?page=1&q=a%20b&token={{t}}#top";
    assert_eq!(with_parameters(url, &parameters(url)), url);
    assert_eq!(with_parameters("http://a/?old=1", &[row("", "")]), "http://a/");
    assert_eq!(with_parameters("http://a/", &[row("new", "2"), row("", "")]), "http://a/?new=2");
}

#[test]
fn encodes_what_would_end_a_parameter() {
    let rows = [row("a=b", "c&d #e=f"), row("v", "{{x}} {{open")];
    assert_eq!(with_parameters("http://a/", &rows[..1]), "http://a/?a%3Db=c%26d%20%23e=f");
    assert_eq!(with_parameters("http://a/", &rows[1..]), "http://a/?v={{x}}%20{{open");
}
