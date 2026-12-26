//! The native queue addresses an existing thread without attaching a client or resuming it.

use crate::shared::{process, state};
use serde_json::Value;

pub(crate) struct Thread<'a>(&'a str);

/// Only use an exact thread UUID. An older CLI can interpret an unknown subcommand as a prompt.
pub(crate) fn idle(record: &Value) -> Option<Thread<'_>> {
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
