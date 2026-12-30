//! The listener on 127.0.0.1 that a sign-in in the browser comes back to: a source's through the
//! Broker (sources/connect.rs), or the company's own provider (signin/connect.rs).

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use crate::cli::output::Failure;

pub struct Loopback {
    listener: TcpListener,
    pub port: u16,
}

/// Listens on `port`, 0 for any free one.
pub fn listen(port: u16) -> std::io::Result<Loopback> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    let port = listener.local_addr()?.port();
    Ok(Loopback { listener, port })
}

impl Loopback {
    pub(crate) fn into_listener(self) -> TcpListener {
        self.listener
    }

    /// The query of the first `GET /callback`, answered with `page`; `Ok(None)` once `wait` is over
    /// or `goes_on`, asked a few times a second, says no.
    pub fn callback(
        &self,
        wait: Duration,
        page: &str,
        goes_on: impl Fn() -> bool,
    ) -> Result<Option<String>, Failure> {
        let failed = |e: std::io::Error| {
            Failure::internal(crate::shared::state::node_error(&e, "accept", ""))
        };
        self.listener.set_nonblocking(true).map_err(failed)?;
        let until = Instant::now() + wait;
        let mut asked = Instant::now();
        loop {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    if let Some(query) = self.take(stream, page) {
                        return Ok(Some(query));
                    }
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    if asked.elapsed() > Duration::from_millis(200) {
                        asked = Instant::now();
                        if !goes_on() {
                            return Ok(None);
                        }
                    }
                    if Instant::now() >= until {
                        return Ok(None);
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(e) => return Err(failed(e)),
            }
        }
    }

    /// One request: the query of a `GET /callback` to this very address, answered with `page`; any
    /// other gets a 404. A page elsewhere whose name was pointed at 127.0.0.1 has another Host.
    fn take(&self, mut stream: TcpStream, page: &str) -> Option<String> {
        stream.set_nonblocking(false).ok()?;
        stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
        let mut head = Vec::new();
        let mut buf = [0u8; 2048];
        while !head.windows(4).any(|w| w == b"\r\n\r\n") && head.len() < 65536 {
            let n = stream.read(&mut buf).ok()?;
            if n == 0 {
                break;
            }
            head.extend_from_slice(&buf[..n]);
        }
        let text = String::from_utf8_lossy(&head);
        let mut first = text.lines().next()?.split(' ');
        let (method, target) = (first.next()?, first.next()?);
        let target = target.split('#').next()?;
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let mut headers = text.lines().skip(1).filter_map(|line| line.split_once(':'));
        let host = headers.find(|(name, _)| name.eq_ignore_ascii_case("host"));
        let ours = host.is_some_and(|(_, host)| {
            let host = host.trim();
            ["127.0.0.1", "localhost"]
                .iter()
                .any(|name| host == format!("{name}:{}", self.port))
        });
        // shortcut: the path is matched as sent; a dot segment URL would resolve is a 404 here.
        if ours && method == "GET" && path == "/callback" {
            let reply = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{page}",
                page.len()
            );
            let _ = stream.write_all(reply.as_bytes());
            return Some(query.to_owned());
        }
        let _ = stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nconnection: close\r\ncontent-length: 0\r\n\r\n");
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_callback_to_this_address_is_taken() {
        let at = listen(0).unwrap();
        let port = at.port;
        let ask = move |target: &str, host: &str| {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let request = format!("GET {target} HTTP/1.1\r\nHost: {host}\r\n\r\n");
            stream.write_all(request.as_bytes()).unwrap();
            let mut said = String::new();
            let _ = stream.read_to_string(&mut said);
            said.split(' ').nth(1).unwrap_or_default().to_owned()
        };
        let browser = std::thread::spawn(move || {
            let here = format!("127.0.0.1:{port}");
            [
                ask("/callback?code=a", "evil.example"),
                ask("/callback?code=b", &format!("evil.example:{port}")),
                ask("/other?code=c", &here),
                ask("/callback?code=d", &here),
            ]
        });
        let query = at.callback(Duration::from_secs(10), "ok", || true);
        assert_eq!(query.unwrap_or_default().as_deref(), Some("code=d"));
        assert_eq!(browser.join().unwrap(), ["404", "404", "404", "200"]);
        let stopped = at.callback(Duration::from_secs(10), "ok", || false);
        assert!(stopped.is_ok_and(|query| query.is_none()));
    }
}
