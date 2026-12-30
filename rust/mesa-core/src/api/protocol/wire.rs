//! No proxies, name lookups or redirects. The follow owns curl in its process group.
use super::{Client, Emit, Resolved, graphql, soap, sse};
use crate::shared::{net::http, process};
use serde_json::json;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use url::Host;

const LIMIT: u64 = 4 << 20;
const FAILED: &str = "Local request failed. Check the peer and request timeout.";

pub(super) fn send(
    request: Resolved<'_>,
    timeout: u64,
    client: &Client,
    emit: &mut Emit<'_>,
) -> Result<(), String> {
    match request.url.host() {
        Some(Host::Ipv4(ip)) if ip.is_loopback() => (),
        Some(Host::Ipv6(ip)) if ip.is_loopback() => (),
        _ => return Err("Use a loopback IP address such as 127.0.0.1 or [::1].".into()),
    }
    if request.body.len() > 1 << 20 {
        return Err("Use a request up to 1 MiB.".into());
    }
    crate::profile::managed::current().map_err(|_| "Check the managed configuration.")?;
    let mut curl = Command::new(process::program(http::CURL))
        .env_clear()
        .args(["-q", "--no-buffer", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Could not start curl.")?;
    let mut read = || {
        curl.stdin
            .take()
            .ok_or(FAILED)?
            .write_all(request.curl_input(timeout).as_bytes())
            .map_err(|_| FAILED)?;
        inspect(
            BufReader::new(curl.stdout.take().ok_or(FAILED)?),
            client,
            emit,
        )
    };
    let result = read();
    if result.is_err() {
        let _ = curl.kill();
    }
    let status = curl.wait().map_err(|_| FAILED)?;
    result?;
    if !status.success() {
        return Err(FAILED.into());
    }
    Ok(())
}

fn inspect(reader: impl BufRead, client: &Client, emit: &mut Emit<'_>) -> Result<(), String> {
    let mut head = reader.take(128 << 10);
    let (status, headers) = loop {
        let mut bytes = vec![];
        loop {
            if head.read_until(b'\n', &mut bytes).map_err(|_| FAILED)? == 0 {
                return Err("Missing or oversized response headers.".into());
            }
            if bytes.ends_with(b"\r\n\r\n") {
                break;
            }
        }
        let (code, fields) = http::head_of(&String::from_utf8_lossy(&bytes)).ok_or(FAILED)?;
        if code >= 200 {
            break (code, fields);
        }
    };
    let mime = headers
        .iter()
        .find(|(k, _)| k == "content-type")
        .and_then(|(_, v)| v.split(';').next())
        .unwrap_or_default()
        .trim();
    emit(json!({"type":"status","status":status,"contentType":mime}))?;
    let mut body = head.into_inner().take(LIMIT + 1);
    if let Client::Sse {
        event_name,
        last_event_id,
    } = client
    {
        if status != 200 || !mime.eq_ignore_ascii_case("text/event-stream") {
            return Err(format!(
                "HTTP {status}. Expected a 200 text/event-stream response."
            ));
        }
        sse::read(&mut body, event_name, last_event_id, emit)?;
    } else {
        let mut text = String::new();
        body.read_to_string(&mut text)
            .map_err(|_| "Expected UTF-8 response text.")?;
        let event = match client {
            Client::GraphQL { .. } => graphql::response(&text)?,
            Client::Soap { .. } => json!({"type":"soap","fault":soap::fault(&text)?,"xml":text}),
            _ => unreachable!(),
        };
        emit(event)?;
    }
    if body.limit() == 0 {
        return Err("Response exceeded 4 MiB.".into());
    }
    Ok(())
}
