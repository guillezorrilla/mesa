//! The native queue addresses an existing thread without attaching a client or resuming it.

use crate::cli::dispatch::Call;
use crate::hooks::events;
use crate::shared::{process, state};
use serde_json::{Map, Value};

pub(crate) struct Thread<'a>(&'a str);

// A nested Codex startup can leave an ambiguity marker forever. After one, require the
// recorded session to have since completed a whole turn.
fn confirmed_turn(log: &[Map<String, Value>], session: &str, thread: &str) -> bool {
    let mut parent = log.iter().rev().filter(|e| events::parent(e));
    let Some(stop) = parent.next() else {
        return false;
    };
    let owns = |e: &Map<String, Value>| {
        e.get("agent").and_then(Value::as_str) == Some("codex")
            && e.get("mesaSessionId").and_then(Value::as_str) == Some(session)
            && e.get("agentSessionId").and_then(Value::as_str) == Some(thread)
            && e.get("payload").is_some_and(|p| p["session_id"] == thread)
    };
    if stop["event"] != "Stop" || !owns(stop) {
        return false;
    }
    let Some(turn) = stop["payload"]["turn_id"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
    else {
        return false;
    };
    while let Some(hook) = parent.next() {
        if !owns(hook) {
            return false;
        }
        match hook["event"].as_str() {
            Some("UserPromptSubmit") => return hook["payload"]["turn_id"] == turn,
            // A speaking Stop continues the same turn. Consume the pair together.
            Some("StopContinued") if hook["payload"]["turn_id"] == turn => {
                if !parent.next().is_some_and(|prior| {
                    owns(prior) && prior["event"] == "Stop" && prior["payload"]["turn_id"] == turn
                }) {
                    return false;
                }
            }
            // Compaction restarts the same thread in the middle of its turn.
            Some("SessionStart") if hook["payload"]["source"] == "compact" => {}
            Some("SessionStart" | "SessionEnd" | "Stop" | "StopContinued" | "Interrupt") => {
                return false;
            }
            _ => {}
        }
    }
    false
}

/// Only use an exact thread UUID. An older CLI can interpret an unknown subcommand as a prompt.
pub(crate) fn idle<'a>(call: &Call, record: &'a Value) -> Option<Thread<'a>> {
    if record["agent"] != "codex"
        || record["kind"] != "interactive"
        || record["view"] == "structured"
        || record["lastState"]["state"] != "idle"
        || ["switching", "sleeping", "endedAt"]
            .iter()
            .any(|k| record.get(*k).is_some())
    {
        return None;
    }
    let id = record["agentSessionId"]
        .as_str()
        .filter(|id| state::is_uuid(id))?;
    let events = crate::profile::context::path(call, "events")?;
    let session = record["id"].as_str()?;
    let log = events::read(std::path::Path::new(&events), session)?;
    if log.iter().any(|e| e["event"] == "SessionIdentityChanged") {
        return None;
    }
    if let Some(index) = log
        .iter()
        .rposition(|e| e["event"] == "SessionIdentityAmbiguous")
        && !confirmed_turn(&log[index + 1..], session, id)
    {
        return None;
    }
    let help = process::run("codex", &["queue", "--help"], 2)?;
    (help.ok
        && help.stdout.contains("Usage: codex queue")
        && help.stdout.contains("--thread")
        && help.stdout.contains("--message"))
    .then_some(Thread(id))
}

impl Thread<'_> {
    /// A timeout or an unrecognised response is ambiguous. Never auto-retry it via a hook.
    pub(crate) fn accepted(&self, text: &str) -> bool {
        let args = ["queue", "--thread", self.0, &format!("--message={text}")];
        let Some(reply) = process::run("codex", &args, 2) else {
            return false;
        };
        reply.ok
            && reply
                .stdout
                .trim()
                .strip_prefix("Queued message ")
                .and_then(|s| s.strip_suffix(&format!(" for thread {}.", self.0)))
                .is_some_and(state::is_uuid)
    }
}
