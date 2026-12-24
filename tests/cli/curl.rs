use std::io::Write;
use std::process::Stdio;

use crate::mock_server::MockServer;
use crate::workspace::{Outcome, Workspace};

#[test]
fn an_imported_command_can_be_sent() {
    let server = MockServer::respond("200 OK", "");
    let workspace = Workspace::new();
    let command = format!("curl -X PUT {}/a -H 'X-A: 1' --json '{{\"b\":2}}'", server.url);
    workspace.succeed(&["import", "a", &command]);
    workspace.succeed(&["send", "a"]);
    let received = server.received();
    assert!(received.head.starts_with("put /a http/1.1") && received.head.contains("x-a: 1\r\n"));
    assert!(received.head.contains("content-type: application/json\r\n"));
    assert_eq!(received.body, r#"{"b":2}"#);
}

#[test]
fn reads_the_command_from_standard_input() {
    let workspace = Workspace::new();
    let mut command = workspace.command(&["import", "a"]);
    let mut child =
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"curl h.test \\\n  -H 'Cookie: a=hunter2'\n").unwrap();
    let outcome = Outcome::from(child.wait_with_output().unwrap());
    assert!(outcome.success && outcome.stderr.contains("Cookie") && !outcome.stderr.contains("hunter2"));
    assert!(workspace.fail(&["import", "a", "curl h.test"]).contains("already exists"));
}

#[test]
fn exports_without_printing_secrets() {
    let workspace = Workspace::new();
    let headers = ["-H", "Authorization: hunter2", "-H", "X-Id: {{id}}"];
    workspace.succeed(&[&["save", "a", "{{base_url}}/a"][..], &headers].concat());
    let exported = workspace.succeed(&["export", "a"]);
    let expected = "curl \\\n  -H 'Authorization: {{authorization}}' \\\n  -H 'X-Id: {{id}}' \\\n  \
                    --globoff '{{base_url}}/a'\n";
    assert_eq!(exported.stdout, expected);
    assert!(exported.stderr.contains("note: ") && !exported.stderr.contains("hunter2"));
}

#[cfg(not(feature = "gui"))]
#[test]
fn says_how_to_get_the_window() {
    assert!(Workspace::new().fail(&["gui"]).contains("--features gui"));
}
