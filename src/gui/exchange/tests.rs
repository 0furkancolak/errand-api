use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use anyhow::anyhow;
use ureq::http::{HeaderMap, HeaderValue, StatusCode};

use super::*;
use crate::request::Method;
use crate::transport::{Limits, Redirects};

const PATIENCE: Duration = Duration::from_secs(10);

fn client() -> Client {
    Client::new(Limits { timeout: Duration::from_secs(60), max_response_bytes: 1000 }, Redirects::Show)
}

fn answer(status: u16, body: &[u8]) -> Answer {
    let mut headers = HeaderMap::new();
    headers.insert("set-cookie", HeaderValue::from_static("hunter2"));
    headers.insert("x-a", HeaderValue::from_static("1"));
    let status = StatusCode::from_u16(status).unwrap();
    let body = body.to_vec();
    let timing = Timing { first_byte: Duration::from_millis(5), ..Default::default() };
    Answer::from(&Response { status, headers, body, timing, hops: Vec::new() })
}

#[test]
fn shows_the_response_with_secrets_hidden() {
    let answer = answer(200, br#"{"a":1}"#);
    assert_eq!((&*answer.status, &*answer.duration, &*answer.size), ("200 OK", "5 ms", "7 B"));
    assert_eq!(answer.body_kind, BodyKind::Json);
    assert_eq!(answer.headers, "set-cookie: ***\nx-a: 1");
    assert_eq!(answer.shown_body, "{\n  \"a\": 1\n}");
    assert_eq!(answer.outcome, Outcome::Success);
}

#[test]
fn grades_the_status() {
    for (status, outcome) in [(204, Outcome::Success), (302, Outcome::Redirect), (404, Outcome::Error)] {
        assert_eq!(answer(status, b"").outcome, outcome);
    }
}

#[test]
fn a_binary_body_is_only_mentioned() {
    let answer = answer(200, b"\xff\x00");
    assert!(answer.full_body.is_none() && answer.shown_body.is_empty());
    assert!(answer.notes[0].contains("not text"));
}

#[test]
fn a_huge_body_is_shown_in_part_and_kept_in_full() {
    let body = "ş".repeat(MAX_SHOWN_BYTES);
    let answer = answer(200, body.as_bytes());
    assert!(answer.shown_body.len() <= MAX_SHOWN_BYTES + MAX_SHOWN_BYTES / 1000);
    assert!(answer.shown_body.lines().all(|line| line.len() <= MAX_SHOWN_LINE));
    assert_eq!(answer.full_body.unwrap(), body);
    assert!(answer.notes[0].contains("first part"));
}

#[test]
fn breaking_lines_loses_nothing() {
    let text = format!("a\n{}\n\nb\n", "ş".repeat(MAX_SHOWN_LINE));
    assert_eq!(break_long_lines(&text).replace('\n', ""), text.replace('\n', ""));
    assert_eq!(break_long_lines("a\n\nb"), "a\n\nb");
}

#[test]
fn only_the_awaited_answer_counts() {
    let mut exchange = Exchange::default();
    let first = exchange.start(client());
    let second = exchange.start(client());
    assert!(!exchange.finish(first, Ok(answer(200, b""))));
    assert!(exchange.is_running());
    assert!(exchange.finish(second, Err(anyhow!("host not found"))));
    assert!(matches!(exchange.state(), State::Failed(message) if message == "host not found"));
}

#[test]
fn an_answer_after_cancelling_is_ignored() {
    let mut exchange = Exchange::default();
    let ticket = exchange.start(client());
    exchange.cancel();
    assert!(!exchange.finish(ticket, Ok(answer(200, b""))));
    assert!(matches!(exchange.state(), State::Cancelled));
}

#[test]
fn cancelling_closes_the_connection_at_once() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let request = SavedRequest { method: Method::Get, url, headers: vec![], ..Default::default() };
    let mut exchange = Exchange::default();
    let client = client();
    exchange.start(client.clone());
    let job =
        Job { client, variables: Variables::default(), request, purpose: Purpose::Single, history: None };
    let (sender, result) = mpsc::channel();
    thread::spawn(move || sender.send(job.perform()).unwrap());

    let (mut stream, _) = listener.accept().unwrap();
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    assert!(stream.read(&mut [0; 16]).unwrap() > 0);
    exchange.cancel();
    #[cfg(unix)]
    assert!(result.recv_timeout(PATIENCE).unwrap().is_err());
    let mut rest = Vec::new();
    stream.read_to_end(&mut rest).unwrap();
    // Windows does not wake a read that already waits. It ends when the server closes its side.
    #[cfg(windows)]
    {
        drop(stream);
        assert!(result.recv_timeout(PATIENCE).unwrap().is_err());
    }
}

#[test]
fn shows_long_times_and_large_sizes_in_larger_units() {
    assert_eq!(format_duration(Duration::from_millis(999)), "999 ms");
    assert_eq!(format_duration(Duration::from_millis(1240)), "1.24 s");
    assert_eq!([0, 999, 1500, 8_697_780].map(format_size), ["0 B", "999 B", "1.5 KB", "8.7 MB"]);
}

#[test]
fn tells_text_and_binary_bodies_apart() {
    assert_eq!(answer(200, b"plain").body_kind, BodyKind::Text);
    assert_eq!(answer(200, b"\xff\x00").body_kind, BodyKind::Binary);
}

#[test]
fn a_job_applies_the_rules_of_the_request() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let request = SavedRequest {
        url,
        expect: vec!["json $.id == 8".to_owned().try_into().unwrap()],
        capture: vec!["id = json $.id".to_owned().try_into().unwrap()],
        ..Default::default()
    };
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        assert!(stream.read(&mut [0; 1024]).unwrap() > 0);
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\n\r\n{\"id\":7}").unwrap();
    });
    let job = Job {
        client: client(),
        variables: Variables::default(),
        request,
        purpose: Purpose::Single,
        history: None,
    };
    let finished = job.perform().unwrap();
    assert!(finished.answer.has_failed_checks());
    assert_eq!(finished.captured, [("id".to_owned(), "7".to_owned())]);
    assert_eq!(finished.answer.captured, ["id"]);
    assert_eq!(finished.answer.tree.visible("").len(), 2);
}

#[test]
fn a_job_keeps_no_known_secret_in_the_history() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        assert!(stream.read(&mut [0; 1024]).unwrap() > 0);
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 15\r\n\r\n{\"i\":\"hunter2\"}").unwrap();
    });
    let dir = std::env::temp_dir().join(format!("errand-api-job-history-{}", std::process::id()));
    let name = RequestName::parse("a").unwrap();
    let mut variables = Variables::default();
    variables.set("password", "hunter2");
    let job = Job {
        client: client(),
        variables,
        request: SavedRequest { url, ..Default::default() },
        purpose: Purpose::Single,
        history: Some((History::new(&dir), name.clone())),
    };
    job.perform().unwrap();
    let body = History::new(&dir).entry(&name, 1).unwrap().body;
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(body.unwrap(), "{\n  \"i\": \"***\"\n}");
}

#[test]
fn a_failure_is_named_in_a_few_words() {
    assert_eq!(failure_heading("timed out after 1 s"), "Timed out");
    assert_eq!(failure_heading("url: unknown variable `id`"), "Not sent, a value is missing");
    let refused = "request failed: the certificate of the server was not accepted: UnknownIssuer";
    assert_eq!(failure_heading(refused), "Certificate not accepted");
    assert_eq!(failure_heading("request failed: io: Connection refused (os error 61)"), "No connection");
    let address = "url must start with http:// or https://";
    assert_eq!(failure_heading(address), "Not sent, the address is not valid");
    assert_eq!(failure_heading("a HEAD request cannot have a body"), "Request failed");
}
