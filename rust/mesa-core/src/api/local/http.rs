//! One HTTP/1.1 message on a connection that closes after it.
use crate::api::Pair;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

const HEAD: u64 = 64 << 10;
const BODY: u64 = 4 << 20;

pub(super) struct Asked {
    pub method: String,
    /// A path, or a whole URL when this is used as a proxy.
    pub target: String,
    pub headers: Vec<Pair>,
    pub body: Vec<u8>,
}

impl Asked {
    pub fn header(&self, name: &str) -> Option<&str> {
        let row = self.headers.iter().find(|h| h.key == name)?;
        Some(&row.value)
    }

    /// A page elsewhere whose name was pointed at 127.0.0.1 has another Host.
    pub fn here(&self, port: u16) -> bool {
        self.header("host").is_some_and(|host| {
            ["127.0.0.1", "localhost"]
                .iter()
                .any(|name| host == format!("{name}:{port}"))
        })
    }
}

pub(super) fn head(reader: &mut impl BufRead) -> Option<(String, Vec<Pair>)> {
    let mut reader = reader.take(HEAD);
    let mut first = String::new();
    reader.read_line(&mut first).ok()?;
    let mut headers = vec![];
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim_end();
        if line.is_empty() {
            return Some((first.trim_end().to_owned(), headers));
        }
        let (key, value) = line.split_once(':')?;
        headers.push(Pair {
            key: key.to_ascii_lowercase(),
            value: value.trim().to_owned(),
            enabled: true,
            description: String::new(),
        });
    }
}

fn chunked(headers: &[Pair]) -> bool {
    headers
        .iter()
        .any(|h| h.key == "transfer-encoding" && h.value.eq_ignore_ascii_case("chunked"))
}

fn dechunk(reader: &mut impl BufRead) -> Option<Vec<u8>> {
    let mut body = vec![];
    loop {
        let mut size = String::new();
        reader.take(1024).read_line(&mut size).ok()?;
        let size = u64::from_str_radix(size.split(';').next()?.trim(), 16).ok()?;
        if size == 0 {
            return Some(body);
        }
        if body.len() as u64 + size > BODY {
            return None;
        }
        let read = reader.take(size).read_to_end(&mut body).ok()?;
        let mut end = [0; 2];
        reader.read_exact(&mut end).ok()?;
        if read as u64 != size || end != *b"\r\n" {
            return None;
        }
    }
}

/// The body after `headers`. Without a length it is empty, or with `open` all until the end.
pub(super) fn body(reader: &mut impl BufRead, headers: &[Pair], open: bool) -> Option<Vec<u8>> {
    if chunked(headers) {
        return dechunk(reader);
    }
    let mut body = vec![];
    let size: u64 = match headers.iter().find(|h| h.key == "content-length") {
        Some(length) => length.value.parse().ok()?,
        None if open => {
            let read = reader.take(BODY + 1).read_to_end(&mut body);
            // A peer that ends TLS without a notice has still sent its answer.
            let ended = read.map_or_else(|e| e.kind() == ErrorKind::UnexpectedEof, |_| true);
            return (ended && body.len() as u64 <= BODY).then_some(body);
        }
        None => 0,
    };
    if size > BODY {
        return None;
    }
    reader.take(size).read_to_end(&mut body).ok()?;
    (body.len() as u64 == size).then_some(body)
}

pub(super) fn read(stream: &TcpStream) -> Option<Asked> {
    let limit = Some(Duration::from_secs(10));
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(limit).ok()?;
    stream.set_write_timeout(limit).ok()?;
    let mut reader = BufReader::new(stream);
    let (first, headers) = head(&mut reader)?;
    let mut words = first.split(' ');
    let (method, target) = (words.next()?.to_owned(), words.next()?.to_owned());
    let body = body(&mut reader, &headers, false)?;
    Some(Asked {
        method,
        target,
        headers,
        body,
    })
}

/// An answer without a body, as to HEAD. Its length, if any, is one of `headers`.
pub(super) fn reply_head(mut stream: &TcpStream, status: u16, headers: &[(&str, &str)]) {
    let mut head = format!(
        "HTTP/1.1 {status} {}\r\n",
        crate::api::guidance::reason(status)
    );
    for (key, value) in headers {
        head.push_str(&format!("{key}: {value}\r\n"));
    }
    head.push_str("Connection: close\r\n\r\n");
    let _ = stream.write_all(head.as_bytes());
}

pub(super) fn reply(mut stream: &TcpStream, status: u16, headers: &[(&str, &str)], body: &[u8]) {
    let length = body.len().to_string();
    let mut headers = headers.to_vec();
    headers.push(("Content-Length", &length));
    reply_head(stream, status, &headers);
    let _ = stream.write_all(body);
}
