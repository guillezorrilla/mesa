//! `mesa decisions mcp` (cli decisions/mcp.ts, core decisions/server.ts over vault/mount/mcp-server.ts):
//! `--tools` prints the definitions; otherwise decision_evaluate is served on stdio, newline-delimited
//! JSON-RPC 2.0, to the live session the environment binds, asked again on every request.

use std::ffi::OsString;
use std::io::Write;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::decision_evaluate::{Done, evaluate, saw};
use crate::dispatch::Call;
use crate::js_json::compact;
use crate::mcp_server::tool_text;

const SERVER: &str = "mesa-decisions";
const TOOL: &str = "decision_evaluate";
/// `z.toJSONSchema(DecisionRequestSchema)` without `$schema`, as DECISION_TOOLS lists it.
const TOOLS: &str = r#"[{"name":"decision_evaluate","description":"Advice only: rank vault context for a query, pick a next step among yours, or check evidence for a claim.","inputSchema":{"type":"object","properties":{"site":{"type":"string","enum":["relevance","next-step","evidence"],"description":"relevance, next-step or evidence"},"query":{"description":"relevance: what to find (default: the goal)","type":"string","maxLength":500},"candidates":{"description":"next-step: the steps to choose from","minItems":1,"maxItems":8,"type":"array","items":{"type":"object","properties":{"id":{"type":"string","pattern":"^[a-z0-9][a-z0-9-]{0,39}$","description":"A short slug"},"step":{"type":"string","maxLength":300}},"required":["id","step"],"additionalProperties":false}},"events":{"description":"next-step: recent facts, the situation","maxItems":5,"type":"array","items":{"type":"string","maxLength":300}},"attempts":{"description":"next-step: tried","maxItems":5,"type":"array","items":{"type":"string","maxLength":300}},"claim":{"description":"evidence: the completion claim","type":"string","maxLength":500},"evidence":{"description":"evidence: what shows it","type":"string","maxLength":4096}},"required":["site"],"additionalProperties":false}}]"#;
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

/// A call of decision_evaluate for `session`: the answer as `--json` gives it, or its error.
fn call_tool(call: &Call, session: &Map<String, Value>, args: &Value) -> Value {
    if let Some(done) = evaluate(call, session, args, true, None) {
        return match done {
            Done::Answer(data, _) => tool_text(&compact(&data), false),
            Done::Refused(_, message) => tool_text(&message, true),
            Done::Printed(_) => tool_text("only an on-demand decision is kept", true),
        };
    }
    // shortcut: what evaluate leaves to the original (a config or vault note it cannot read) is
    // asked of it per call, as `mesa decisions evaluate --session <id> --json`.
    let id = session["id"].as_str().unwrap_or_default();
    let words: Vec<OsString> = ["decisions", "evaluate", "--session", id, "--json"]
        .iter()
        .map(OsString::from)
        .collect();
    let input = compact(args);
    let Some((_, out)) = crate::original::capture_with_stdin(&words, input.as_bytes()) else {
        return tool_text("the original mesa could not run", true);
    };
    let said: Value = serde_json::from_slice(&out).unwrap_or(Value::Null);
    if said["ok"] == true {
        if let Some(dir) = crate::profile::path(call, "decisions") {
            saw(&dir, id);
        }
        return tool_text(&compact(&said["data"]), false);
    }
    let message = said["error"]["message"].as_str();
    tool_text(message.unwrap_or("the original mesa failed"), true)
}

/// `mesa decisions mcp`; `None` for the original.
pub fn answer_call(call: &Call) -> Option<ExitCode> {
    if call.values.given("tools") {
        return crate::mcp_server::say_tools(call.json, &tools());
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
    let listed = || {
        Some(match ready(call) {
            Some(Ok(_)) => tools(),
            _ => json!([]),
        })
    };
    let called = |name: &str, args: &Value| {
        if name != TOOL {
            return Some(None);
        }
        Some(Some(match ready(call) {
            Some(Ok(session)) => call_tool(call, &session, args),
            Some(Err(why)) => tool_text(&format!("{SERVER} is inert: {why}"), true),
            None => tool_text(&format!("{SERVER} is inert: session binding failed"), true),
        }))
    };
    let handlers = crate::mcp_server::Handlers {
        tools: &listed,
        call: &called,
    };
    crate::mcp_server::serve(SERVER, &["decisions", "mcp"], &handlers);
    Some(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_parse() {
        assert_eq!(tools()[0]["name"], TOOL);
    }
}
