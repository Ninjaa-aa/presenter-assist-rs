//! A small HTTP server on localhost that answers a set number of requests
//! and records what it receives.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

#[derive(Debug)]
pub struct Recorded {
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: serde_json::Value,
}

impl Recorded {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

pub struct MockServer {
    pub url: String,
    rx: Receiver<Recorded>,
}

impl MockServer {
    /// Answers one request with `status` and `reply`, after `delay`.
    pub fn start(status: u16, reply: &'static str, delay: Duration) -> Self {
        Self::serve(vec![(status, String::new(), reply)], delay)
    }

    /// Answers one request with a redirect to `location`.
    pub fn redirect(location: &str) -> Self {
        Self::serve(
            vec![(301, format!("location: {location}\r\n"), "{}")],
            Duration::ZERO,
        )
    }

    /// Answers one request per reply, in order.
    pub fn sequence(replies: &[(u16, &'static str)]) -> Self {
        let replies = replies
            .iter()
            .map(|&(status, reply)| (status, String::new(), reply))
            .collect();
        Self::serve(replies, Duration::ZERO)
    }

    fn serve(replies: Vec<(u16, String, &'static str)>, delay: Duration) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for (status, extra, reply) in replies {
                let (stream, _) = listener.accept().unwrap();
                let recorded = read_request(&stream);
                let _ = tx.send(recorded);
                thread::sleep(delay);
                let mut stream = stream;
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\n{extra}content-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{reply}",
                    reply.len()
                );
            }
        });
        Self { url, rx }
    }

    pub fn ok(body: &'static str) -> Self {
        Self::start(200, body, Duration::ZERO)
    }

    pub fn request(&self) -> Recorded {
        self.rx.recv_timeout(Duration::from_secs(5)).unwrap()
    }
}

fn read_request(stream: &std::net::TcpStream) -> Recorded {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let path = line
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .to_owned();
    let mut headers = Vec::new();
    loop {
        let mut h = String::new();
        reader.read_line(&mut h).unwrap();
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.push((k.trim().to_owned(), v.trim().to_owned()));
        }
    }
    let len: usize = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .map_or(0, |(_, v)| v.parse().unwrap());
    let mut raw = vec![0; len];
    reader.read_exact(&mut raw).unwrap();
    let body = serde_json::from_slice(&raw).unwrap_or(serde_json::Value::Null);
    Recorded {
        path,
        headers,
        body,
    }
}
