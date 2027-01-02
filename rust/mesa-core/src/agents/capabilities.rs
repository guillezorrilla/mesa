//! `mesa agents` (the CLI's commands/agents.ts, agents/names.ts `agentCapabilityReport`): Doctor's
//! probe joined to the version each agent's native operations were qualified on.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;

const AGENTS: [(&str, &str); 3] = [
    ("claude", "claude"),
    ("codex", "codex"),
    ("antigravity", "agy"),
];

pub fn answer(call: &Call) -> Option<ExitCode> {
    let Some(report) = crate::doctor::run::report(call) else {
        let message = "a doctor check could not be read";
        return Some(crate::cli::output::fail(call.json, "internal", message));
    };
    let checks = report["checks"].as_array().cloned().unwrap_or_default();
    let mut data = Map::new();
    let mut lines = Vec::new();
    for (agent, binary) in AGENTS {
        // Each of AGENTS has its capabilities.
        let mut row = crate::agents::command::capabilities(agent)
            .as_object()
            .cloned()
            .unwrap_or_default();
        let check = checks.iter().find(|c| c["name"] == binary);
        let installed = check.is_some_and(|c| c["ok"] == true);
        let version = check
            .and_then(|c| c["version"].as_str())
            .filter(|v| !v.is_empty());
        let verified = row["verifiedVersion"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let operations: Vec<String> = row
            .iter()
            .filter_map(|(k, v)| v.as_bool().map(|b| format!("{k}={b}")))
            .collect();
        // Said where a bot is made or changed, before it is started.
        if installed && let Some(why) = crate::agents::permission_modes::read_needs(agent) {
            row["bots"]["read"]["why"] = json!(why);
        }
        row.insert("installed".into(), json!(installed));
        if let Some(v) = version {
            row.insert("version".into(), json!(v));
        }
        let matches = installed && version == Some(verified.as_str());
        row.insert("matchesVerifiedVersion".into(), json!(matches));
        let state = match (installed, version) {
            (false, _) => "missing",
            (true, Some(v)) => v,
            (true, None) => "installed",
        };
        let unverified = if matches {
            ""
        } else {
            "; current version unverified"
        };
        lines.push(format!(
            "{agent}: {state}; qualified on {verified}{unverified}: {}",
            operations.join(" ")
        ));
        data.insert(agent.into(), Value::Object(row));
    }
    Some(crate::cli::output::say_data(
        call.json,
        &Value::Object(data),
        &lines.join("\n"),
    ))
}
