use serde_json::json;

use super::*;

fn document() -> Value {
    json!({"page": 1, "orders": [{"id": 7, "customer": "Ada"}, {"id": 8, "customer": "B\nob"}], "next": null})
}

fn labels(tree: &JsonTree, search: &str) -> Vec<String> {
    let name = |index: usize| tree.line(index).unwrap().label.clone().unwrap_or("$".to_owned());
    tree.visible(search).into_iter().map(name).collect()
}

#[test]
fn shows_every_value_on_its_own_line() {
    let tree = JsonTree::new(&document());
    assert_eq!(
        labels(&tree, ""),
        ["$", "page", "orders", "0", "id", "customer", "1", "id", "customer", "next"]
    );
    let last_customer = tree.line(8).unwrap();
    assert_eq!((last_customer.depth, last_customer.preview.as_str()), (3, r#""B\nob""#));
    assert_eq!(last_customer.path.to_string(), "$.orders[1].customer");
    assert_eq!(tree.line(2).unwrap().preview, "2 items");
}

#[test]
fn folding_hides_what_is_inside() {
    let mut tree = JsonTree::new(&document());
    tree.toggle(3);
    assert_eq!(labels(&tree, ""), ["$", "page", "orders", "0", "1", "id", "customer", "next"]);
    tree.fold_all();
    assert_eq!(labels(&tree, ""), ["$", "page", "orders", "next"]);
    tree.unfold_all();
    assert_eq!(labels(&tree, "").len(), 10);
}

#[test]
fn a_search_finds_words_and_paths_in_folded_lines_too() {
    let mut tree = JsonTree::new(&document());
    tree.fold_all();
    assert_eq!(labels(&tree, "customer ADA"), ["$", "orders", "0", "customer"]);
    assert_eq!(labels(&tree, "customer"), ["$", "orders", "0", "customer", "1", "customer"]);
    assert_eq!(labels(&tree, "$.orders[1]"), ["1", "id", "customer"]);
    assert_eq!(labels(&tree, "$.orders["), [""; 0]);
    assert_eq!(labels(&tree, "nothing"), [""; 0]);
}

#[test]
fn a_huge_document_is_cut_and_starts_folded() {
    let row = json!({"a": {"b": 1}});
    let tree = JsonTree::new(&Value::Array(vec![row; MAX_LINES]));
    assert!(tree.is_cut() && tree.lines.len() == MAX_LINES);
    assert!(tree.is_folded(2) && !tree.is_folded(1));
    assert_eq!(tree.lines[0].end, MAX_LINES);
}

#[test]
fn suggests_names_that_a_variable_can_have() {
    let name = |path: &str| variable_name(&JsonPath::parse(path).unwrap());
    assert_eq!([name("$.a.id"), name("$.items[3]"), name("$")], ["id", "items", "value"]);
    assert_eq!(name(r#"$["first name"]"#), "first_name");
}

#[test]
fn writes_expectations_that_can_be_read_back() {
    let path = JsonPath::parse("$.a").unwrap();
    for (value, expected) in [
        (json!(7), "json $.a == 7"),
        (json!("a \"b\"\n"), r#"json $.a == "a \"b\"\n""#),
        (json!(""), r#"json $.a == """#),
        (json!("{{x}}"), "json $.a exists"),
        (json!([1]), "json $.a exists"),
    ] {
        let rule = expectation_for(&path, &value);
        assert_eq!(rule, expected);
        assert!(crate::rule::Expectation::try_from(rule).is_ok());
    }
}
