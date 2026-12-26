//! Redirects, compressed responses and file uploads.

use std::io::Write;

use flate2::Compression;
use flate2::write::GzEncoder;

use crate::mock_server::{MockServer, Reply};
use crate::workspace::Workspace;

fn redirect_to(target: &str) -> Reply {
    Reply::Bytes(
        format!("HTTP/1.1 302 Found\r\nLocation: {target}\r\nContent-Length: 0\r\n\r\n").into_bytes(),
    )
}

fn gzip_reply(body: &[u8]) -> Reply {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(body).unwrap();
    let packed = encoder.finish().unwrap();
    let head =
        format!("HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\n\r\n", packed.len());
    Reply::Bytes([head.into_bytes(), packed].concat())
}

#[test]
fn follows_a_redirect_without_giving_secrets_to_another_server() {
    let second = MockServer::respond("200 OK", "done");
    let first = MockServer::start(redirect_to(&format!("{}/next?token=hunter2", second.url)));
    let workspace = Workspace::new();
    let headers = ["-H", "Authorization: hunter2", "-H", "X-Id: {{id}}", "-H", "X-Plain: 1"];
    workspace.succeed(&[&["save", "a", &first.url][..], &headers].concat());
    let env = workspace.write("test.env", "id=hunter2");

    let outcome = workspace.succeed(&["send", "a", "--follow", "--env", &env]);
    assert_eq!(outcome.stdout, "done");
    assert!(outcome.stderr.contains("< 302 Found, continued at ") && !outcome.stderr.contains("hunter2"));
    assert!(first.received().head.contains("authorization: hunter2\r\n"));
    let received = second.received().head;
    assert!(received.starts_with("get /next?token=hunter2 ") && received.contains("x-plain: 1\r\n"));
    assert!(!received.contains("authorization") && !received.contains("x-id"), "{received}");
}

#[test]
fn keeps_headers_on_the_same_server() {
    let server = MockServer::start_series(vec![
        redirect_to("/next"),
        Reply::Bytes(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n".to_vec()),
    ]);
    let workspace = Workspace::new();
    workspace.succeed(&["save", "a", &server.url, "-H", "Authorization: x", "-d", "body"]);
    workspace.succeed(&["send", "a", "-L"]);
    assert_eq!(server.received().body, "body");
    let second = server.received();
    assert!(second.head.starts_with("get /next ") && second.head.contains("authorization: x\r\n"));
    assert_eq!(second.body, "");
}

#[test]
fn stops_after_too_many_redirects() {
    let server = MockServer::start_series((0..11).map(|_| redirect_to("/again")).collect());
    let workspace = Workspace::new();
    workspace.succeed(&["save", "a", &server.url]);
    assert!(workspace.fail(&["send", "a", "--follow"]).contains("stopped after 10 redirects"));
}

#[test]
fn the_timeout_covers_the_redirects() {
    let slow = MockServer::start(Reply::Hang(Vec::new()));
    let first = MockServer::start(redirect_to(&slow.url));
    let workspace = Workspace::new();
    workspace.succeed(&["save", "a", &first.url]);
    assert!(workspace.fail(&["send", "a", "-L", "--timeout", "1"]).contains("timed out after 1 s"));
    slow.wait_until_client_leaves();
}

#[test]
fn unpacks_a_compressed_response_within_the_limit() {
    let workspace = Workspace::new();
    let server = MockServer::start(gzip_reply(br#"{"a":1}"#));
    workspace.succeed(&["save", "a", &server.url]);
    assert_eq!(workspace.succeed(&["send", "a"]).stdout, "{\n  \"a\": 1\n}\n");
    assert!(server.received().head.contains("accept-encoding: gzip, deflate, br, zstd\r\n"));

    // Far smaller than the limit on the wire, far larger when unpacked.
    let server = MockServer::start(gzip_reply(&vec![b'x'; 1024 * 1024]));
    workspace.succeed(&["save", "bomb", &server.url]);
    let message = workspace.fail(&["send", "bomb", "--max-size", "10000"]);
    assert!(message.contains("larger than 10000 bytes"), "{message}");
}

#[test]
fn uploads_files_and_fields() {
    let server = MockServer::respond("200 OK", "");
    let workspace = Workspace::new();
    // Windows does not allow quotes in a file name.
    let (name, sent_name) = if cfg!(windows) {
        ("notes ş.txt", "notes ş.txt")
    } else {
        ("notes \"ş\".txt", "notes %22ş%22.txt")
    };
    let path = workspace.write(name, "file content");
    let folder = workspace.dir.to_str().unwrap();
    let env = workspace.write("test.env", &format!("name=Ada\ndir={folder}"));
    let file = path.replace(folder, "{{dir}}");
    let fields = ["-F", "who={{name}}", "-F", &format!("doc=@{file}"), "-F", "password=hunter2"];
    workspace.succeed(&[&["save", "a", &server.url][..], &fields].concat());

    let outcome = workspace.succeed(&["send", "a", "--env", &env]);
    assert!(outcome.stderr.contains("> form password=***") && !outcome.stderr.contains("hunter2"));
    let received = server.received();
    let boundary = received.head.split("boundary=").nth(1).unwrap().lines().next().unwrap();
    let expected = [
        "Content-Disposition: form-data; name=\"who\"\r\n\r\nAda\r\n",
        &format!(
            "Content-Disposition: form-data; name=\"doc\"; filename=\"{sent_name}\"\r\n\
             Content-Type: text/plain\r\n\r\nfile content\r\n"
        ),
        "Content-Disposition: form-data; name=\"password\"\r\n\r\nhunter2\r\n",
    ];
    let parts: String = expected.iter().map(|part| format!("--{boundary}\r\n{part}")).collect();
    assert_eq!(received.body, format!("{parts}--{boundary}--\r\n"));
}

#[test]
fn a_missing_upload_is_reported_before_anything_is_sent() {
    let workspace = Workspace::new();
    workspace.succeed(&["save", "a", "http://127.0.0.1:9/", "-F", "f=@/no/such/file"]);
    let message = workspace.fail(&["send", "a"]);
    assert!(
        message.contains("form field f") && message.replace('\\', "/").contains("/no/such/file"),
        "{message}"
    );
}
