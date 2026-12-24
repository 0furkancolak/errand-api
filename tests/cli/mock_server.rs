use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(10);

/// What the server does after it has read the request.
pub enum Reply {
    /// Send these bytes and close.
    Bytes(Vec<u8>),
    /// Send these bytes, then keep the connection open until the client leaves.
    Hang(Vec<u8>),
}

pub struct ReceivedRequest {
    pub head: String,
    pub body: String,
}

/// Gives each connection the next reply, on a port chosen by the system.
pub struct MockServer {
    pub url: String,
    requests: Receiver<ReceivedRequest>,
    client_left: Receiver<()>,
}

impl MockServer {
    pub fn start(reply: Reply) -> Self {
        Self::start_series(vec![reply])
    }

    pub fn start_series(replies: Vec<Reply>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (request_sender, requests) = mpsc::channel();
        let (left_sender, client_left) = mpsc::channel();
        thread::spawn(move || {
            for reply in replies {
                let (stream, _) = listener.accept().unwrap();
                stream.set_read_timeout(Some(PATIENCE)).unwrap();
                let mut reader = BufReader::new(stream);
                // A test that does not look at the request has dropped the receiver.
                let _ = request_sender.send(read_request(&mut reader));
                match reply {
                    Reply::Bytes(bytes) => write_reply(reader.get_mut(), &bytes),
                    Reply::Hang(bytes) => {
                        write_reply(reader.get_mut(), &bytes);
                        if client_closes(&mut reader) {
                            let _ = left_sender.send(());
                        }
                    }
                }
            }
        });
        Self { url, requests, client_left }
    }

    pub fn respond(head: &str, body: &str) -> Self {
        let length = body.len();
        let reply = format!("HTTP/1.1 {head}\r\nContent-Length: {length}\r\n\r\n{body}");
        Self::start(Reply::Bytes(reply.into_bytes()))
    }

    pub fn received(&self) -> ReceivedRequest {
        self.requests.recv_timeout(PATIENCE).expect("the server received no request")
    }

    pub fn wait_until_client_leaves(&self) {
        self.client_left.recv_timeout(PATIENCE).expect("the client kept its connection open");
    }
}

fn read_request(reader: &mut BufReader<TcpStream>) -> ReceivedRequest {
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        assert_ne!(reader.read_line(&mut head).unwrap(), 0, "the request ended early");
    }
    let mut body = vec![0; content_length(&head)];
    reader.read_exact(&mut body).unwrap();
    ReceivedRequest { head: head.to_ascii_lowercase(), body: String::from_utf8(body).unwrap() }
}

fn content_length(head: &str) -> usize {
    head.to_ascii_lowercase()
        .lines()
        .find_map(|line| line.strip_prefix("content-length:")?.trim().parse().ok())
        .unwrap_or(0)
}

/// The client is allowed to leave early, for example when the body is too large.
fn write_reply(stream: &mut TcpStream, bytes: &[u8]) {
    let _ = stream.write_all(bytes);
}

fn client_closes(reader: &mut BufReader<TcpStream>) -> bool {
    match reader.read(&mut [0]) {
        Ok(count) => count == 0,
        Err(error) => error.kind() == std::io::ErrorKind::ConnectionReset,
    }
}
