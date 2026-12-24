use super::*;

fn entry(name: &str, method: Method, url: &str) -> Entry {
    let request = SavedRequest { method, url: url.to_owned(), headers: vec![], body: None, form: vec![] };
    Entry::new(RequestName::parse(name).unwrap(), &request)
}

#[test]
fn finds_entries_by_every_visible_part() {
    let entries = [
        entry("list-orders", Method::Get, "{{base_url}}/orders"),
        entry("create-order", Method::Post, "{{base_url}}/orders?token=hunter2"),
    ];
    assert_eq!(matching(&entries, " "), [0, 1]);
    assert_eq!(matching(&entries, "LIST"), [0]);
    assert_eq!(matching(&entries, "post /orders"), [1]);
    assert_eq!(matching(&entries, "nothing"), [0; 0]);
    assert_eq!(matching(&entries, "hunter2"), [0; 0]);
}
