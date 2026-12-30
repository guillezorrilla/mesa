//! MCP over streamable HTTP: one session, one request, then the session ends.
use super::{Emit, Resolved, sse, wire};
use serde_json::{Value, json};
use std::io::Read;
use std::time::{Duration, Instant};

const VERSION: &str = "2025-06-18";
const METHODS: [&str; 7] = [
    "tools/list",
    "tools/call",
    "resources/list",
    "resources/templates/list",
    "resources/read",
    "prompts/list",
    "prompts/get",
];
const INVALID: &str = "Expected a JSON-RPC answer from an MCP server.";
/// Ends the event stream once the answer is in. Never shown.
const ANSWERED: &str = "answered";

/// The answer to request `id`, and the session the server opened.
fn post(
    request: &mut Resolved<'_>,
    deadline: Instant,
    message: &Value,
    emit: &mut Emit<'_>,
) -> Result<(Option<Value>, Option<String>), String> {
    request.body = message.to_string();
    let id = message.get("id").cloned();
    let left = deadline.saturating_duration_since(Instant::now());
    if left < Duration::from_millis(1) {
        return Err("Request timed out.".into());
    }
    let mut answer = None;
    let mut session = None;
    wire::exchange(request, left.as_millis() as u64, |reader| {
        let mut reply = wire::reply(reader)?;
        session = reply
            .headers
            .iter()
            .find(|(key, _)| key == "mcp-session-id")
            .map(|(_, value)| value.clone());
        let Some(id) = &id else {
            return Ok(sse::End::Complete);
        };
        if reply.status != 200 {
            return Err(format!("HTTP {} from the MCP server.", reply.status));
        }
        let mut take = |text: &str| -> Result<bool, String> {
            let message: Value = serde_json::from_str(text).map_err(|_| INVALID)?;
            if message.get("id") == Some(id) && message.get("method").is_none() {
                answer = Some(message);
                return Ok(true);
            }
            if message["method"].is_string() {
                emit(
                    json!({"type":"mcp","method":message["method"],"result":message["params"],"notice":true}),
                )?;
            }
            Ok(false)
        };
        if reply.mime.eq_ignore_ascii_case("text/event-stream") {
            let read = sse::read(&mut reply.body, "", "", None, &mut |event| {
                if take(event["data"].as_str().unwrap_or_default())? {
                    return Err(ANSWERED.into());
                }
                Ok(())
            });
            return match read {
                Err(reason) if reason == ANSWERED => Ok(sse::End::Complete),
                Err(reason) => Err(reason),
                Ok(_) => Err("The event stream ended before the answer.".into()),
            };
        }
        let mut text = String::new();
        reply
            .body
            .read_to_string(&mut text)
            .map_err(|_| "Expected UTF-8 response text.")?;
        if reply.body.limit() == 0 {
            return Err("Response exceeded 4 MiB.".into());
        }
        if !take(&text)? {
            return Err(INVALID.into());
        }
        Ok(sse::End::Eof)
    })?;
    Ok((answer, session))
}

fn show(method: &str, answer: Option<Value>, emit: &mut Emit<'_>) -> Result<bool, String> {
    let answer = answer.ok_or(INVALID)?;
    let failed = !answer["error"].is_null();
    if !failed && !answer["result"].is_object() {
        return Err(INVALID.into());
    }
    emit(json!({
        "type":"mcp", "method":method,
        "result": if failed { &answer["error"] } else { &answer["result"] },
        "failed": failed || answer["result"]["isError"] == true,
    }))?;
    Ok(!failed)
}

pub(super) fn validate(method: &str) -> Result<(), String> {
    if METHODS.contains(&method) {
        return Ok(());
    }
    Err(format!("Choose an MCP method: {}.", METHODS.join(", ")))
}

pub(super) fn send(
    mut request: Resolved<'_>,
    timeout: u64,
    method: &str,
    emit: &mut Emit<'_>,
) -> Result<(), String> {
    let params = match request.body.trim() {
        "" => json!({}),
        text => serde_json::from_str(text)
            .ok()
            .filter(Value::is_object)
            .ok_or("Enter a JSON object for the MCP parameters.")?,
    };
    let mut count = 0;
    let emit = &mut |mut event: Value| {
        count += 1;
        event["sequence"] = json!(count);
        emit(event)
    };
    let deadline = Instant::now() + Duration::from_millis(timeout);
    let hello = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
        "protocolVersion":VERSION, "capabilities":{},
        "clientInfo":{"name":"mesa","version":env!("CARGO_PKG_VERSION")}}});
    let (answer, session) = post(&mut request, deadline, &hello, emit)?;
    let agreed = answer
        .as_ref()
        .and_then(|a| a["result"]["protocolVersion"].as_str())
        .unwrap_or(VERSION)
        .to_owned();
    if !show("initialize", answer, emit)? {
        return Err("The MCP server refused to start a session.".into());
    }
    request.header("MCP-Protocol-Version", &agreed)?;
    if let Some(session) = &session {
        request.header("Mcp-Session-Id", session)?;
    }
    let result = (|| {
        let ready = json!({"jsonrpc":"2.0","method":"notifications/initialized"});
        post(&mut request, deadline, &ready, emit)?;
        let ask = json!({"jsonrpc":"2.0","id":2,"method":method,"params":params});
        let (answer, _) = post(&mut request, deadline, &ask, emit)?;
        show(method, answer, emit)
    })();
    if session.is_some() {
        // A server may refuse this. The session then ends by its own rules.
        request.method = "DELETE";
        request.body.clear();
        let _ = wire::exchange(&request, 2_000, |reader| {
            wire::reply(reader).map(|_| sse::End::Complete)
        });
    }
    result.map(|_| ())
}
