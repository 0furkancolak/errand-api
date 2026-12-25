//! Kept responses and their comparison.

use crate::mock_server::{MockServer, Reply};
use crate::workspace::Workspace;

fn json(body: &str) -> Reply {
    let head = "HTTP/1.1 200 OK\r\nSet-Cookie: sid=hunter2";
    Reply::Bytes(format!("{head}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).into_bytes())
}

#[test]
fn keeps_responses_without_their_secrets_and_compares_them() {
    let server = MockServer::start_series(vec![
        json(r#"{"token": "hunter2", "name": "Ada"}"#),
        json(r#"{"token": "hunter3", "name": "Bob"}"#),
        json("{}"),
    ]);
    let workspace = Workspace::new();
    workspace.succeed(&["save", "u/a", &server.url]);
    assert!(workspace.fail(&["diff", "u/a"]).contains("no history yet"));
    workspace.succeed(&["send", "u/a"]);
    workspace.succeed(&["send", "u/a"]);

    let file = std::fs::read_to_string(workspace.dir.join("history/u/a.json")).unwrap();
    assert!(file.contains("Ada") && !file.contains("hunter"), "{file}");
    assert_eq!(workspace.succeed(&["history", "u/a"]).stdout.lines().count(), 2);
    assert!(workspace.succeed(&["history", "u/a", "--show", "2"]).stdout.contains("Ada"));
    assert!(workspace.fail(&["history", "u/a", "--show", "3"]).contains("has 2 kept"));
    let expected = "$.name\n  - \"Ada\"\n  + \"Bob\"\n";
    assert_eq!(workspace.succeed(&["diff", "u/a"]).stdout, expected);
    assert_eq!(workspace.succeed(&["diff", "u/a@2", "u/a@1"]).stdout, expected);

    workspace.succeed(&["rename", "u/a", "b"]);
    assert_eq!(workspace.succeed(&["history", "b"]).stdout.lines().count(), 2);
    workspace.succeed(&["send", "b", "--no-history"]);
    assert_eq!(workspace.succeed(&["history", "b"]).stdout.lines().count(), 2);
    workspace.succeed(&["delete", "b"]);
    assert_eq!(workspace.succeed(&["history", "b"]).stdout, "");
}

#[test]
fn keeps_only_the_last_responses() {
    let server = MockServer::start_series((0..22).map(|index| json(&index.to_string())).collect());
    let workspace = Workspace::new();
    workspace.succeed(&["save", "a", &server.url]);
    (0..22).for_each(|_| drop(workspace.succeed(&["send", "a"])));
    assert_eq!(workspace.succeed(&["history", "a"]).stdout.lines().count(), 20);
    assert_eq!(workspace.succeed(&["history", "a", "--show", "20"]).stdout, "2\n");
    workspace.succeed(&["history", "--clear"]);
    assert_eq!(workspace.succeed(&["history", "a"]).stdout, "");
}

#[test]
fn history_can_be_switched_off_for_good() {
    let server = MockServer::respond("200 OK", "x");
    let workspace = Workspace::new();
    workspace.succeed(&["save", "a", &server.url]);
    let sent = workspace.command(&["send", "a"]).env("ERRAND_API_NO_HISTORY", "1").output().unwrap();
    assert!(sent.status.success() && !workspace.dir.join("history").exists());
}

#[test]
fn hides_known_secrets_that_the_server_sends_back() {
    let echo = |body: &str| {
        let head = "HTTP/1.1 200 OK\r\nX-Echo: got pa%22ss/w%26rd";
        Reply::Bytes(format!("{head}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).into_bytes())
    };
    let server = MockServer::start_series(vec![
        echo(r#"{"id": "fresh-value", "data": {"variables": {"i": "pa\"ss/w&rd"}}}"#),
        // The Base64 text is `ada:pa"ss/w&rd`.
        echo("plain pa\"ss/w&rd, pa%22ss%2Fw%26rd, YWRhOnBhInNzL3cmcmQ=, fresh-value, other-login, Ada"),
    ]);
    let workspace = Workspace::new();
    let variables = format!("url={}\npassword=pa\"ss/w&rd\nwho=other-login\n", server.url);
    std::fs::write(workspace.dir.join("default.env"), variables).unwrap();
    let body = r#"{"i": "{{password|json}}"}"#;
    workspace.succeed(&["save", "a", "{{url}}", "-d", body, "--capture", "token = json $.id"]);
    workspace.succeed(&["save", "b", "{{url}}", "--auth", "bearer {{who}}"]);
    workspace.succeed(&["send", "a", "--session", "s"]);
    workspace.succeed(&["send", "b", "--session", "s"]);

    let kept = |name: &str| std::fs::read_to_string(workspace.dir.join(name)).unwrap();
    let (first, second) = (kept("history/a.json"), kept("history/b.json"));
    assert!(first.contains("x-echo: got ***") && !first.contains("fresh"), "{first}");
    assert!(!first.contains("ss/w"), "{first}");
    assert!(second.contains("plain ***, ***, ***, ***, ***, Ada"), "{second}");
}
