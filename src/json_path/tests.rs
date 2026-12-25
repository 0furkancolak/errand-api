use serde_json::json;

use super::*;

#[test]
fn finds_values() {
    let document = json!({"orders": [{"id": 7, "a b": {"x.y": true}}], "ülke-kodu": "TR"});
    let find = |path: &str| JsonPath::parse(path).unwrap().find(&document).cloned();
    assert_eq!(find("$.orders[0].id"), Some(json!(7)));
    assert_eq!(find(r#"$.orders[0]["a b"]["x.y"]"#), Some(json!(true)));
    assert_eq!(find("$.ülke-kodu"), Some(json!("TR")));
    assert_eq!(find("$"), Some(document.clone()));
    assert_eq!(find("$.orders[1].id"), None);
    assert_eq!(find("$.orders.id"), None);
}

#[test]
fn is_written_the_way_it_is_read() {
    for path in ["$", "$.a[0].b-c", r#"$["a b"]["x\"]"][3]"#] {
        assert_eq!(JsonPath::parse(path).unwrap().to_string(), path);
    }
}

#[test]
fn rejects_what_it_does_not_understand() {
    for path in ["", "a", "$a", "$.", "$..a", "$[", "$[x]", "$[-1]", r#"$["a"#, "$.a b", "$.*"] {
        assert!(JsonPath::parse(path).is_err(), "{path:?}");
    }
}

#[test]
fn leaves_the_text_after_the_path() {
    let (path, rest) = JsonPath::parse_start(r#"$["a b"].c == 3"#).unwrap();
    assert_eq!((path.last_key(), rest), (Some("c"), "== 3"));
}
