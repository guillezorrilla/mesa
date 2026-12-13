//! A Structured session's host (ADR-0029) as its clients reach it: one request line on the unix
//! socket `hosts/<id>.sock`, one reply line back (sessions/host/socket.ts).

use std::io::Read;
use std::path::Path;

use serde_json::{Value, json};

/// socket.ts `askHost`: none when no host listens (nothing was sent), else its reply, or why it
/// gave none (`unsure`: the request went out).
pub fn ask(path: &Path, request: &str) -> Option<Value> {
    use std::io::Write;
    use std::time::{Duration, Instant};
    const WAIT: Duration = Duration::from_millis(5000);
    let mut socket = std::os::unix::net::UnixStream::connect(path).ok()?;
    let lost = |error: &str| Some(json!({"ok": false, "error": error, "unsure": true}));
    if socket.set_read_timeout(Some(WAIT)).is_err()
        || socket.write_all(format!("{request}\n").as_bytes()).is_err()
    {
        return lost("the host connection broke");
    }
    let mut got: Vec<u8> = Vec::new();
    let mut last = Instant::now();
    let mut chunk = [0u8; 4096];
    loop {
        match socket.read(&mut chunk) {
            Ok(0) => {
                // Closed with no line: the idle timer still runs out.
                std::thread::sleep(WAIT.saturating_sub(last.elapsed()));
                return lost("the host did not answer");
            }
            Ok(n) => {
                last = Instant::now();
                got.extend_from_slice(&chunk[..n]);
                if let Some(end) = got.iter().position(|b| *b == b'\n') {
                    let line = String::from_utf8_lossy(&got[..end]).into_owned();
                    return Some(match crate::js_json::parse(&line) {
                        Some(Some(reply)) => reply,
                        _ => {
                            json!({"ok": false, "error": "the host replied with something other than JSON"})
                        }
                    });
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                return lost("the host did not answer");
            }
            Err(_) => return lost("the host connection broke"),
        }
    }
}

/// A template literal's `${value}` of a JSON value.
pub fn js_string(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(_) => crate::js_json::compact(v),
        Value::Array(items) => items
            .iter()
            .map(|i| {
                if i.is_null() {
                    String::new()
                } else {
                    js_string(i)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn asks_a_host_as_core_does() {
        use std::io::{BufRead, Write};
        let path = Path::new("target/ask-host-test.sock");
        let _ = fs::remove_file(path);
        let listener = std::os::unix::net::UnixListener::bind(path).unwrap();
        let host = std::thread::spawn(move || {
            for reply in ["{\"ok\":true}\n", "nope\n"] {
                let (stream, _) = listener.accept().unwrap();
                let mut line = String::new();
                std::io::BufReader::new(&stream)
                    .read_line(&mut line)
                    .unwrap();
                assert_eq!(line, "{\"type\":\"interrupt\"}\n");
                (&stream).write_all(reply.as_bytes()).unwrap();
            }
        });
        let asked = || ask(path, "{\"type\":\"interrupt\"}").unwrap();
        assert_eq!(asked(), json!({"ok": true}));
        assert_eq!(
            asked()["error"],
            "the host replied with something other than JSON"
        );
        host.join().unwrap();
        let _ = fs::remove_file(path);
        assert_eq!(ask(Path::new("target/no-host.sock"), "{}"), None);
    }
}
