use super::*;

fn entry(status: &str, headers: &[&str], body: &str) -> Entry {
    Entry {
        at: 0,
        status: status.to_owned(),
        milliseconds: 1,
        size: body.len(),
        headers: headers.iter().map(|line| (*line).to_owned()).collect(),
        body: Some(body.to_owned()),
        is_cut: false,
    }
}

fn describe(differences: Vec<Difference>) -> Vec<String> {
    let text = |value: Option<String>| value.unwrap_or("-".to_owned());
    differences.into_iter().map(|d| format!("{}|{}|{}", d.place, text(d.before), text(d.after))).collect()
}

#[test]
fn compares_json_by_path() {
    let before = entry("200 OK", &["date: 1", "x-a: 1", "x-a: 2"], r#"{"a": 1, "b": [1, 2], "c": {}}"#);
    let after =
        entry("201 Created", &["date: 2", "x-a: 1", "x-b: 3"], r#"{"c": {}, "b": [1, 3, 4], "d": null}"#);
    let expected = [
        "status|200 OK|201 Created",
        "header x-a|1, 2|1",
        "header x-b|-|3",
        "$.a|1|-",
        "$.b[1]|2|3",
        "$.b[2]|-|4",
        "$.d|-|null",
    ];
    assert_eq!(describe(compare(&before, &after)), expected);
    assert_eq!(compare(&before, &before), []);
}

#[test]
fn compares_text_by_line() {
    let before = entry("200 OK", &[], "a\nb\nc\nd\n");
    let after = entry("200 OK", &[], "a\nc\nx\nd\n");
    assert_eq!(describe(compare(&before, &after)), ["line 2|b|-", "line 3|-|x"]);
}

#[test]
fn does_not_spend_long_on_huge_texts() {
    let many = |prefix: &str| (0..5000).map(|index| format!("{prefix}{index}\n")).collect::<String>();
    let differences = compare(&entry("200 OK", &[], &many("a")), &entry("200 OK", &[], &many("b")));
    assert_eq!(describe(differences), ["text from line 1|5000 lines|5000 lines"]);
}
