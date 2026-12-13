//! `mesa decisions mcp` (cli decisions/mcp.ts, core decisions/server.ts over vault/mount/mcp-server.ts):
//! `--tools` prints the definitions; otherwise decision_evaluate is served on stdio, newline-delimited
//! JSON-RPC 2.0, to the live session the environment binds, asked again on every request.

use std::collections::{HashSet, VecDeque};
use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::process::ExitCode;
use std::sync::mpsc;

use serde_json::{Map, Value, json};

use crate::decision_evaluate::{Done, evaluate, saw};
use crate::dispatch::Call;
use crate::js_json::compact;
use crate::output::say_data;

const SERVER: &str = "mesa-decisions";
const TOOL: &str = "decision_evaluate";
/// `z.toJSONSchema(DecisionRequestSchema)` without `$schema`, as DECISION_TOOLS lists it.
const TOOLS: &str = r#"[{"name":"decision_evaluate","description":"Advice only: rank vault context for a query, pick a next step among yours, or check evidence for a claim.","inputSchema":{"type":"object","properties":{"site":{"type":"string","enum":["relevance","next-step","evidence"],"description":"relevance, next-step or evidence"},"query":{"description":"relevance: what to find (default: the goal)","type":"string","maxLength":500},"candidates":{"description":"next-step: the steps to choose from","minItems":1,"maxItems":8,"type":"array","items":{"type":"object","properties":{"id":{"type":"string","pattern":"^[a-z0-9][a-z0-9-]{0,39}$","description":"A short slug"},"step":{"type":"string","maxLength":300}},"required":["id","step"],"additionalProperties":false}},"events":{"description":"next-step: recent facts, the situation","maxItems":5,"type":"array","items":{"type":"string","maxLength":300}},"attempts":{"description":"next-step: tried","maxItems":5,"type":"array","items":{"type":"string","maxLength":300}},"claim":{"description":"evidence: the completion claim","type":"string","maxLength":500},"evidence":{"description":"evidence: what shows it","type":"string","maxLength":4096}},"required":["site"],"additionalProperties":false}}]"#;
/// The protocol versions it speaks, newest first.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

fn tools() -> Value {
    // INFALLIBLE: a constant, checked by this module's test.
    serde_json::from_str(TOOLS).expect("TOOLS")
}

/// The live session served, or why none (`ready` in server.ts); `None` when the front door
/// cannot tell.
fn ready(call: &Call) -> Option<Result<Map<String, Value>, String>> {
    let session = match crate::decision_scope::binding(call, None)? {
        Ok(s) => s,
        Err(why) => return Some(Err(why)),
    };
    let (model, _) = crate::decision_status::model_of(call)?;
    if model == "none" {
        return Some(Err(
            "no decision model: add a key with mesa decisions key set".into(),
        ));
    }
    let id = session["id"].as_str()?;
    let dir = crate::profile::path(call, "decisions")?;
    match crate::session_decisions::read(&dir, id)? {
        Ok(s) if s.get("off") == Some(&Value::Bool(true)) => {
            Some(Err(format!("decision assistance is off for session {id}")))
        }
        Ok(_) => Some(Ok(session)),
        Err(message) => Some(Err(format!("session binding failed: {message}"))),
    }
}

fn text(text: String, error: bool) -> Value {
    json!({"content": [{"type": "text", "text": text}], "isError": error})
}

/// A call of decision_evaluate for `session`: the answer as `--json` gives it, or its error.
fn call_tool(call: &Call, session: &Map<String, Value>, args: &Value) -> Value {
    if let Some(done) = evaluate(call, session, args, true, None) {
        return match done {
            Done::Answer(data, _) => text(compact(&data), false),
            Done::Refused(_, message) => text(message, true),
            Done::Printed(_) => text("only an on-demand decision is kept".into(), true),
        };
    }
    // shortcut: what this port leaves to the original (relevance ranks the vault) is asked of it
    // per call, as `mesa decisions evaluate --session <id> --json`.
    let id = session["id"].as_str().unwrap_or_default();
    let words: Vec<OsString> = ["decisions", "evaluate", "--session", id, "--json"]
        .iter()
        .map(OsString::from)
        .collect();
    let input = compact(args);
    let Some((_, out)) = crate::original::capture_with_stdin(&words, input.as_bytes()) else {
        return text("the original mesa could not run".into(), true);
    };
    let said: Value = serde_json::from_slice(&out).unwrap_or(Value::Null);
    if said["ok"] == true {
        if let Some(dir) = crate::profile::path(call, "decisions") {
            saw(&dir, id);
        }
        return text(compact(&said["data"]), false);
    }
    text(
        said["error"]["message"]
            .as_str()
            .unwrap_or("the original mesa failed")
            .to_owned(),
        true,
    )
}

fn rpc_error(code: i64, message: &str) -> Value {
    json!({"error": {"code": code, "message": message}})
}

/// One request's reply body (`answer` in mcp-server.ts).
fn answer(call: &Call, method: &str, params: &Map<String, Value>, version: &str) -> Value {
    match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str);
            let protocol = VERSIONS
                .iter()
                .find(|v| Some(**v) == asked)
                .unwrap_or(&VERSIONS[0]);
            json!({"result": {"protocolVersion": protocol, "capabilities": {"tools": {}}, "serverInfo": {"name": SERVER, "version": version}}})
        }
        "ping" => json!({"result": {}}),
        "tools/list" => {
            let listed = match ready(call) {
                Some(Ok(_)) => tools(),
                _ => json!([]),
            };
            json!({"result": {"tools": listed}})
        }
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return rpc_error(-32602, "tools/call needs a name");
            };
            if name != TOOL {
                return rpc_error(-32602, &format!("Unknown tool: {name}"));
            }
            let args = match params.get("arguments") {
                None | Some(Value::Null) => json!({}),
                Some(a) => a.clone(),
            };
            let result = match ready(call) {
                Some(Ok(session)) => call_tool(call, &session, &args),
                Some(Err(why)) => text(format!("{SERVER} is inert: {why}"), true),
                None => text(format!("{SERVER} is inert: session binding failed"), true),
            };
            json!({"result": result})
        }
        _ => rpc_error(-32601, &format!("Method not found: {method}")),
    }
}

/// A line read: a request to answer (its id, or null for a reply-only error), a cancellation, or
/// nothing to do.
enum Line {
    Reply(Value, Result<(String, Map<String, Value>), Value>),
    Cancel(Value),
    Skip,
}

fn read(line: &str) -> Line {
    if crate::schema::js_trim(line).is_empty() {
        return Line::Skip;
    }
    let Some(Some(message)) = crate::js_json::parse(line) else {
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
        Some(id) => Line::Reply(id.clone(), Ok((method.to_owned(), params))),
    }
}

/// `mesa decisions mcp`; `None` for the original.
pub fn answer_call(call: &Call) -> Option<ExitCode> {
    if call.values.given("tools") {
        let listed = tools();
        let rows: Vec<Vec<&str>> = listed
            .as_array()?
            .iter()
            .map(|t| {
                vec![
                    t["name"].as_str().unwrap_or_default(),
                    t["description"].as_str().unwrap_or_default(),
                ]
            })
            .collect();
        let shown = crate::columns::columns(&rows).join("\n");
        return Some(say_data(call.json, &json!({"tools": listed}), &shown));
    }
    let first = ready(call)?;
    let said = match &first {
        Ok(s) => format!(
            "{SERVER}: serving session {} ({})\n",
            s["id"].as_str().unwrap_or_default(),
            crate::records::project_label(s["project"].as_str().unwrap_or_default())
        ),
        Err(why) => format!("{SERVER}: listing no tools: {why}\n"),
    };
    let _ = std::io::stderr().write_all(said.as_bytes());
    serve(call);
    Some(ExitCode::SUCCESS)
}

/// Answers each line in order until stdin ends. Lines are read on while a request runs, so a
/// `notifications/cancelled` for it (or one still queued) leaves it unanswered.
fn serve(call: &Call) {
    let version = crate::table::table().version.clone();
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin().lock();
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match stdin.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let mut line = String::from_utf8_lossy(&buf).into_owned();
                    if line.ends_with('\n') {
                        line.pop();
                    }
                    if line.ends_with('\r') {
                        line.pop();
                    }
                    if tx.send(line).is_err() {
                        break;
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
            Ok((method, params)) => {
                if cancelled.remove(&key(&id)) {
                    continue;
                }
                let body = answer(call, &method, &params, &version);
                absorb(&mut queue, &mut cancelled, Some(&id), None);
                if cancelled.remove(&key(&id)) {
                    continue;
                }
                body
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
    fn tools_parse_and_lines_read_as_json_rpc() {
        assert_eq!(tools()[0]["name"], TOOL);
        assert!(matches!(read("{x"), Line::Reply(Value::Null, Err(_))));
        assert!(matches!(
            read(r#"{"jsonrpc":"2.0","method":"ping","id":null}"#),
            Line::Reply(Value::Null, Err(_))
        ));
        assert!(matches!(
            read(
                r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":3}}"#
            ),
            Line::Cancel(_)
        ));
        assert!(matches!(
            read(r#"{"jsonrpc":"2.0","method":"ping","id":"a"}"#),
            Line::Reply(_, Ok(_))
        ));
        assert!(matches!(read("  "), Line::Skip));
    }
}
