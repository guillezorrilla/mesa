//! What the hook of a session whose bot only reads answers: a refusal for anything that is not known to
//! read, whatever the person's own settings allow. Claude Code's asks for what its mode lets through;
//! Antigravity's, which has no such mode, for every tool.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::agents::only_reads::OnlyReads;
use crate::bots::advisor::reads;
use crate::cli::dispatch::Call;
use crate::cli::output::{say_data, usage_error};
use crate::shared::formats::js_json::compact;

/// Why a session of a bot that only reads is refused.
pub(crate) const ONLY_READS: &str = "you only read: this could change something, and the person chose not to be asked. Do not try it another way. Read with the tools that read files or one plain command, or say what you could not do";

fn socket(call: &Call, id: &str) -> PathBuf {
    let hosts = crate::profile::context::path_of(call, "hosts");
    Path::new(&hosts).join(format!("{id}.sock"))
}

/// Whether the connector tool `tool` of session `id` says it only reads, asked of its host; in
/// Terminal view it has none, so none does.
fn connector_reads(call: &Call, id: &str, tool: &str) -> bool {
    let ask = json!({"type": "reads", "tool": tool}).to_string();
    crate::sessions::host::client::ask(&socket(call, id), &ask).is_some_and(|r| r["reads"] == true)
}

/// The answer for the tool in `payload` that session `id`, whose record is `record`, is about to use.
pub(super) fn guard(call: &Call, id: &str, record: Option<&Value>, payload: &Value) -> ExitCode {
    if payload["toolCall"].is_object() {
        return antigravity(call, id, record, payload);
    }
    let input = &payload["tool_input"];
    let tool = payload["tool_name"].as_str().unwrap_or_default();
    if tool.starts_with("mcp__") {
        if crate::bots::home::reads::names_secrets(input) || !connector_reads(call, id, tool) {
            return usage_error(call.json, ONLY_READS);
        }
        // Its mode refuses what no rule names, so the hook itself says yes.
        let yes = json!({"hookSpecificOutput": {"hookEventName": "PreToolUse",
            "permissionDecision": "allow", "permissionDecisionReason": "it only reads"}});
        return say_data(call.json, &json!({"allowed": true}), &compact(&yes));
    }
    match input["command"].as_str().is_some_and(reads::only_unasked) {
        true => say_data(call.json, &json!({"allowed": true}), ""),
        false => usage_error(call.json, ONLY_READS),
    }
}

/// Antigravity reads the answer, not how the hook exits.
fn antigravity(call: &Call, id: &str, record: Option<&Value>, payload: &Value) -> ExitCode {
    let cwd = payload["workspacePaths"][0]
        .as_str()
        .or(payload["cwd"].as_str());
    let home = crate::profile::context::home();
    let gemini = [
        socket(call, id).with_extension(crate::agents::antigravity::own::EXTENSION),
        Path::new(&home).join(".gemini"),
    ];
    let folders = record
        .and_then(Value::as_object)
        .and_then(crate::bots::home::reads::of);
    let own = OnlyReads::of(
        Path::new(cwd.unwrap_or_default()),
        &folders.unwrap_or_default(),
        &gemini,
        &crate::agents::only_reads::library(),
    );
    let used = &payload["toolCall"];
    let name = used["name"].as_str().unwrap_or_default();
    let conversation = payload["conversationId"].as_str().unwrap_or_default();
    let may = own.may(conversation, name, &used["args"], |tool| {
        connector_reads(call, id, tool)
    });
    let answer = match may {
        true => json!({}),
        false => json!({"decision": "deny", "reason": ONLY_READS}),
    };
    say_data(call.json, &json!({"allowed": may}), &compact(&answer))
}
