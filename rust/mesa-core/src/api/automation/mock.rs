//! A fresh, loopback-only mock for a run. No stored request or credentials enter the transport.
use super::steps::Reply;
use super::wire::{self, Input};
use crate::agents::ask::Named;
use crate::api::{Check, Request, Response, Settings, transport};
use crate::shared::net::loopback;
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::io::ErrorKind;
use std::net::TcpStream;
use std::time::Duration;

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
    #[serde(rename = "/ready")]
    Ready,
    #[serde(rename = "/missing")]
    Missing,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Attempt {
    pub status: Option<u16>,
    pub ok: Option<bool>,
    pub passed: bool,
}

impl Attempt {
    pub fn unmatched(&self) -> bool {
        self.status == Some(404)
    }
}

#[derive(Clone, Copy)]
pub(super) enum Exchange {
    Check {
        route: Route,
        endpoint: Endpoint,
        ok: bool,
    },
    Verify(bool),
}

#[derive(Clone, Copy, Deserialize, Serialize)]
pub(super) enum Endpoint {
    #[serde(rename = "/health")]
    Health,
    #[serde(rename = "/ready")]
    Ready,
}

fn answer(mut stream: TcpStream, port: u16, exchange: Exchange) {
    let path = match exchange {
        Exchange::Check {
            endpoint: Endpoint::Health,
            ..
        } => "/health",
        Exchange::Check {
            endpoint: Endpoint::Ready,
            ..
        } => "/ready",
        Exchange::Verify(_) => "/verify",
    };
    let (status, body) = match (exchange, wire::receive(&mut stream, port, path)) {
        (Exchange::Check { ok: true, .. }, Some(Input::Get))
        | (Exchange::Verify(_), Some(Input::Post(true))) => ("200 OK", r#"{"ok":true}"#),
        (Exchange::Check { ok: false, .. }, Some(Input::Get)) => {
            ("503 Service Unavailable", r#"{"ok":false}"#)
        }
        (Exchange::Verify(_), Some(Input::Post(false))) => {
            ("422 Unprocessable Entity", r#"{"ok":false}"#)
        }
        _ => ("404 Not Found", "{}"),
    };
    wire::reply(stream, status, body);
}

/// One request to a mock that lives only for it.
fn deliver(
    method: &str,
    path: &str,
    body: String,
    checks: Vec<Check>,
    running: Option<&Named>,
    answer: impl Fn(TcpStream, u16),
) -> Option<Response> {
    let local = loopback::listen(0).ok()?;
    let port = local.port;
    let listener = local.into_listener();
    listener.set_nonblocking(true).ok()?;
    let request = Request {
        client: None,
        postman_id: None,
        id: "local".into(),
        name: "Health".into(),
        folder: String::new(),
        description: String::new(),
        method: method.into(),
        url: format!("http://127.0.0.1:{port}{path}"),
        auth: None,
        requires_script: false,
        runner_hooks: Default::default(),
        params: vec![],
        examples: vec![],
        body_draft: None,
        headers: vec![],
        body,
        settings: Settings {
            timeout_ms: 1000,
            http_version: "HTTP/1.1".into(),
            ..Settings::default()
        },
        checks,
    };
    std::thread::scope(|scope| {
        let client = std::thread::Builder::new()
            .spawn_scoped(scope, move || {
                transport::send_until(&request, &[], &|| running.is_some_and(Named::cancelled))
            })
            .ok()?;
        while !client.is_finished() {
            match listener.accept() {
                Ok((stream, _)) => answer(stream, port),
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(3))
                }
                Err(_) => break,
            }
        }
        client.join().ok()?.ok()
    })
}

fn probe(exchange: Exchange, running: Option<&Named>) -> Option<Attempt> {
    let (method, path, body) = match exchange {
        Exchange::Check { route, .. } => (
            "GET",
            match route {
                Route::Health => "/health",
                Route::Ready => "/ready",
                Route::Missing => "/missing",
            },
            String::new(),
        ),
        Exchange::Verify(ok) => ("POST", "/verify", serde_json::json!({"ok":ok}).to_string()),
    };
    let checks = vec![Check::Status(200), Check::JsonPointer("/ok".into())];
    let reply = deliver(method, path, body, checks, running, |stream, port| {
        answer(stream, port, exchange)
    })?;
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

/// The status, whether no example matched, and the body.
pub(super) fn play(
    method: &str,
    path: &str,
    body: String,
    examples: &[Reply],
    running: Option<&Named>,
) -> Option<(u16, bool, String)> {
    let unmatched = Cell::new(false);
    let reply = deliver(method, path, body, vec![], running, |mut stream, port| {
        let found = wire::message(&mut stream, port)
            .and_then(|(line, _)| examples.iter().find(|e| e.serves(&line)));
        unmatched.set(found.is_none());
        match found {
            Some(e) => wire::reply(stream, &format!("{} Mock", e.status), &e.body.to_string()),
            None => wire::reply(stream, "404 Not Found", "{}"),
        }
    })?;
    Some((reply.status, unmatched.get(), reply.body))
}

pub(super) fn send(exchange: Exchange, running: Option<&Named>) -> Attempt {
    probe(exchange, running).unwrap_or(Attempt {
        status: None,
        ok: None,
        passed: false,
    })
}
