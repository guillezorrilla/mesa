//! vault/mount/mcp-server.ts `serveMcp`: a Model Context Protocol server on stdio, newline-delimited
//! JSON-RPC 2.0, one request answered at a time and in order. Lines are read on while a request
//! runs, so a `notifications/cancelled` for it (or one still queued) leaves it unanswered. The vault
//! server (vault/mcp/mod.rs) and the decisions server (decisions/mcp.rs) serve their tools through it.

use std::collections::{HashSet, VecDeque};
use std::io::{BufRead, Write};
use std::process::ExitCode;
use std::sync::mpsc;

use serde_json::{Map, Value, json};

use crate::shared::formats::js_json::compact;

/// The protocol versions it speaks, newest first: a client asking for another gets the newest.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// What a server serves, asked again on every request. `None` from either: a request that could
/// not be answered, an internal error as serveMcp replies to a handler that throws.
pub struct Handlers<'a> {
    /// `tools/list`'s tools.
    pub tools: &'a dyn Fn() -> Option<Value>,
    /// A `tools/call` of a tool by name with its arguments: its result, `Some(None)` when there is
    /// no tool of that name.
    pub call: &'a dyn Fn(&str, &Value) -> Option<Option<Value>>,
}

/// `toolText`: a tool's text answer, or with `is_error` its error.
pub fn tool_text(text: &str, is_error: bool) -> Value {
    json!({"content": [{"type": "text", "text": text}], "isError": is_error})
}

/// `--tools`: the tool definitions, each name and description a line.
pub fn say_tools(json: bool, tools: &Value) -> Option<ExitCode> {
    let rows: Vec<Vec<&str>> = tools
        .as_array()?
        .iter()
        .map(|t| {
            vec![
                t["name"].as_str().unwrap_or_default(),
                t["description"].as_str().unwrap_or_default(),
            ]
        })
        .collect();
    let text = crate::cli::columns::columns(&rows).join("\n");
    Some(crate::cli::output::say_data(
        json,
        &json!({"tools": tools}),
        &text,
    ))
}

fn rpc_error(code: i64, message: &str) -> Value {
    json!({"error": {"code": code, "message": message}})
}

/// One request's reply body (`answer` in mcp-server.ts); `None` when a handler could not answer.
fn answer(
    name: &str,
    version: &str,
    method: &str,
    params: &Map<String, Value>,
    handlers: &Handlers,
) -> Option<Value> {
    Some(match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str);
            let protocol = VERSIONS
                .iter()
                .find(|v| Some(**v) == asked)
                .unwrap_or(&VERSIONS[0]);
            json!({"result": {"protocolVersion": protocol, "capabilities": {"tools": {}}, "serverInfo": {"name": name, "version": version}}})
        }
        "ping" => json!({"result": {}}),
        "tools/list" => json!({"result": {"tools": (handlers.tools)()?}}),
        "tools/call" => {
            let Some(tool) = params.get("name").and_then(Value::as_str) else {
                return Some(rpc_error(-32602, "tools/call needs a name"));
            };
            // params.arguments ?? {}.
            let args = match params.get("arguments") {
                None | Some(Value::Null) => json!({}),
                Some(a) => a.clone(),
            };
            match (handlers.call)(tool, &args)? {
                Some(result) => json!({"result": result}),
                None => rpc_error(-32602, &format!("Unknown tool: {tool}")),
            }
        }
        _ => rpc_error(-32601, &format!("Method not found: {method}")),
    })
}

/// A line read: a request to answer (its id, or null for a reply-only error, and the line), a
/// cancellation, or nothing to do.
enum Line {
    Reply(Value, Result<(String, Map<String, Value>, String), Value>),
    Cancel(Value),
    Skip,
}

fn read(line: &str) -> Line {
    if crate::shared::formats::schema::js_trim(line).is_empty() {
        return Line::Skip;
    }
    let Some(Some(message)) = crate::shared::formats::js_json::parse(line) else {
        return Line::Reply(Value::Null, Err(rpc_error(-32700, "Parse error")));
    };
    let invalid = || Line::Reply(Value::Null, Err(rpc_error(-32600, "Invalid request")));
    let Value::Object(m) = message else {
        return invalid();
    };
    let Some(method) = m.get("method").and_then(Value::as_str) else {
        return invalid();
    };
    if m.get("jsonrpc") != Some(&json!("2.0")) {
        return invalid();
    }
    if let Some(id) = m.get("id")
        && !id.is_string()
        && !id.is_number()
    {
        return invalid();
    }
    let params = m
        .get("params")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    match m.get("id") {
        None if method == "notifications/cancelled" => match params.get("requestId") {
            Some(id @ (Value::String(_) | Value::Number(_))) => Line::Cancel(id.clone()),
            _ => Line::Skip,
        },
        None => Line::Skip,
        Some(id) => Line::Reply(
            crate::shared::formats::js_json::normalize(id),
            Ok((method.to_owned(), params, line.to_owned())),
        ),
    }
}

/// `serveMcp` as server `name`: each line answered in order until stdin ends.
pub fn serve(name: &str, handlers: &Handlers) {
    let version = crate::cli::table::table().version.clone();
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin().lock();
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match stdin.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let text = String::from_utf8_lossy(&buf).into_owned();
                    // readline ends a line at \n, \r\n or a lone \r.
                    let text = text.strip_suffix('\n').unwrap_or(&text);
                    for line in text.split('\r') {
                        if tx.send(line.to_owned()).is_err() {
                            return;
                        }
                    }
                }
            }
        }
    });
    let mut queue: VecDeque<Line> = VecDeque::new();
    let mut cancelled: HashSet<String> = HashSet::new();
    let key = |id: &Value| compact(id);
    // Reads what has come so far; a cancellation counts for a request read and not yet answered.
    let absorb = |queue: &mut VecDeque<Line>,
                  cancelled: &mut HashSet<String>,
                  running: Option<&Value>,
                  next: Option<String>| {
        let lines = next
            .into_iter()
            .chain(std::iter::from_fn(|| rx.try_recv().ok()))
            .collect::<Vec<_>>();
        for raw in lines {
            match read(&raw) {
                Line::Cancel(id) => {
                    let pending = running.is_some_and(|r| key(r) == key(&id))
                        || queue
                            .iter()
                            .any(|l| matches!(l, Line::Reply(q, Ok(_)) if key(q) == key(&id)));
                    if pending {
                        cancelled.insert(key(&id));
                    }
                }
                Line::Skip => {}
                line => queue.push_back(line),
            }
        }
    };
    loop {
        if queue.is_empty() {
            let Ok(line) = rx.recv() else { break };
            absorb(&mut queue, &mut cancelled, None, Some(line));
            continue;
        }
        let Some(Line::Reply(id, body)) = queue.pop_front() else {
            continue;
        };
        let body = match body {
            Err(e) => e,
            Ok((method, params, _)) => {
                if cancelled.remove(&key(&id)) {
                    continue;
                }
                let body = answer(name, &version, &method, &params, handlers);
                absorb(&mut queue, &mut cancelled, Some(&id), None);
                if cancelled.remove(&key(&id)) {
                    continue;
                }
                // A handler that throws: logged, and an internal error in its place.
                body.unwrap_or_else(|| {
                    let said = "the request could not be answered";
                    eprintln!("{name}: {method} failed: {said}");
                    rpc_error(-32603, said)
                })
            }
        };
        let mut reply = json!({"jsonrpc": "2.0", "id": id});
        if let (Some(r), Value::Object(b)) = (reply.as_object_mut(), body) {
            r.extend(b);
        }
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{}", compact(&reply));
        let _ = out.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_read_as_json_rpc() {
        assert!(matches!(read("{x"), Line::Reply(Value::Null, Err(_))));
        assert!(matches!(
            read(r#"{"jsonrpc":"2.0","method":"ping","id":null}"#),
            Line::Reply(Value::Null, Err(_))
        ));
        assert!(matches!(
            read(r#"{"jsonrpc":"2.0","method":"ping","id":true}"#),
            Line::Reply(Value::Null, Err(_))
        ));
        assert!(matches!(
            read(
                r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":3}}"#
            ),
            Line::Cancel(_)
        ));
        let Line::Reply(id, Ok(_)) = read(r#"{"jsonrpc":"2.0","id":1e2,"method":"ping"}"#) else {
            panic!("a request");
        };
        assert_eq!(compact(&id), "100");
        assert!(matches!(
            read(r#"{"jsonrpc":"2.0","method":"ping"}"#),
            Line::Skip
        ));
        assert!(matches!(read("  "), Line::Skip));
    }
}
