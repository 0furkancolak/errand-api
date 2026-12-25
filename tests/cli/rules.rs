//! Captures, expectations, sessions and running whole folders.

use crate::mock_server::{MockServer, Reply};
use crate::workspace::Workspace;

fn json(head: &str, body: &str) -> Reply {
    Reply::Bytes(format!("HTTP/1.1 {head}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).into_bytes())
}

#[test]
fn a_folder_runs_in_order_and_hands_values_on() {
    let server = MockServer::start_series(vec![
        json("201 Created\r\nX-Next: /users/7", r#"{"token": "hunter2"}"#),
        json("200 OK", r#"{"name": "Ada"}"#),
    ]);
    let workspace = Workspace::new();
    workspace.write("default.env", &format!("base_url={}", server.url));
    let login = ["--order", "1", "-d", "x", "--expect", "status 201"];
    let captures = ["--capture", "token = json $.token", "--capture", "next = header X-Next"];
    workspace.succeed(&[&["save", "shop/z-login", "{{base_url}}/login"][..], &login, &captures].concat());
    let user = ["--auth", "bearer {{token}}", "--expect", "json $.name == Ada", "--expect", "time < 60000"];
    workspace.succeed(&[&["save", "shop/a-user", "{{base_url}}{{next}}"][..], &user].concat());

    let outcome = workspace.succeed(&["run", "shop"]);
    server.received();
    let second = server.received().head;
    assert!(second.starts_with("get /users/7 ") && second.contains("authorization: bearer hunter2\r\n"));
    let output = outcome.stdout;
    assert!(output.find("shop/z-login") < output.find("shop/a-user"), "{output}");
    for expected in
        ["ok   status 201", "= captured {{token}}", "ok   json $.name == Ada", "2 passed, 0 failed"]
    {
        assert!(output.contains(expected), "{expected}\n{output}");
    }
    assert!(!output.contains("hunter2") && !outcome.stderr.contains("hunter2"));
}

#[test]
fn run_fails_when_an_expectation_does() {
    let replies = || vec![json("200 OK", r#"{"a": 1}"#), json("500 Oops", ""), json("404 Not Found", "")];
    let server = MockServer::start_series(replies().into_iter().chain(replies()).collect());
    let workspace = Workspace::new();
    workspace.succeed(&["save", "t/1", &server.url, "--expect", "json $.a == 2"]);
    workspace.succeed(&["save", "t/2", &server.url]);
    workspace.succeed(&["save", "t/3", &server.url, "--expect", "status 404"]);
    workspace.succeed(&["save", "t/4", "{{base_url}}/"]);

    let outcome = workspace.run(&["run", "t/"]);
    assert!(!outcome.success);
    let expected = [
        "FAIL json $.a == 2: got 1",
        "status below 400: got 500",
        "unknown variable `base_url`",
        "1 passed, 3 failed",
    ];
    for expected in expected {
        assert!(outcome.stdout.contains(expected), "{expected}\n{}", outcome.stdout);
    }
    let outcome = workspace.run(&["run", "t", "--stop-on-failure"]);
    assert!(outcome.stdout.contains("0 passed, 1 failed, 3 not sent"), "{}", outcome.stdout);
    assert!(workspace.fail(&["run", "nope"]).contains("no saved request or folder"));
}

#[test]
fn send_checks_expectations_but_still_prints_the_body() {
    let server = MockServer::respond("404 Not Found", "gone");
    let workspace = Workspace::new();
    workspace.succeed(&["save", "a", &server.url, "--expect", "status 2xx"]);
    let outcome = workspace.run(&["send", "a"]);
    assert_eq!((outcome.success, outcome.stdout.as_str()), (false, "gone"));
    assert!(
        outcome.stderr.contains("status 2xx: got 404") && outcome.stderr.contains("1 of 1 check(s) failed")
    );
}

#[test]
fn a_named_session_keeps_values_and_cookies() {
    let server = MockServer::start_series(vec![
        json("200 OK\r\nSet-Cookie: sid=hunter2; Path=/", r#"{"id": 7}"#),
        json("200 OK", ""),
        json("200 OK", ""),
    ]);
    let workspace = Workspace::new();
    workspace.succeed(&["save", "login", &server.url, "--capture", "id = json $.id"]);
    workspace.succeed(&["save", "user", &format!("{}/{{{{id}}}}", server.url)]);
    workspace.succeed(&["save", "plain", &server.url]);

    let outcome = workspace.succeed(&["send", "login", "--session", "s"]);
    assert!(!outcome.stderr.contains("hunter2"));
    workspace.succeed(&["send", "user", "--session", "s"]);
    workspace.succeed(&["send", "plain"]);
    assert!(!server.received().head.contains("cookie"));
    let user = server.received().head;
    assert!(user.starts_with("get /7 ") && user.contains("cookie: sid=hunter2\r\n"), "{user}");
    assert!(!server.received().head.contains("cookie"));

    workspace.succeed(&["forget", "s"]);
    assert!(workspace.fail(&["send", "user", "--session", "s"]).contains("unknown variable `id`"));
    assert!(workspace.fail(&["send", "user", "--session", "../s"]).contains("invalid session name"));
}

#[test]
fn select_prints_one_value() {
    let body = r#"{"orders": [{"id": 7, "name": "a \"b\""}]}"#;
    let server =
        MockServer::start_series(vec![json("200 OK", body), json("200 OK", body), json("200 OK", body)]);
    let workspace = Workspace::new();
    workspace.succeed(&["save", "a", &server.url]);
    assert_eq!(workspace.succeed(&["send", "a", "--select", "$.orders[0].name"]).stdout, "a \"b\"\n");
    assert!(workspace.succeed(&["send", "a", "--select", "$.orders"]).stdout.contains("\"id\": 7"));
    assert!(workspace.fail(&["send", "a", "--select", "$.x"]).contains("nothing at $.x"));
}

#[test]
fn vars_and_envs_tell_what_is_missing() {
    let workspace = Workspace::new();
    workspace.write("default.env", "base_url=http://h.test\n");
    workspace.write("staging.env", "base_url=http://h.test\nkey=hunter2\n");
    workspace.succeed(&["save", "s/1", "{{base_url}}/", "--capture", "id = json $.id"]);
    workspace.succeed(&["save", "s/2", "{{base_url}}/{{id}}", "--auth", "header X-Key: {{key}}"]);

    let outcome = workspace.run(&["vars", "s"]);
    assert!(!outcome.success && outcome.stdout.contains("MISSING, used by s/2"), "{}", outcome.stdout);
    assert!(outcome.stdout.contains("captured by s/1"));
    let complete = workspace.succeed(&["vars", "--env", "staging"]);
    assert!(!complete.stdout.contains("hunter2"));
    assert_eq!(workspace.succeed(&["envs"]).stdout, "default  lacks key\nstaging  complete\n");
}
