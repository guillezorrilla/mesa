//! `mesa vault mcp` (vault/mount/server.ts `serveVault` over mcp-server.ts `serveMcp`, binding.ts
//! `vaultBinding`): `--tools` prints the mesa-vault tool definitions; the server answers each
//! newline-delimited JSON-RPC 2.0 request on stdin, bound anew on every request to the live session
//! of MESA_SESSION_ID (vault_tools.rs), inert with no tools and every call refused while it has
//! none. A request whose owner leaves it to the original is the original's, that line alone.

use std::io::{BufRead, Write};
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;

/// tools.ts `VAULT_TOOLS` as `z.toJSONSchema` writes them: fixed, whatever the vault holds.
const VAULT_TOOLS: &str = r#"[{"name":"project_context","description":"Project overview: hub, index, notes, decisions, goals. Call it when earlier work bears on the task.","inputSchema":{"type":"object","properties":{"project":{"description":"Another project instead","type":"string"}},"additionalProperties":false}},{"name":"read_note","description":"Read a vault item by vault-relative path: properties, body, links, backlinks.","inputSchema":{"type":"object","properties":{"path":{"type":"string","description":"Vault-relative path, e.g. projects/<project>.md"}},"required":["path"],"additionalProperties":false}},{"name":"search_vault","description":"Find vault items holding every word; this session's project unless all.","inputSchema":{"type":"object","properties":{"query":{"type":"string","description":"Words to find"},"project":{"description":"Another project instead","type":"string"},"all":{"description":"Search the whole vault","type":"boolean"},"limit":{"type":"integer","minimum":1,"maximum":50}},"required":["query"],"additionalProperties":false}},{"name":"session_goals","description":"Earlier sessions' goals on this project, newest first.","inputSchema":{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":20}},"additionalProperties":false}},{"name":"save_decision","description":"Save a decision and its rationale in wiki/decisions/.","inputSchema":{"type":"object","properties":{"title":{"type":"string","description":"Short name"},"decision":{"type":"string","description":"What was decided"},"rationale":{"type":"string","description":"Why"},"probabilities":{"description":"Probability per option, from mesa decide","type":"object","propertyNames":{"type":"string"},"additionalProperties":{"type":"number","minimum":0,"maximum":1}},"confidence":{"description":"Confidence, from mesa decide","type":"number","minimum":0,"maximum":1}},"required":["title","decision","rationale"],"additionalProperties":false}},{"name":"save_summary","description":"Save this session's summary (Goal, Done, Assumed, Left, Decisions).","inputSchema":{"type":"object","properties":{"summary":{"type":"string","description":"Markdown summary"}},"required":["summary"],"additionalProperties":false}},{"name":"save_note","description":"Save a note in wiki/notes/, or at a path under wiki/ or projects/<project>/.","inputSchema":{"type":"object","properties":{"title":{"type":"string","description":"Note title"},"body":{"type":"string","description":"Markdown body"},"path":{"description":"Instead of wiki/notes/<slug>.md","type":"string"}},"required":["title","body"],"additionalProperties":false}}]"#;
/// The server's name: the agents' mounts and Antigravity's allow rule name it.
const VAULT_SERVER: &str = "mesa-vault";
/// The protocol versions it speaks, newest first.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub fn answer(call: &Call) -> Option<ExitCode> {
    if call.values.given("tools") {
        let tools: Value = serde_json::from_str(VAULT_TOOLS).ok()?;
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
        let text = crate::columns::columns(&rows).join("\n");
        return Some(crate::output::say_data(
            call.json,
            &json!({"tools": tools}),
            &text,
        ));
    }
    let first = binding(call)?;
    match &first {
        Ok(session) => {
            let id = session
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let project = session
                .get("project")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let label = crate::records::project_label(project);
            eprintln!("{VAULT_SERVER}: serving session {id} ({label})");
        }
        Err(refused) => eprintln!("{VAULT_SERVER}: listing no tools: {refused}"),
    }
    Some(serve(call, &crate::table::table().version))
}

/// `vaultBinding`: the live session this process's environment names, or why it serves none.
/// `None` where the original reads it: a record the store reads apart.
fn binding(call: &Call) -> Option<Result<Map<String, Value>, String>> {
    let Some(id) = crate::profile::window_id() else {
        return Some(Err(
            "MESA_SESSION_ID is not set: this is not a Mesa session".into(),
        ));
    };
    let profile = crate::profile::name(call)?;
    let Some(session) = crate::record_scope::caller(call)? else {
        let other = std::env::var("MESA_PROFILE")
            .ok()
            .filter(|p| !p.is_empty() && *p != profile);
        return Some(Err(match other {
            Some(p) => format!("session {id} is profile {p}'s, not {profile}'s"),
            None => format!("profile {profile} has no session {id}: it is unknown or was removed"),
        }));
    };
    let background = session.get("background") == Some(&json!(true));
    let session = if background && session.get("endedAt").is_some() {
        last_resume(call, session)?
    } else {
        session
    };
    let ended = session.get("endedAt").and_then(Value::as_str);
    if let Some(at) = ended {
        let served = session
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        return Some(Err(format!("session {served} ended at {at}")));
    }
    Some(Ok(session))
}

/// A tools request's result, or its JSON-RPC error; `None` for the original's.
type Handled = Option<Result<Value, (i64, String)>>;

/// `lastResume`: a background Claude process keeps the binding it was started with, also once a
/// Mesa resume attaches to it under a new record: the last record resuming it. `None` where two
/// records say they resume it (the store's order would pick).
fn last_resume(call: &Call, record: Map<String, Value>) -> Option<Map<String, Value>> {
    let dir = crate::profile::path(call, "sessions")?;
    let next = match record.get("resumedBy").and_then(Value::as_str) {
        Some(id) => Some(id.to_owned()),
        None => {
            let all = crate::session_goals::list(Path::new(&dir))?.ok()?;
            let by: Vec<&Map<String, Value>> = all
                .iter()
                .filter(|x| {
                    x.get("resumedFrom").is_some() && x.get("resumedFrom") == record.get("id")
                })
                .collect();
            if by.len() > 1 {
                return None;
            }
            by.first()
                .and_then(|x| Some(x.get("id")?.as_str()?.to_owned()))
        }
    };
    let resumed = match next {
        None => None,
        Some(id) => crate::records::find(Path::new(&dir), &id)?.ok()?,
    };
    match resumed {
        Some(r) => last_resume(call, r),
        None => Some(record),
    }
}

/// What one request gets: a reply line, nothing (a notification), or the original's answer.
enum Out {
    Line(String),
    Silent,
    Original,
}

/// `serveMcp`: each request answered in order until stdin ends.
fn serve(call: &Call, version: &str) -> ExitCode {
    let mut input = std::io::stdin().lock();
    let mut out = std::io::stdout();
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match input.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let text = String::from_utf8_lossy(&buf);
        // readline ends a line at \n, \r\n or a lone \r.
        for line in text.strip_suffix('\n').unwrap_or(&text).split('\r') {
            if crate::schema::js_trim(line).is_empty() {
                continue;
            }
            match reply_to(line, version, &|method, params| {
                handle(call, method, params)
            }) {
                Out::Line(reply) => {
                    let _ = writeln!(out, "{reply}");
                    let _ = out.flush();
                }
                Out::Silent => {}
                Out::Original => {
                    let args = [std::ffi::OsString::from("vault"), "mcp".into()];
                    crate::original::run_with_stdin(&args, format!("{line}\n").as_bytes());
                }
            }
        }
    }
    ExitCode::SUCCESS
}

/// The tools a request sees, and a call's result: `None` for the original's.
fn handle(call: &Call, method: &str, params: &Value) -> Handled {
    let bound = binding(call)?;
    if method == "tools/list" {
        let tools: Value = serde_json::from_str(VAULT_TOOLS).ok()?;
        return Some(Ok(
            json!({"tools": if bound.is_ok() { tools } else { json!([]) }}),
        ));
    }
    let name = params.get("name")?.as_str()?;
    let session = match bound {
        Err(refused) => {
            let text = format!("{VAULT_SERVER} is inert: {refused}");
            return Some(Ok(crate::vault_tools::tool_text(&text, true)));
        }
        Ok(session) => session,
    };
    // params.arguments ?? {}.
    let args = params
        .get("arguments")
        .filter(|a| !a.is_null())
        .cloned()
        .unwrap_or(json!({}));
    match crate::vault_tools::call_tool(call, &session, name, &args)? {
        Some(result) => Some(Ok(result)),
        None => Some(Err((-32602, format!("Unknown tool: {name}")))),
    }
}

/// The reply to one request line.
/// shortcut: serde_json refuses a number past f64 (1e400) and a lone surrogate escape, which
/// JSON.parse takes, so such a line is a parse error here; upgrade to a JS-exact parser if a
/// client ever sends one.
fn reply_to(line: &str, version: &str, handle: &dyn Fn(&str, &Value) -> Handled) -> Out {
    let reply = |id: Value, body: (&str, Value)| {
        let mut m = serde_json::Map::new();
        m.insert("jsonrpc".into(), json!("2.0"));
        m.insert("id".into(), crate::js_json::normalize(&id));
        m.insert(body.0.into(), body.1);
        Out::Line(crate::js_json::compact(&Value::Object(m)))
    };
    let error = |code: i64, message: String| ("error", json!({"code": code, "message": message}));
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return reply(Value::Null, error(-32700, "Parse error".into()));
    };
    let id_ok = match message.get("id") {
        None | Some(Value::String(_)) => true,
        Some(Value::Number(n)) => n.as_f64().is_some_and(f64::is_finite),
        Some(_) => false,
    };
    let method = message.get("method").and_then(Value::as_str);
    let (Some(method), true, true) = (method, message.get("jsonrpc") == Some(&json!("2.0")), id_ok)
    else {
        return reply(Value::Null, error(-32600, "Invalid request".into()));
    };
    if !message.is_object() {
        return reply(Value::Null, error(-32600, "Invalid request".into()));
    }
    let Some(id) = message.get("id").cloned() else {
        return Out::Silent;
    };
    let params = message
        .get("params")
        .filter(|p| p.is_object())
        .cloned()
        .unwrap_or(json!({}));
    let result = match method {
        "initialize" => {
            let asked = params.get("protocolVersion");
            let version_asked = VERSIONS
                .iter()
                .find(|v| asked == Some(&json!(v)))
                .unwrap_or(&VERSIONS[0]);
            json!({"protocolVersion": version_asked, "capabilities": {"tools": {}}, "serverInfo": {"name": VAULT_SERVER, "version": version}})
        }
        "ping" => json!({}),
        "tools/list" | "tools/call" => {
            if method == "tools/call" && !params.get("name").is_some_and(Value::is_string) {
                return reply(id, error(-32602, "tools/call needs a name".into()));
            }
            match handle(method, &params) {
                None => return Out::Original,
                Some(Ok(result)) => result,
                Some(Err((code, message))) => return reply(id, error(code, message)),
            }
        }
        other => return reply(id, error(-32601, format!("Method not found: {other}"))),
    };
    reply(id, ("result", result))
}

#[cfg(test)]
mod tests {
    use super::{Out, reply_to};

    #[test]
    fn answers_as_serve_mcp_does() {
        let r = |l: &str| match reply_to(l, "1.0.0", &|_, _| {
            Some(Ok(serde_json::json!({"tools": []})))
        }) {
            Out::Line(s) => Some(s),
            _ => None,
        };
        assert_eq!(
            r("{"),
            Some(
                r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}"#
                    .into()
            )
        );
        assert_eq!(r(r#"{"jsonrpc":"2.0","method":"ping"}"#), None);
        assert_eq!(
            r(r#"{"jsonrpc":"2.0","id":1e2,"method":"ping"}"#),
            Some(r#"{"jsonrpc":"2.0","id":100,"result":{}}"#.into())
        );
        assert_eq!(r(r#"{"jsonrpc":"2.0","id":true,"method":"ping"}"#), Some(r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"Invalid request"}}"#.into()));
    }
}
