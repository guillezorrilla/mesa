//! The events a Structured session's host logs itself, as none of its agent's hooks says them:
//! Antigravity's permission asked for, and its turn that ended with no `Stop` (denied, cancelled);
//! Codex's questions, forms and requests for more access, and that one is answered.

use std::path::PathBuf;

use serde_json::{Map, Value, json};

use crate::agents::codex::requests;
use crate::cli::dispatch::Call;

pub(super) struct Log {
    id: String,
    events: PathBuf,
    journal: PathBuf,
    secrets: Vec<String>,
    codex: bool,
    /// Codex's requests logged and not answered yet.
    asking: Vec<String>,
    /// Codex asked in a message this turn.
    in_message: bool,
    /// The last question or request logged may still be what the session waits on.
    waits: bool,
}

impl Log {
    pub fn new(call: &Call, id: &str, agent: &str, config: &Value) -> Log {
        Log {
            id: id.to_owned(),
            events: crate::profile::context::path_of(call, "events").into(),
            journal: super::session::journal_file(call, id),
            secrets: crate::profile::config::secrets(config),
            codex: agent == "codex",
            asking: Vec::new(),
            in_message: false,
            waits: false,
        }
    }

    /// What the line `raw` of its agent means for the log.
    pub fn saw(&mut self, raw: &Value) {
        if self.codex {
            self.saw_codex(raw);
        } else if raw["type"] == "control_request" {
            let asked = &raw["request"];
            self.add(
                "PermissionRequest",
                json!({"tool_name": asked["tool_name"], "tool_input": asked["input"]}),
            );
        } else if raw["type"] == "result" && !self.last_is("Stop") {
            self.add("Interrupt", json!({}));
        }
    }

    fn saw_codex(&mut self, raw: &Value) {
        if let Some(id) = requests::id(raw) {
            if !requests::hooked(raw)
                && let Some(requests::Asked::Card(card)) = requests::read(raw)
            {
                self.asking.push(id);
                match card.tool {
                    // Its words where a reader of the event looks for a tool's.
                    Some(tool) => self.waiting(tool, json!({"command": card.about})),
                    None => self.waiting("AskUserQuestion", json!({"questions": card.questions})),
                }
            }
            return;
        }
        match raw["method"].as_str().unwrap_or_default() {
            "serverRequest/resolved" => {
                let id = super::client::js_string(&raw["params"]["requestId"]);
                let before = self.asking.len();
                self.asking.retain(|asked| *asked != id);
                if self.asking.len() < before && self.asking.is_empty() {
                    self.answered("PostToolUse");
                }
            }
            "item/completed" => self.in_message |= requests::asked_in_message(raw).is_some(),
            // The answer to a question in a message starts a turn.
            "turn/started" => self.answered("PostToolUse"),
            "turn/completed" => {
                self.asking.clear();
                self.answered("Interrupt");
                // Its turn is over and nothing works: only now does the session wait on it.
                if std::mem::take(&mut self.in_message)
                    && let Some(text) = super::session::read_journal(&self.journal)
                    && let Some(input) =
                        super::structured::asked_in_message(&super::session::journal_lines(&text))
                {
                    self.waiting("AskUserQuestion", input);
                }
            }
            _ => {}
        }
    }

    fn waiting(&mut self, tool: &str, input: Value) {
        self.waits = true;
        self.add(
            "PermissionRequest",
            json!({"tool_name": tool, "tool_input": input}),
        );
    }

    /// Logs `event` when the session still reads as waiting on what this logged.
    fn answered(&mut self, event: &str) {
        if std::mem::take(&mut self.waits) && self.last_is("PermissionRequest") {
            self.add(event, json!({}));
        }
    }

    /// Whether the last event is `event`.
    fn last_is(&self, event: &str) -> bool {
        crate::hooks::events::read_tail(&self.events, &self.id, Some(64 * 1024))
            .and_then(|events| events.last().map(|e| e["event"] == event))
            .unwrap_or(false)
    }

    fn add(&self, event: &str, payload: Value) {
        let home = crate::profile::context::home();
        let payload =
            crate::shared::text::redact::payload(&payload, &home, &self.secrets, Some(200));
        let line = json!({
            "at": crate::shared::state::now_iso(),
            "agent": if self.codex { "codex" } else { "antigravity" },
            "event": event,
            "mesaSessionId": self.id,
            "payload": payload,
        });
        let line: Map<String, Value> = line.as_object().cloned().unwrap_or_default();
        // The journal has it too: a log that cannot be written does not stop the turn.
        let _ = crate::hooks::events::append(&self.events, &self.id, &line);
    }
}
