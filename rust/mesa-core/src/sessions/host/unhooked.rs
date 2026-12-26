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
    /// Codex's requests not answered yet, those its own hook says included.
    asking: Vec<(String, requests::Card)>,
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
            if let Some(requests::Asked::Card(card)) = requests::read(raw) {
                if !requests::hooked(raw) || !self.asking.is_empty() {
                    self.waits = true;
                    self.show_card(&card);
                }
                self.asking.push((id, card));
            }
            return;
        }
        match raw["method"].as_str().unwrap_or_default() {
            "serverRequest/resolved" => {
                let id = super::client::js_string(&raw["params"]["requestId"]);
                self.resolved(&id);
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
                    self.waits = true;
                    self.waiting("AskUserQuestion", input);
                }
            }
            _ => {}
        }
    }

    /// The journal drops a request as soon as Mesa answers it. A later acknowledgement
    /// must not clear the next request, or leave the previous card hidden.
    pub fn resolved(&mut self, id: &str) {
        let active = self.asking.last().is_some_and(|(asked, _)| asked == id);
        self.asking.retain(|(asked, _)| asked != id);
        if active {
            match self.asking.last() {
                Some((_, card)) => self.show_card(card),
                None => self.answered("PostToolUse"),
            }
        }
    }

    fn show_card(&self, card: &requests::Card) {
        match card.tool {
            Some(tool) => self.waiting(tool, json!({"command": card.about})),
            None => self.waiting("AskUserQuestion", json!({"questions": card.questions})),
        }
    }

    fn waiting(&self, tool: &str, input: Value) {
        self.add(
            "PermissionRequest",
            json!({"tool_name": tool, "tool_input": input}),
        );
    }

    /// The person stopped the agent, which drops what it asked in a message; its turn may be over, and
    /// then nothing else says so.
    pub fn interrupted(&mut self) {
        self.asking.clear();
        self.in_message = false;
        self.answered("Interrupt");
    }

    /// Logs `event` when the session still reads as waiting on what this logged.
    fn answered(&mut self, event: &str) {
        // One of its agent's hook names the agent's own session.
        let ours = |e: &Map<String, Value>| {
            e["event"] == "PermissionRequest" && !e.contains_key("agentSessionId")
        };
        if std::mem::take(&mut self.waits) && self.last().is_some_and(|e| ours(&e)) {
            self.add(event, json!({}));
        }
    }

    /// Whether the last event is `event`.
    fn last_is(&self, event: &str) -> bool {
        self.last().is_some_and(|e| e["event"] == event)
    }

    fn last(&self) -> Option<Map<String, Value>> {
        crate::hooks::events::read_tail(&self.events, &self.id, Some(64 * 1024))?.pop()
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
