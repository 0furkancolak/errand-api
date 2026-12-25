use crate::workspace::Workspace;

const FILE: &str = "requests/users.toml";

fn saved(workspace: &Workspace) -> String {
    std::fs::read_to_string(workspace.dir.join(FILE)).unwrap()
}

#[test]
fn changes_only_what_is_named() {
    let workspace = Workspace::new();
    let headers = ["-H", "Accept: a/b", "-H", "X-A: 1", "-H", "x-a: 2"];
    workspace.succeed(&[&["save", "users", "http://h.test/", "-d", "old"][..], &headers].concat());

    workspace.succeed(&["edit", "users", "--url", "http://new.test/", "-X", "PUT", "-H", "X-A: 3"]);
    let text = saved(&workspace);
    for expected in ["\"PUT\"", "http://new.test/", "Accept: a/b", "X-A: 3", "body = \"old\""] {
        assert!(text.contains(expected), "{expected} is missing in {text}");
    }
    assert!(!text.contains("X-A: 1") && !text.contains("x-a: 2"), "{text}");

    workspace.succeed(&["edit", "users", "--remove-header", "x-a", "--no-body"]);
    let text = saved(&workspace);
    assert!(!text.contains("X-A") && !text.contains("body"), "{text}");
}

#[test]
fn a_form_and_a_body_replace_each_other() {
    let workspace = Workspace::new();
    workspace.succeed(&["save", "users", "http://h.test/", "-d", "old"]);
    workspace.succeed(&["edit", "users", "-F", "a=b"]);
    assert!(saved(&workspace).contains("\"a=b\"") && !saved(&workspace).contains("body"));
    workspace.succeed(&["edit", "users", "-d", "new"]);
    assert!(saved(&workspace).contains("body = \"new\"") && !saved(&workspace).contains("form"));
}

#[test]
fn renames_without_replacing_another_request() {
    let workspace = Workspace::new();
    workspace.succeed(&["save", "users", "http://h.test/"]);
    workspace.succeed(&["save", "taken", "http://other.test/"]);
    assert!(workspace.fail(&["edit", "users", "--rename", "taken"]).contains("already exists"));

    workspace.succeed(&["edit", "users", "--rename", "people"]);
    let listed = workspace.succeed(&["list"]).stdout;
    assert_eq!(listed, "people  GET      http://h.test/\ntaken   GET      http://other.test/\n");
}

#[test]
fn a_refused_edit_leaves_the_file_alone() {
    let workspace = Workspace::new();
    workspace.succeed(&["save", "users", "http://h.test/"]);
    let before = saved(&workspace);
    for (args, expected) in [
        (&["edit", "users"][..], "nothing to change"),
        (&["edit", "users", "--url", "http://h.test/"], "nothing to change"),
        (&["edit", "users", "--url", "h.test"], "http:// or https://"),
        (&["edit", "users", "--remove-header", "X-None"], "no header X-None"),
        (&["edit", "nobody", "-X", "PUT"], "no saved request named `nobody`"),
    ] {
        let message = workspace.fail(args);
        assert!(message.contains(expected), "{message}");
    }
    assert_eq!(saved(&workspace), before);
}
