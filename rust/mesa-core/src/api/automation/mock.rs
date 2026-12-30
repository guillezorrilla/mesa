//! A fresh, loopback-only mock for a run. No stored request or credentials enter the transport.
use crate::api::{Check, Request, Settings, transport};
use crate::shared::net::loopback;
use serde::{Deserialize, Serialize};
use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

// Only these typed fields survive the example, even for nested or unfamiliar credentials.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Example {
    pub ok: bool,
    #[serde(default)]
    pub fail_first: u8,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
pub(super) enum Route {
    #[serde(rename = "/health")]
    Health,
    #[serde(rename = "/missing")]
    Missing,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Attempt {
    status: Option<u16>,
    ok: Option<bool>,
    pub passed: bool,
}

impl Attempt {
    pub fn unmatched(&self) -> bool {
        self.status == Some(404)
    }
}

fn answer(mut stream: TcpStream, port: u16, ok: bool) -> std::io::Result<()> {
    let limit = Duration::from_millis(200);
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(limit))?;
    stream.set_write_timeout(Some(limit))?;
    let started = Instant::now();
    let mut bytes = [0; 8192];
    let mut used = 0;
    while started.elapsed() < limit && used < bytes.len() {
        let n = stream.read(&mut bytes[used..])?;
        if n == 0 {
            break;
        }
        used += n;
        let Some(end) = bytes[..used].windows(4).position(|w| w == b"\r\n\r\n") else {
            continue;
        };
        let head = String::from_utf8_lossy(&bytes[..end]);
        let mut lines = head.lines();
        let matched = lines.next() == Some("GET /health HTTP/1.1")
            && lines.filter_map(|l| l.split_once(':')).any(|(k, v)| {
                k.eq_ignore_ascii_case("host") && v.trim() == format!("127.0.0.1:{port}")
            });
        let (status, body) = match (matched, ok) {
            (false, _) => ("404 Not Found", "{}"),
            (true, false) => ("503 Service Unavailable", r#"{"ok":false}"#),
            (true, true) => ("200 OK", r#"{"ok":true}"#),
        };
        return write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
    }
    Ok(())
}

fn probe(route: Route, ok: bool) -> Option<Attempt> {
    let local = loopback::listen(0).ok()?;
    let port = local.port;
    let listener = local.into_listener();
    listener.set_nonblocking(true).ok()?;
    let path = match route {
        Route::Health => "/health",
        Route::Missing => "/missing",
    };
    let request = Request {
        id: "local".into(),
        name: "Health".into(),
        folder: String::new(),
        description: String::new(),
        method: "GET".into(),
        url: format!("http://127.0.0.1:{port}{path}"),
        auth: None,
        requires_script: false,
        runner_hooks: Default::default(),
        params: vec![],
        body_draft: None,
        headers: vec![],
        body: String::new(),
        settings: Settings {
            timeout_ms: 1000,
            http_version: "HTTP/1.1".into(),
            ..Settings::default()
        },
        checks: vec![Check::Status(200), Check::JsonPointer("/ok".into())],
    };
    let client = std::thread::Builder::new()
        .spawn(move || transport::send_until(&request, &[], &|| false))
        .ok()?;
    while !client.is_finished() {
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = answer(stream, port, ok);
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(3))
            }
            Err(_) => break,
        }
    }
    let reply = client.join().ok()?.ok()?;
    let ok = serde_json::from_str::<serde_json::Value>(&reply.body)
        .ok()?
        .get("ok")
        .and_then(|v| v.as_bool());
    Some(Attempt {
        status: Some(reply.status),
        ok,
        passed: ok == Some(true) && reply.outcomes.iter().all(|c| c.passed),
    })
}

pub(super) fn run(route: Route, example: Example, retries: u8) -> Vec<Attempt> {
    let mut attempts = Vec::new();
    for n in 0..=retries {
        let attempt = probe(route, example.ok && n >= example.fail_first).unwrap_or(Attempt {
            status: None,
            ok: None,
            passed: false,
        });
        let stop = attempt.passed || attempt.unmatched();
        attempts.push(attempt);
        if stop {
            break;
        }
    }
    attempts
}
