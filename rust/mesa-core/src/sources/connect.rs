//! `mesa sources connect` (sources/service.ts `connect` over connect.ts `connectSource`): a
//! loopback listener (callback-listener.ts `loopbackListener`, five minutes), the broker's
//! authorize page in the browser, the code it relays exchanged through the broker, the sites read
//! with the new token, the connection kept, and the source's row with its receipt.

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sources::connection;
use crate::sources::fetch::{Got, Sources, broker, broker_token};

const PAGE: &str = "<!doctype html><meta charset=\"utf-8\"><title>Mesa</title><p>Signed in. You can close this tab and return to Mesa.</p>";

/// The CLI's listener waits this long for the person's sign-in.
const WAIT: Duration = Duration::from_secs(5 * 60);

/// One request to the listener: the query of a `GET /callback`, answered with the page; any
/// other gets a 404.
fn take(mut stream: TcpStream) -> Option<String> {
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
    // shortcut: the path is matched as sent; a dot segment URL would resolve is a 404 here.
    if method == "GET" && path == "/callback" {
        let reply = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{PAGE}",
            PAGE.len()
        );
        let _ = stream.write_all(reply.as_bytes());
        return Some(query.to_owned());
    }
    let _ = stream
        .write_all(b"HTTP/1.1 404 Not Found\r\nconnection: close\r\ncontent-length: 0\r\n\r\n");
    None
}

/// The first `/callback`'s query; `Ok(None)` once the wait is over.
fn callback(listener: &TcpListener) -> Result<Option<String>, Failure> {
    let failed =
        |e: std::io::Error| Failure::internal(crate::shared::state::node_error(&e, "accept", ""));
    listener.set_nonblocking(true).map_err(failed)?;
    let until = Instant::now() + WAIT;
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(query) = take(stream) {
                    return Ok(Some(query));
                }
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                if Instant::now() >= until {
                    return Ok(None);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(failed(e)),
        }
    }
}

fn param(query: &str, name: &str) -> Option<String> {
    crate::shared::http::form_param(query, name)
}

/// `connectSource`: the sign-in, kept as the source's connection.
fn connect(src: &Sources, source: &str) -> Got<()> {
    if let Err(refused) = crate::profile::managed::rules::source(source) {
        return Some(Err(refused));
    }
    let label = connection::label(source);
    let usage = |m: String| Some(Err(Failure::new("usage", m)));
    let listened = TcpListener::bind("127.0.0.1:0").and_then(|l| Ok((l.local_addr()?.port(), l)));
    let (port, listener) = match listened {
        Ok(listened) => listened,
        Err(e) => {
            let message = crate::shared::state::node_error(&e, "listen", "127.0.0.1");
            return Some(Err(Failure::internal(message)));
        }
    };
    // INFALLIBLE: a ULID only needs /dev/urandom.
    let id = crate::receipts::write::ulid(crate::shared::state::now_ms()).expect("a ULID");
    let state = format!("{id}.{port}");
    let url = format!("{}/authorize/{source}?state={state}", broker());
    if let Err(f) = crate::sessions::input::browser_open::open_external(&url)? {
        return Some(Err(f));
    }
    let query = match callback(&listener) {
        Ok(query) => query,
        Err(failure) => return Some(Err(failure)),
    };
    let Some(query) = query else {
        let message = "the sign-in did not come back in time; try again";
        return Some(Err(Failure::new("timeout", message)));
    };
    drop(listener);
    if param(&query, "state").as_deref() != Some(state.as_str()) {
        return usage(format!(
            "the {label} sign-in came back for another request; try again"
        ));
    }
    if let Some(refused) = param(&query, "error").filter(|e| !e.is_empty()) {
        return usage(format!("{label} sign-in did not finish: {refused}"));
    }
    let Some(code) = param(&query, "code").filter(|c| !c.is_empty()) else {
        return usage(format!("{label} sign-in came back with no code; try again"));
    };
    let grant = json!({"grant_type": "authorization_code", "code": code});
    let Some((access, refresh, expires)) = crate::tickets::jira::got!(broker_token(source, &grant))
    else {
        return usage(format!("{label} refused the sign-in code; try again"));
    };
    if expires.is_some() && refresh.is_none() {
        let message = format!("{label} gave no refresh token; try again");
        return Some(Err(Failure::internal(message)));
    }
    let signed = Sources {
        profile: src.profile.clone(),
        root: src.root.clone(),
        token: Some(access.clone()),
    };
    let sites = crate::tickets::jira::got!(crate::sources::calls::sites(&signed, source));
    let mut kept = json!({"accessToken": access});
    if let Some(r) = refresh {
        kept["refreshToken"] = json!(r);
    }
    if let Some(e) = expires {
        kept["expiresAt"] = json!(e);
    }
    kept["sites"] = Value::Array(sites);
    kept["status"] = json!("connected");
    Some(connection::write(&src.profile, source, &kept)?.map_err(Failure::internal))
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let source = call.arg("source");
    if let Err(code) = crate::profile::config::loaded(call) {
        return Some(code);
    }
    let src = Sources::of(call)?;
    if let Err(f) = connect(&src, source)? {
        return Some(f.answer(json));
    }
    let row = match crate::profile::keyed::row(&src, source)? {
        Err(message) => return Some(crate::shared::keychain::failed(json, &message)),
        Ok(row) => row,
    };
    let mut outputs = json!({"source": source});
    if let Some(sites) = row["sites"].as_array() {
        let names: Vec<&Value> = sites.iter().map(|s| &s["name"]).collect();
        outputs["sites"] = json!(names);
    }
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "connection",
        summary: format!("Connected {}", row["label"].as_str().unwrap_or_default()),
        project: None,
        inputs: json!({"source": source}),
        outputs,
        ..Default::default()
    };
    let kept = crate::receipts::write::record(call, action)?;
    let cells = crate::profile::keyed::line(&row);
    let refs: Vec<&str> = cells.iter().map(String::as_str).collect();
    let text = crate::cli::columns::columns(&[refs]).join("\n");
    Some(crate::receipts::write::recorded(json, row, &text, kept))
}
