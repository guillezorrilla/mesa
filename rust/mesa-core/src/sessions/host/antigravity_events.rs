//! The events a Structured Antigravity session's host logs itself, as none of Antigravity's hooks
//! says them: a permission asked for, and a turn that ended with no `Stop` (denied, cancelled).

use std::path::PathBuf;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;

pub(super) struct Log {
    id: String,
    events: PathBuf,
    secrets: Vec<String>,
}

impl Log {
    pub fn new(call: &Call, id: &str, config: &Value) -> Log {
        Log {
            id: id.to_owned(),
            events: crate::profile::context::path_of(call, "events").into(),
            secrets: crate::profile::config::secrets(config),
        }
    }

    /// What the line `raw` of its agent means for the log.
    pub fn saw(&self, raw: &Value) {
        if raw["type"] == "control_request" {
            let asked = &raw["request"];
            self.add(
                "PermissionRequest",
                json!({"tool_name": asked["tool_name"], "tool_input": asked["input"]}),
            );
        } else if raw["type"] == "result" && !self.stopped() {
            self.add("Interrupt", json!({}));
        }
    }

    /// Whether the last event is the turn's own end.
    fn stopped(&self) -> bool {
        crate::hooks::events::read_tail(&self.events, &self.id, Some(64 * 1024))
            .and_then(|events| events.last().map(|e| e["event"] == "Stop"))
            .unwrap_or(false)
    }

    fn add(&self, event: &str, payload: Value) {
        let home = crate::profile::context::home();
        let payload =
            crate::shared::text::redact::payload(&payload, &home, &self.secrets, Some(200));
        let line = json!({
            "at": crate::shared::state::now_iso(),
            "agent": "antigravity",
            "event": event,
            "mesaSessionId": self.id,
            "payload": payload,
        });
        let line: Map<String, Value> = line.as_object().cloned().unwrap_or_default();
        // The journal has it too: a log that cannot be written does not stop the turn.
        let _ = crate::hooks::events::append(&self.events, &self.id, &line);
    }
}
