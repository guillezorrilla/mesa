//! The exact HTTP/1.1 subset shared by the disposable mock and one-shot receiver.
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

pub(super) enum Input {
    Get,
    Post(bool),
}

/// The request line and body of one complete request to this port.
pub(super) fn message(stream: &mut TcpStream, port: u16) -> Option<(String, Vec<u8>)> {
    let limit = Duration::from_millis(300);
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(limit)).ok()?;
    stream.set_write_timeout(Some(limit)).ok()?;
    let started = Instant::now();
    let mut bytes = [0; 8192];
    let mut used = 0;
    while started.elapsed() < limit && used < bytes.len() {
        let n = stream.read(&mut bytes[used..]).ok()?;
        if n == 0 {
            break;
        }
        used += n;
        let Some(end) = bytes[..used].windows(4).position(|w| w == b"\r\n\r\n") else {
            continue;
        };
        let mut lines = std::str::from_utf8(&bytes[..end]).ok()?.split("\r\n");
        let first = lines.next()?;
        let mut host = None;
        let mut length = None;
        for line in lines {
            let (key, value) = line.split_once(':')?;
            match key.to_ascii_lowercase().as_str() {
                "host" if host.is_none() => host = Some(value.trim()),
                "content-length" if length.is_none() => {
                    length = Some(value.trim().parse::<usize>().ok()?)
                }
                "host" | "content-length" | "transfer-encoding" => return None,
                _ => {}
            }
        }
        if host? != format!("127.0.0.1:{port}") {
            return None;
        }
        let body = &bytes[end + 4..used];
        if let Some(body) = body.get(..length.unwrap_or_default()) {
            return Some((first.to_owned(), body.to_vec()));
        }
    }
    None
}

pub(super) fn receive(stream: &mut TcpStream, port: u16, path: &str) -> Option<Input> {
    let (line, body) = message(stream, port)?;
    if line == format!("GET {path} HTTP/1.1") && body.is_empty() {
        return Some(Input::Get);
    }
    if line != format!("POST {path} HTTP/1.1") {
        return None;
    }
    let payload: serde_json::Value = serde_json::from_slice(&body).ok()?;
    Some(Input::Post(payload.get("ok")?.as_bool()?))
}

pub(super) fn reply(mut stream: TcpStream, status: &str, body: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}
