//! MCP over streamable HTTP or stdio: one session, one request, then the session ends.
mod listed;
mod stdio;

use super::{Emit, Resolved, sse, wire};
pub(crate) use listed::listed_tools;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::Read;
use std::time::{Duration, Instant};
use stdio::Server;
pub(super) use stdio::words;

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

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    method: String,
    /// The toolset: the only tools this request may list or call. Empty allows all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tools: Vec<String>,
}

/// Whether `text` is the answer to `id`. A notice on the way is shown.
fn accept(
    text: &str,
    id: &Value,
    answer: &mut Option<Value>,
    emit: &mut Emit<'_>,
) -> Result<bool, String> {
    let message: Value = serde_json::from_str(text).map_err(|_| INVALID)?;
    if message.get("id") == Some(id) && message.get("method").is_none() {
        *answer = Some(message);
        return Ok(true);
    }
    if message["method"].is_string() {
        emit(
            json!({"type":"mcp","method":message["method"],"result":message["params"],"notice":true}),
        )?;
    }
    Ok(false)
}

/// The answer to request `id`, and the session the server opened.
fn post(
    request: &mut Resolved<'_>,
    server: Option<&mut Server>,
    deadline: Instant,
    message: &Value,
    emit: &mut Emit<'_>,
) -> Result<(Option<Value>, Option<String>), String> {
    if let Some(server) = server {
        server.write(message)?;
        let mut answer = None;
        if let Some(id) = message.get("id") {
            server.read(deadline, |line| accept(line, id, &mut answer, emit))?;
        }
        return Ok((answer, None));
    }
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
        let mut take = |text: &str| accept(text, id, &mut answer, emit);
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

impl Config {
    pub(super) fn validate(&self) -> Result<(), String> {
        if METHODS.contains(&self.method.as_str()) {
            return Ok(());
        }
        Err(format!("Choose an MCP method: {}.", METHODS.join(", ")))
    }

    /// Keep the toolset's tools of a listing, and name those the server lacks. One page of several
    /// cannot say what is missing.
    fn chosen(&self, answer: &mut Option<Value>, first: bool) -> Vec<&str> {
        let whole = first
            && answer
                .as_ref()
                .is_some_and(|a| a["result"]["nextCursor"].is_null());
        let Some(listed) = answer
            .as_mut()
            .and_then(|a| a["result"]["tools"].as_array_mut())
        else {
            return vec![];
        };
        let missing = self.tools.iter().map(String::as_str);
        let missing = missing
            .filter(|name| whole && !listed.iter().any(|tool| tool["name"] == **name))
            .collect();
        listed.retain(|tool| self.tools.iter().any(|name| tool["name"] == **name));
        missing
    }
}

#[test]
fn a_page_of_tools_does_not_say_what_is_missing() {
    let config = Config {
        method: "tools/list".into(),
        tools: vec!["dock".into(), "sink".into()],
    };
    let page = |more: Value| Some(json!({"result":{"tools":[{"name":"dock"}],"nextCursor":more}}));
    assert_eq!(config.chosen(&mut page(Value::Null), true), ["sink"]);
    assert!(config.chosen(&mut page(json!("2")), true).is_empty());
    assert!(config.chosen(&mut page(Value::Null), false).is_empty());
}

pub(super) fn send(
    mut request: Resolved<'_>,
    command: Option<&[String]>,
    timeout: u64,
    config: &Config,
    emit: &mut Emit<'_>,
) -> Result<(), String> {
    let method = config.method.as_str();
    let params = match request.body.trim() {
        "" => json!({}),
        text => serde_json::from_str(text)
            .ok()
            .filter(Value::is_object)
            .ok_or("Enter a JSON object for the MCP parameters.")?,
    };
    if method == "tools/call"
        && !config.tools.is_empty()
        && !config.tools.iter().any(|name| params["name"] == **name)
    {
        return Err("This tool is not in the request's toolset. Nothing was sent.".into());
    }
    let mut server = command
        .map(|words| Server::start(words, &request))
        .transpose()?;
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
    let (answer, session) = post(&mut request, server.as_mut(), deadline, &hello, emit)?;
    let agreed = answer
        .as_ref()
        .and_then(|a| a["result"]["protocolVersion"].as_str())
        .unwrap_or(VERSION)
        .to_owned();
    if !show("initialize", answer, emit)? {
        return Err("The MCP server refused to start a session.".into());
    }
    if server.is_none() {
        request.header("MCP-Protocol-Version", &agreed)?;
    }
    if let Some(session) = &session {
        request.header("Mcp-Session-Id", session)?;
    }
    let result = (|| {
        let ready = json!({"jsonrpc":"2.0","method":"notifications/initialized"});
        post(&mut request, server.as_mut(), deadline, &ready, emit)?;
        let first = params["cursor"].is_null();
        let ask = json!({"jsonrpc":"2.0","id":2,"method":method,"params":params});
        let (mut answer, _) = post(&mut request, server.as_mut(), deadline, &ask, emit)?;
        let missing = if method == "tools/list" && !config.tools.is_empty() {
            config.chosen(&mut answer, first)
        } else {
            vec![]
        };
        show(method, answer, emit)?;
        if !missing.is_empty() {
            return Err(format!(
                "The server does not offer these tools of the toolset: {}.",
                missing.join(", ")
            ));
        }
        Ok(())
    })();
    if session.is_some() {
        // A server may refuse this. The session then ends by its own rules.
        request.method = "DELETE";
        request.body.clear();
        let _ = wire::exchange(&request, 2_000, |reader| {
            wire::reply(reader).map(|_| sse::End::Complete)
        });
    }
    result
}
