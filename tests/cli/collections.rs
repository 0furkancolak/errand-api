//! Folders, imported collections and generated code.

use crate::mock_server::MockServer;
use crate::workspace::Workspace;

const POSTMAN: &str = r#"{"info": {"name": "Shop"}, "variable": [{"key": "base_url", "value": "BASE"}],
  "auth": {"type": "bearer", "bearer": [{"key": "token", "value": "hunter2"}]},
  "item": [{"name": "Users", "item": [{"name": "Create", "request": {"method": "POST",
    "url": {"raw": "{{base_url}}/users"}, "body": {"mode": "raw", "raw": "{}"}}}]}]}"#;

#[test]
fn folders_come_and_go_with_their_requests() {
    let workspace = Workspace::new();
    workspace.succeed(&["save", "users/admin/create", "http://h.test/"]);
    workspace.succeed(&["save", "top", "http://h.test/"]);
    workspace.succeed(&["copy", "users/admin/create", "users/list"]);
    assert_eq!(workspace.succeed(&["list", "users"]).stdout.lines().count(), 2);
    assert_eq!(workspace.succeed(&["list"]).stdout.lines().count(), 3);
    for command in ["copy", "rename"] {
        let reason = workspace.fail(&[command, "top", "users/list"]);
        // These commands have no --force to suggest.
        assert!(reason.contains("already exists") && !reason.contains("--force"), "{reason}");
    }
    assert!(workspace.fail(&["save", "top", "http://h.test/"]).contains("--force"));

    workspace.succeed(&["rename", "users/admin/create", "create"]);
    assert!(!workspace.dir.join("requests/users/admin").exists());
    assert!(workspace.dir.join("requests/users/list.toml").exists());
}

#[test]
fn an_imported_collection_can_be_sent() {
    let server = MockServer::respond("200 OK", "done");
    let workspace = Workspace::new();
    let file = workspace.write("shop.json", &POSTMAN.replace("BASE", &server.url));
    let outcome = workspace.succeed(&["import-file", &file]);
    assert!(outcome.stdout.contains("Saved 1 request(s) in shop/"), "{}", outcome.stdout);
    assert!(!outcome.stderr.contains("hunter2"));
    let saved = std::fs::read_to_string(workspace.dir.join("requests/shop/users/create.toml")).unwrap();
    assert!(saved.contains("bearer {{token}}") && !saved.contains("hunter2"), "{saved}");

    assert_eq!(workspace.succeed(&["send", "shop/users/create", "--env", "shop"]).stdout, "done");
    let received = server.received();
    assert!(received.head.contains("authorization: bearer hunter2\r\n") && received.body == "{}");
    assert!(workspace.fail(&["import-file", &file]).contains("already exists"));
    workspace.succeed(&["import-file", &file, "--into", "other/place"]);
    workspace.succeed(&["import-file", &file, "--force"]);
}

#[test]
fn sends_graphql_queries() {
    let server = MockServer::respond("200 OK", "{}");
    let workspace = Workspace::new();
    let env = workspace.write("test.env", "id=a\"b");
    let variables = ["--graphql-variables", r#"{"id": "{{id|json}}"}"#];
    let query = ["save", "q", &server.url, "--graphql", "{ user }"];
    workspace.succeed(&[&query[..], &variables].concat());
    workspace.succeed(&["send", "q", "--env", &env]);
    let received = server.received();
    assert!(
        received.head.starts_with("post / ") && received.head.contains("content-type: application/json\r\n")
    );
    assert_eq!(received.body, r#"{"query": "{ user }", "variables": {"id": "a\"b"}}"#);
}

#[test]
fn exports_code_with_variable_names() {
    let workspace = Workspace::new();
    workspace.succeed(&["save", "a", "{{base_url}}/", "--auth", "basic ada:{{password}}"]);
    for (language, expected) in [
        ("curl", "-u 'ada:{{password}}'"),
        ("fetch", "variable(\"password\")"),
        ("python", "os.environ[\"password\"]"),
        ("rust", ".basic_auth(\"ada\", Some(variable(\"password\")))"),
    ] {
        let code = workspace.succeed(&["export", "a", "--as", language]).stdout;
        assert!(code.contains(expected), "{code}");
    }
    let curl = workspace.succeed(&["export", "a"]).stdout;
    workspace.succeed(&["import", "b", &curl]);
    assert_eq!(workspace.succeed(&["export", "b"]).stdout, curl);
}

#[test]
fn edit_replaces_and_removes_rules() {
    let workspace = Workspace::new();
    let rules = ["--auth", "bearer {{t}}", "--expect", "status 200", "--capture", "a = status"];
    workspace.succeed(&[&["save", "a", "http://h.test/"][..], &rules].concat());
    let read = || std::fs::read_to_string(workspace.dir.join("requests/a.toml")).unwrap();
    workspace.succeed(&["edit", "a", "--expect", "status 201", "--order", "3"]);
    assert!(read().contains("status 201") && !read().contains("status 200") && read().contains("order = 3"));
    workspace.succeed(&["edit", "a", "--no-auth", "--no-expect", "--no-capture"]);
    assert!(!read().contains("auth") && !read().contains("status"), "{}", read());
    let refused = workspace.fail(&["edit", "a", "--auth", "bearer hunter2"]);
    assert!(refused.contains("must come from a variable") && !refused.contains("hunter2"));
}
