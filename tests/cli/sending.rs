use std::io::Read;
use std::net::TcpListener;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

use crate::mock_server::{MockServer, Reply};
use crate::workspace::Workspace;

/// Far below the default timeout, far above what a slow test machine needs.
const SOON: Duration = Duration::from_secs(8);

fn workspace_with(url: &str) -> Workspace {
    let workspace = Workspace::new();
    workspace.succeed(&["save", "users", url]);
    workspace
}

#[test]
fn sends_the_request_with_variables_replaced() {
    let server = MockServer::respond("201 Created\r\nContent-Type: application/json", r#"{"id":7}"#);
    let workspace = Workspace::new();
    let env = workspace.write("test.env", &format!("base_url={}\ntoken=hunter2\nname=Ada\n", server.url));
    let (url, token, body) =
        ("{{base_url}}/users?x=1", "Authorization: Bearer {{token}}", r#"{"n":"{{name}}"}"#);
    workspace.succeed(&[
        "save",
        "users",
        url,
        "-X",
        "put",
        "-H",
        token,
        "-H",
        "X-Plain: {{name}}",
        "-d",
        body,
    ]);

    let outcome = workspace.succeed(&["send", "users", "--env", &env]);
    let received = server.received();
    assert!(received.head.starts_with("put /users?x=1 http/1.1\r\n"), "{}", received.head);
    assert!(received.head.contains("authorization: bearer hunter2\r\n"));
    assert!(received.head.contains("x-plain: ada\r\n"));
    assert_eq!(received.body, r#"{"n":"Ada"}"#);

    assert_eq!(outcome.stdout, "{\n  \"id\": 7\n}\n");
    for expected in
        ["> PUT {{base_url}}/users?x=1", "< 201 Created (", " ms, 8 bytes)", "> X-Plain: {{name}}"]
    {
        assert!(outcome.stderr.contains(expected), "{expected} is missing in {}", outcome.stderr);
    }
    assert!(outcome.stderr.contains("< content-type: application/json"));
}

#[test]
fn masks_secrets_in_both_directions() {
    let head = "200 OK\r\nSet-Cookie: id=hunter2\r\nLocation: /x?access_token=hunter2";
    let server = MockServer::respond(head, "ok");
    let workspace = Workspace::new();
    let url = format!("{}/?api_key=hunter2", server.url);
    workspace.succeed(&["save", "users", &url, "-H", "Authorization: hunter2", "-H", "Cookie: a=hunter2"]);

    let stderr = workspace.succeed(&["send", "users"]).stderr;
    assert!(!stderr.contains("hunter2"), "{stderr}");
    for expected in ["> Authorization: ***", "> Cookie: ***", "< set-cookie: ***", "access_token=***"] {
        assert!(stderr.contains(expected), "{expected} is missing in {stderr}");
    }
}

#[test]
fn uses_default_env_when_no_file_is_chosen() {
    let server = MockServer::respond("200 OK", "ok");
    let workspace = workspace_with("{{base_url}}/");
    workspace.write("default.env", &format!("base_url={}", server.url));
    assert_eq!(workspace.succeed(&["send", "users"]).stdout, "ok");
}

#[test]
fn names_an_unknown_variable() {
    let workspace = workspace_with("{{base_url}}/");
    assert!(workspace.fail(&["send", "users"]).contains("unknown variable `base_url`"));
    assert!(workspace.fail(&["send", "users", "--env", "/no/such.env"]).contains("/no/such.env"));
}

#[test]
fn a_variable_cannot_add_a_header_line_or_a_bad_url() {
    let workspace = workspace_with("{{base_url}}/");
    let env = workspace.write("test.env", "base_url=ftp://hunter2");
    let message = workspace.fail(&["send", "users", "--env", &env]);
    assert!(message.contains("http:// or https://") && !message.contains("hunter2"), "{message}");

    workspace.succeed(&["save", "header", "http://h.test/", "-H", "X-A: {{value}}"]);
    let env = workspace.write("test.env", "value=hunter2\u{b}x");
    let message = workspace.fail(&["send", "header", "--env", &env]);
    assert!(message.contains("header X-A") && !message.contains("hunter2"), "{message}");
}

#[test]
fn an_error_status_is_still_a_response() {
    let server = MockServer::respond("404 Not Found", "missing");
    let outcome = workspace_with(&server.url).succeed(&["send", "users"]);
    assert!(outcome.stderr.contains("< 404 Not Found"));
    assert_eq!(outcome.stdout, "missing");
}

#[test]
fn shows_a_redirect_instead_of_following_it() {
    let server = MockServer::respond("302 Found\r\nLocation: http://127.0.0.1:1/next", "");
    let outcome = workspace_with(&server.url).succeed(&["send", "users"]);
    assert!(outcome.stderr.contains("< 302 Found"));
    assert!(outcome.stderr.contains("< location: http://127.0.0.1:1/next"));
}

#[test]
fn sends_a_body_with_get_and_announces_an_empty_post() {
    let server = MockServer::respond("200 OK", "");
    let workspace = Workspace::new();
    workspace.succeed(&["save", "search", &server.url, "-X", "GET", "-d", "query"]);
    workspace.succeed(&["send", "search"]);
    assert_eq!(server.received().body, "query");

    let server = MockServer::respond("200 OK", "");
    workspace.succeed(&["save", "ping", &server.url, "-X", "POST"]);
    workspace.succeed(&["send", "ping"]);
    assert!(server.received().head.contains("content-length: 0\r\n"));
}

#[test]
fn gives_up_when_the_server_never_answers() {
    let server = MockServer::start(Reply::Hang(Vec::new()));
    let workspace = workspace_with(&server.url);
    let started = Instant::now();
    assert!(workspace.fail(&["send", "users", "--timeout", "1"]).contains("timed out after 1 s"));
    assert!(started.elapsed() < SOON);
    server.wait_until_client_leaves();
}

#[test]
fn gives_up_when_the_body_stalls() {
    let server = MockServer::start(Reply::Hang(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc".to_vec()));
    let outcome = workspace_with(&server.url).run(&["send", "users", "--timeout", "1"]);
    assert!(!outcome.success && outcome.stdout.is_empty());
    assert!(outcome.stderr.contains("timed out after 1 s"), "{}", outcome.stderr);
}

#[test]
fn limits_the_response_size() {
    let exact = MockServer::respond("200 OK", "hello");
    let workspace = workspace_with(&exact.url);
    assert_eq!(workspace.succeed(&["send", "users", "--max-size", "5"]).stdout, "hello");

    let endless = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n6\r\n123456\r\n".to_vec();
    let server = MockServer::start(Reply::Hang(endless));
    let outcome = workspace_with(&server.url).run(&["send", "users", "--max-size", "5"]);
    assert!(!outcome.success && outcome.stdout.is_empty());
    assert!(outcome.stderr.contains("larger than 5 bytes"), "{}", outcome.stderr);
}

#[test]
fn reports_a_response_that_is_cut_off_or_not_http() {
    for reply in [&b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc"[..], b"garbage\r\n\r\n", b""] {
        let server = MockServer::start(Reply::Bytes(reply.to_vec()));
        let outcome = workspace_with(&server.url).run(&["send", "users"]);
        assert!(!outcome.success && outcome.stdout.is_empty(), "{:?}", String::from_utf8_lossy(reply));
        assert!(outcome.stderr.contains("error: request failed"), "{}", outcome.stderr);
    }
}

#[test]
fn reports_a_refused_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    assert!(workspace_with(&url).fail(&["send", "users"]).contains("error: request failed"));
}

#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

#[cfg(unix)]
fn interrupt(child: &Child) {
    let kill = std::process::Command::new("kill").args(["-INT", &child.id().to_string()]).status();
    assert!(kill.unwrap().success());
}

/// What Ctrl+Break does in a console. Ctrl+C cannot be sent to a single program.
#[cfg(windows)]
fn interrupt(child: &Child) {
    use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent};

    // SAFETY: the call takes no pointers, and the child leads a process group of its own.
    assert_ne!(unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, child.id()) }, 0);
}

#[test]
fn an_interrupt_ends_the_program_and_its_connection() {
    let server = MockServer::start(Reply::Hang(Vec::new()));
    let workspace = workspace_with(&server.url);
    let mut command = workspace.command(&["send", "users"]);
    // Ctrl+Break is sent to a process group, which must not contain the tests.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, CREATE_NEW_PROCESS_GROUP);
    let mut child = command.stderr(Stdio::null()).spawn().unwrap();
    server.received();

    interrupt(&child);
    server.wait_until_client_leaves();
    assert!(!child.wait().unwrap().success());
}

#[test]
fn a_closed_output_pipe_is_not_an_error() {
    let server = MockServer::respond("200 OK", &"x".repeat(1024 * 1024));
    let workspace = workspace_with(&server.url);
    let mut command = workspace.command(&["send", "users"]);
    let mut child = command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    drop(child.stdout.take());

    let mut stderr = String::new();
    child.stderr.take().unwrap().read_to_string(&mut stderr).unwrap();
    assert!(child.wait().unwrap().success());
    assert!(!stderr.contains("error"), "{stderr}");
}

/// Runs `send` with a stderr that nobody reads, as in `send x 2>&1 | true`.
fn send_with_closed_stderr(workspace: &Workspace) -> std::process::Output {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    workspace.command(&["send", "users"]).stderr(writer).output().unwrap()
}

#[test]
fn a_closed_stderr_does_not_stop_the_request() {
    let server = MockServer::respond("200 OK", "hello");
    let output = send_with_closed_stderr(&workspace_with(&server.url));
    server.received();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"hello");
}

#[test]
fn a_failed_request_is_a_failure_even_with_a_closed_stderr() {
    let server = MockServer::start(Reply::Bytes(Vec::new()));
    assert!(!send_with_closed_stderr(&workspace_with(&server.url)).status.success());
}

#[test]
fn never_shows_the_tail_of_a_secret() {
    let server = MockServer::respond("302 Found\r\nLocation: /cb?token=AAA;SECRETTAIL", "");
    let workspace = workspace_with(&format!("{}/?password=ab;SECRETTAIL&token=ab?SECRETTAIL", server.url));
    let listed = workspace.succeed(&["list"]).stdout;
    let sent = workspace.succeed(&["send", "users"]).stderr;
    assert!(server.received().head.contains("password=ab;secrettail&token=ab?secrettail"));
    assert!(!listed.contains("SECRETTAIL") && !sent.contains("SECRETTAIL"), "{listed}{sent}");
}

#[test]
fn refuses_an_invalid_port_from_a_variable() {
    let workspace = workspace_with("{{base_url}}/x");
    let env = workspace.write("test.env", "base_url=http://127.0.0.1:99999");
    assert!(workspace.fail(&["send", "users", "--env", &env]).contains("invalid port"));
    assert!(workspace.fail(&["save", "bad", "http://127.0.0.1:80800/x"]).contains("invalid port"));
}

#[test]
fn an_environment_comment_is_not_sent() {
    let server = MockServer::respond("200 OK", "");
    let workspace = Workspace::new();
    workspace.succeed(&["save", "users", "{{base_url}}/", "-H", "X-Id: [{{id}}]"]);
    let env = workspace.write("test.env", &format!("export base_url={} # local\nid=7 # note\n", server.url));
    workspace.succeed(&["send", "users", "--env", &env]);
    assert!(server.received().head.contains("x-id: [7]\r\n"));
}

#[test]
fn says_when_a_variable_has_no_scheme() {
    let workspace = workspace_with("{{base_url}}/x");
    let env = workspace.write("test.env", "base_url=127.0.0.1:8000");
    let message = workspace.fail(&["send", "users", "--env", &env]);
    assert!(message.contains("url must start with http:// or https://"), "{message}");
    assert!(!message.contains("127.0.0.1"), "{message}");
}

#[test]
fn encodes_non_ascii_characters_in_the_path_and_query() {
    let server = MockServer::respond("200 OK", "");
    let workspace = workspace_with("{{base_url}}/ş/%C3%BC%2f?q={{word}}&r=a%20b");
    let env = workspace.write("test.env", &format!("base_url={}\nword=çay☕", server.url));
    workspace.succeed(&["send", "users", "--env", &env]);
    let head = server.received().head;
    assert!(head.starts_with("get /%c5%9f/%c3%bc%2f?q=%c3%a7ay%e2%98%95&r=a%20b http/1.1\r\n"), "{head}");
}

#[test]
fn refuses_a_non_ascii_host_from_a_variable() {
    let workspace = workspace_with("http://{{host}}/x");
    let env = workspace.write("test.env", "host=şehir.test");
    let message = workspace.fail(&["send", "users", "--env", &env]);
    assert!(message.contains("url host must be ASCII"), "{message}");
    assert!(!message.contains("şehir"), "{message}");
}
