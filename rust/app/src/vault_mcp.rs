//! `mesa vault mcp` (vault/mount/server.ts over mcp-server.ts `serveMcp`): `--tools` prints the
//! mesa-vault tool definitions; outside a Mesa session the server is inert, answering each
//! newline-delimited JSON-RPC 2.0 request on stdin with no tools and every call refused. A process
//! with MESA_SESSION_ID set serves a session, which the original does: its tools read and save
//! through owners this port holds only as commands (vault read, the saves).

use std::io::{BufRead, Write};
use std::process::ExitCode;

use serde_json::{Value, json};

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
    // vaultBinding: a session's id in the environment is the original's to serve.
    if std::env::var_os("MESA_SESSION_ID").is_some_and(|v| !v.is_empty()) {
        return None;
    }
    Some(serve_inert(&crate::table::table().version))
}

/// `serveVault` bound to no session: why, on stderr, then each request answered in order until
/// stdin ends.
fn serve_inert(version: &str) -> ExitCode {
    let refused = "MESA_SESSION_ID is not set: this is not a Mesa session";
    eprintln!("{VAULT_SERVER}: listing no tools: {refused}");
    let mut input = std::io::stdin().lock();
    let mut out = std::io::stdout().lock();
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
            if let Some(reply) = reply_to(line, version, refused) {
                let _ = writeln!(out, "{reply}");
                let _ = out.flush();
            }
        }
    }
    ExitCode::SUCCESS
}

/// The reply to one request line, none for a notification.
/// shortcut: serde_json refuses a number past f64 (1e400) and a lone surrogate escape, which
/// JSON.parse takes, so such a line is a parse error here; upgrade to a JS-exact parser if a
/// client ever sends one.
fn reply_to(line: &str, version: &str, refused: &str) -> Option<String> {
    let reply = |id: Value, body: (&str, Value)| {
        let mut m = serde_json::Map::new();
        m.insert("jsonrpc".into(), json!("2.0"));
        m.insert("id".into(), crate::js_json::normalize(&id));
        m.insert(body.0.into(), body.1);
        Some(crate::js_json::compact(&Value::Object(m)))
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
    let id = message.get("id")?.clone();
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
        "tools/list" => json!({"tools": []}),
        "tools/call" => {
            if !params.get("name").is_some_and(Value::is_string) {
                return reply(id, error(-32602, "tools/call needs a name".into()));
            }
            let text = format!("{VAULT_SERVER} is inert: {refused}");
            json!({"content": [{"type": "text", "text": text}], "isError": true})
        }
        other => return reply(id, error(-32601, format!("Method not found: {other}"))),
    };
    reply(id, ("result", result))
}

#[cfg(test)]
mod tests {
    use super::reply_to;

    #[test]
    fn answers_as_serve_mcp_does() {
        let r = |l: &str| reply_to(l, "1.0.0", "why");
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
