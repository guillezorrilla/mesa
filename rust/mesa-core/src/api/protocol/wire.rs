//! No proxies or redirects. The follow owns curl in its process group.
use super::{Client, Emit, Resolved, graphql, soap, sse};
use crate::api::transport::TLS;
use crate::shared::{net::http, process};
use serde_json::json;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{ChildStdout, Command, Stdio};

const LIMIT: u64 = 4 << 20;
const FAILED: &str = "Request failed. Check the peer and the request timeout.";

pub(super) fn send(
    request: Resolved<'_>,
    timeout: u64,
    client: &Client,
    emit: &mut Emit<'_>,
) -> Result<(), String> {
    exchange(&request, timeout, |reader| inspect(reader, client, emit))
}

/// One curl, stopped as soon as `read` has what it needs.
pub(super) fn exchange(
    request: &Resolved<'_>,
    timeout: u64,
    read: impl FnOnce(BufReader<ChildStdout>) -> Result<sse::End, String>,
) -> Result<(), String> {
    let mut curl = Command::new(process::program(http::CURL))
        .env_clear()
        .args(["-q", "--no-buffer", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Could not start curl.")?;
    let run = || {
        curl.stdin
            .take()
            .ok_or(FAILED)?
            .write_all(request.curl_input(timeout).as_bytes())
            .map_err(|_| FAILED)?;
        read(BufReader::new(curl.stdout.take().ok_or(FAILED)?))
    };
    let result = run();
    // Without an answer curl is ending by itself, and its status says why.
    let unanswered = matches!(&result, Err(reason) if reason == FAILED);
    if !unanswered && !matches!(result, Ok(sse::End::Eof)) {
        let _ = curl.kill();
    }
    let status = curl.wait().map_err(|_| FAILED)?;
    if unanswered || matches!(result?, sse::End::Eof) && !status.success() {
        return Err(match status.code() {
            Some(28) => "Request timed out.",
            Some(35 | 51 | 58 | 60 | 77) => TLS,
            _ => FAILED,
        }
        .into());
    }
    Ok(())
}

pub(super) struct Reply<R> {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub mime: String,
    /// At most one byte over the limit, so a reader can tell a cut body from a whole one.
    pub body: std::io::Take<R>,
}

pub(super) fn reply<R: BufRead>(reader: R) -> Result<Reply<R>, String> {
    let mut head = reader.take(128 << 10);
    let (status, headers) = loop {
        let mut bytes = vec![];
        loop {
            if head.read_until(b'\n', &mut bytes).map_err(|_| FAILED)? == 0 {
                if bytes.is_empty() && head.limit() == 128 << 10 {
                    return Err(FAILED.into());
                }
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
        .trim()
        .to_owned();
    Ok(Reply {
        status,
        headers,
        mime,
        body: head.into_inner().take(LIMIT + 1),
    })
}

fn inspect(reader: impl BufRead, client: &Client, emit: &mut Emit<'_>) -> Result<sse::End, String> {
    let Reply {
        status,
        mime,
        mut body,
        ..
    } = reply(reader)?;
    emit(json!({"type":"status","status":status,"contentType":mime}))?;
    let end = if matches!(
        client,
        Client::GraphQL {
            stream: Some(true),
            ..
        }
    ) {
        if status != 200 || !mime.eq_ignore_ascii_case("text/event-stream") {
            return Err(format!("HTTP {status}. Expected a GraphQL event stream."));
        }
        let end = sse::read(&mut body, "", "", Some("complete"), &mut |event| {
            if event["name"] == "next" {
                let mut result = graphql::response(event["data"].as_str().unwrap_or_default())?;
                result["sequence"] = event["sequence"].clone();
                emit(result)
            } else {
                Err("Expected a GraphQL next or complete event.".into())
            }
        })?;
        if matches!(end, sse::End::Eof) && body.limit() != 0 {
            return Err("GraphQL stream ended before the complete event.".into());
        }
        end
    } else if let Client::Sse {
        event_name,
        last_event_id,
    } = client
    {
        if status != 200 || !mime.eq_ignore_ascii_case("text/event-stream") {
            return Err(format!(
                "HTTP {status}. Expected a 200 text/event-stream response."
            ));
        }
        sse::read(&mut body, event_name, last_event_id, None, emit)?
    } else {
        let mut text = String::new();
        body.read_to_string(&mut text)
            .map_err(|_| "Expected UTF-8 response text.")?;
        let event = match client {
            Client::GraphQL { .. } => graphql::response(&text)?,
            Client::Soap { version, .. } => {
                json!({"type":"soap","fault":soap::fault(&text, *version)?,"xml":text})
            }
            _ => unreachable!(),
        };
        emit(event)?;
        sse::End::Eof
    };
    if body.limit() == 0 {
        return Err("Response exceeded 4 MiB.".into());
    }
    Ok(end)
}
