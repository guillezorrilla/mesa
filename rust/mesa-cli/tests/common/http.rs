//! A server on this Mac that answers each request by a function, for the stores the share cases ask.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

use super::Live;

pub struct Request {
    /// `GET /shares/<id> HTTP/1.1`
    pub line: String,
    /// By name in lower case.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// A status, header lines each ending in `\r\n`, and a body.
pub type Answer = (u16, String, Vec<u8>);

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        let found = self.headers.iter().find(|(known, _)| known == name)?;
        Some(&found.1)
    }

    pub fn read(stream: &TcpStream) -> Option<Request> {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let mut request = Request {
            line: line.trim_end().to_owned(),
            headers: Vec::new(),
            body: Vec::new(),
        };
        loop {
            let mut header = String::new();
            reader.read_line(&mut header).ok()?;
            let Some((name, value)) = header.trim_end().split_once(": ") else {
                break;
            };
            request
                .headers
                .push((name.to_lowercase(), value.to_owned()));
        }
        let length = request.header("content-length").map_or(Ok(0), str::parse);
        request.body = vec![0; length.ok()?];
        reader.read_exact(&mut request.body).ok()?;
        Some(request)
    }
}

/// The address of a server that `live`'s curl may ask. A request `answer` has none for is hung up on.
pub fn serve(live: &Live, answer: impl Fn(Request) -> Option<Answer> + Send + 'static) -> String {
    live.local_network();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in server.incoming().flatten() {
            let Some((status, headers, body)) = Request::read(&stream).and_then(&answer) else {
                continue;
            };
            let length = body.len();
            let head = format!(
                "HTTP/1.1 {status} Said\r\n{headers}Content-Length: {length}\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    base
}

/// API exchange cases may contact only their loopback peer. Simulate curl without TLS 1.3.
pub fn exchange_curl(live: &Live) {
    live.tool(
        "curl",
        r#"[ "$*" = "-q -K -" ] || exit 97
input=$(cat)
case "$input" in
  *'tlsv1.3'*) exit 4 ;;
  *'url = "http://127.0.0.1:'*) ;;
  *) exit 98 ;;
esac
exec /usr/bin/curl -q --noproxy '*' -K - <<CONFIG
$input
CONFIG"#,
    );
}
