//! `mesa vault mcp` (vault/mount/server.ts `serveVault` over mcp-server.ts `serveMcp`, binding.ts
//! `vaultBinding`): `--tools` prints the mesa-vault tool definitions; the server answers each
//! newline-delimited JSON-RPC 2.0 request on stdin, bound anew on every request to the live session
//! of MESA_SESSION_ID (vault/mcp/tools.rs), inert with no tools and every call refused while it has
//! none. A request whose owner leaves it to the original is the original's, that line alone.

pub mod binding;
pub mod server;
pub mod tools;

use std::process::ExitCode;

use serde_json::{Map, Value};

use crate::cli::dispatch::Call;

/// tools.ts `VAULT_TOOLS` as `z.toJSONSchema` writes them: fixed, whatever the vault holds.
const VAULT_TOOLS: &str = r#"[{"name":"project_context","description":"Project overview: hub, index, notes, decisions, goals. Call it when earlier work bears on the task.","inputSchema":{"type":"object","properties":{"project":{"description":"Another project instead","type":"string"}},"additionalProperties":false}},{"name":"read_note","description":"Read a vault item by vault-relative path: properties, body, links, backlinks.","inputSchema":{"type":"object","properties":{"path":{"type":"string","description":"Vault-relative path, e.g. projects/<project>.md"}},"required":["path"],"additionalProperties":false}},{"name":"search_vault","description":"Find vault items holding every word; this session's project unless all.","inputSchema":{"type":"object","properties":{"query":{"type":"string","description":"Words to find"},"project":{"description":"Another project instead","type":"string"},"all":{"description":"Search the whole vault","type":"boolean"},"limit":{"type":"integer","minimum":1,"maximum":50}},"required":["query"],"additionalProperties":false}},{"name":"session_goals","description":"Earlier sessions' goals on this project, newest first.","inputSchema":{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":20}},"additionalProperties":false}},{"name":"save_decision","description":"Save a decision and its rationale in wiki/decisions/.","inputSchema":{"type":"object","properties":{"title":{"type":"string","description":"Short name"},"decision":{"type":"string","description":"What was decided"},"rationale":{"type":"string","description":"Why"},"probabilities":{"description":"Probability per option, from mesa decide","type":"object","propertyNames":{"type":"string"},"additionalProperties":{"type":"number","minimum":0,"maximum":1}},"confidence":{"description":"Confidence, from mesa decide","type":"number","minimum":0,"maximum":1}},"required":["title","decision","rationale"],"additionalProperties":false}},{"name":"save_summary","description":"Save this session's summary (Goal, Done, Assumed, Left, Decisions).","inputSchema":{"type":"object","properties":{"summary":{"type":"string","description":"Markdown summary"}},"required":["summary"],"additionalProperties":false}},{"name":"save_note","description":"Save a note in wiki/notes/, or at a path under wiki/ or projects/<project>/.","inputSchema":{"type":"object","properties":{"title":{"type":"string","description":"Note title"},"body":{"type":"string","description":"Markdown body"},"path":{"description":"Instead of wiki/notes/<slug>.md","type":"string"}},"required":["title","body"],"additionalProperties":false}}]"#;
/// The server's name: the agents' mounts and Antigravity's allow rule name it.
const VAULT_SERVER: &str = "mesa-vault";
pub fn answer(call: &Call) -> Option<ExitCode> {
    // INFALLIBLE: VAULT_TOOLS is a constant JSON list.
    let tools = || serde_json::from_str::<Value>(VAULT_TOOLS).expect("VAULT_TOOLS is JSON");
    if call.values.given("tools") {
        return crate::vault::mcp::server::say_tools(call.json, &tools());
    }
    match binding(call) {
        Ok(session) => {
            let id = session
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let project = session
                .get("project")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let label = crate::sessions::record::store::project_label(project);
            eprintln!("{VAULT_SERVER}: serving session {id} ({label})");
        }
        Err(refused) => eprintln!("{VAULT_SERVER}: listing no tools: {refused}"),
    }
    let listed = || {
        Some(if binding(call).is_ok() {
            tools()
        } else {
            Value::Array(Vec::new())
        })
    };
    let called = |name: &str, args: &Value| match binding(call) {
        Err(refused) => {
            let text = format!("{VAULT_SERVER} is inert: {refused}");
            Some(Some(crate::vault::mcp::server::tool_text(&text, true)))
        }
        Ok(session) => crate::vault::mcp::tools::call_tool(call, &session, name, args),
    };
    let handlers = crate::vault::mcp::server::Handlers {
        tools: &listed,
        call: &called,
    };
    crate::vault::mcp::server::serve(VAULT_SERVER, &handlers);
    Some(ExitCode::SUCCESS)
}

/// `bindingOf`: `vaultBinding` of this process's environment, the live session or why none; a
/// binding that throws (a record or store that does not read) is refused with its message,
/// logged as serveVault logs it.
fn binding(call: &Call) -> Result<Map<String, Value>, String> {
    let Some(id) = crate::profile::context::window_id() else {
        return Err("MESA_SESSION_ID is not set: this is not a Mesa session".into());
    };
    let window_profile = std::env::var("MESA_PROFILE").ok();
    let threw = match crate::vault::mcp::binding::binding(call, &id, window_profile.as_deref()) {
        Some(Ok(session)) => return Ok(session),
        Some(Err(crate::vault::mcp::binding::Unbound::Refused(why))) => return Err(why),
        Some(Err(crate::vault::mcp::binding::Unbound::Threw(message))) => message,
        None => {
            let dir = crate::profile::context::path_of(call, "sessions");
            crate::cli::commands::unreadable(std::path::Path::new(&dir), &id).message
        }
    };
    let reason = format!("session binding failed: {threw}");
    eprintln!("{VAULT_SERVER}: {reason}");
    Err(reason)
}
