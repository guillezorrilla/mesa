//! Antigravity's Agent Client Protocol server (`agy acp`, JSON-RPC 2.0 lines on stdio) for a
//! Structured session (ADR-0045): what it says, turned into the lines Claude Code's stream-json
//! would have, so the journal, the chat, the prompts and the controls read one format; and what
//! Mesa asks of it. It holds no process: agents/runner.rs writes what this gives it.

use std::collections::{HashMap, HashSet, VecDeque};

use serde_json::{Value, json};

use crate::agents::antigravity_lines::{model_and_effort, tool};
use crate::agents::unasked::Unasked;

/// The conversation, and what it starts with; an unset one is Antigravity's own.
#[derive(Clone, Default)]
pub struct Start {
    pub cwd: String,
    pub resume: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub mode: Option<String>,
    /// The commands it runs with no one asked.
    pub unasked: Unasked,
}

/// What one line of its came to.
#[derive(Default)]
pub struct Said {
    /// As Claude Code's stream-json, for the journal.
    pub events: Vec<Value>,
    /// To write back to it.
    pub send: Vec<Value>,
    /// It has no session to go on with.
    pub failed: bool,
}

/// What a request Mesa sent was for.
enum Asked {
    Initialize,
    Session,
    Setting,
    Prompt,
}

#[derive(Default)]
pub struct Acp {
    start: Start,
    requests: u64,
    asked: HashMap<u64, Asked>,
    session: Option<String>,
    /// A turn runs: a message now waits for its end, as the protocol takes one at a time.
    running: bool,
    /// The turn was cancelled: what it still asks is too.
    cancelling: bool,
    /// Nothing more is to be said of how it ends: it was refused, or Mesa stops it.
    over: bool,
    waiting: VecDeque<String>,
    /// The permission requests not answered yet, by the id Mesa gives them: theirs, and the option
    /// that allows and the one that denies.
    prompts: HashMap<String, (Value, Value, Value)>,
    /// The reply and the thought streaming.
    text: String,
    thought: String,
    /// The tool calls already in the journal.
    calls: HashSet<String>,
    model: Option<String>,
    effort: Option<String>,
    mode: Option<String>,
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// A setting's answer as Claude Code's control response, which sessions/host/controls.rs reads.
fn confirmed(response: Value) -> Value {
    json!({"type": "control_response", "response": {"subtype": "success", "response": response}})
}

fn assistant(block: Value) -> Value {
    json!({"type": "assistant", "message": {"role": "assistant", "content": [block]}})
}

/// What the chat shows of a server with no session to go on with.
fn did_not_start(why: &str) -> Vec<Value> {
    let why = format!("Antigravity did not start: {why}");
    vec![
        assistant(json!({"type": "text", "text": why})),
        json!({"type": "result", "subtype": "error_during_execution", "is_error": true}),
    ]
}

fn option(options: &Value, id: &str) -> Value {
    let mut options = options.as_array().into_iter().flatten();
    options.find(|o| o["id"] == id).cloned().unwrap_or_default()
}

fn cancelled(rpc: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": rpc, "result": {"outcome": {"outcome": "cancelled"}}})
}

/// An error's words, with what the server adds to them.
fn reason(error: &Value) -> String {
    let more = match &error["data"] {
        Value::String(more) => more.as_str(),
        data => text(&data["message"]),
    };
    let message = text(&error["message"]);
    match (message, more) {
        ("", "") => "Antigravity refused it".to_owned(),
        (message, "") => message.to_owned(),
        (message, more) if message.contains(more) => message.to_owned(),
        (message, more) => format!("{message}: {more}"),
    }
}

impl Acp {
    pub fn new(start: Start) -> Acp {
        Acp {
            start,
            ..Acp::default()
        }
    }

    fn request(&mut self, asked: Asked, method: &str, params: Value) -> Value {
        self.requests += 1;
        self.asked.insert(self.requests, asked);
        json!({"jsonrpc": "2.0", "id": self.requests, "method": method, "params": params})
    }

    /// The first line it is sent.
    pub fn open(&mut self) -> Value {
        let params = json!({
            "protocolVersion": 1,
            "clientCapabilities": {},
            "clientInfo": {"name": "mesa", "title": "Mesa", "version": "0"},
        });
        self.request(Asked::Initialize, "initialize", params)
    }

    /// A message: the next turn, or kept for when this one ends.
    pub fn send(&mut self, message: &str) -> Vec<Value> {
        self.waiting.push_back(message.to_owned());
        self.next_turn()
    }

    fn next_turn(&mut self) -> Vec<Value> {
        let Some(session) = self.session.clone().filter(|_| !self.running) else {
            return Vec::new();
        };
        let Some(message) = self.waiting.pop_front() else {
            return Vec::new();
        };
        self.running = true;
        let prompt = json!({"sessionId": session, "prompt": [{"type": "text", "text": message}]});
        vec![self.request(Asked::Prompt, "session/prompt", prompt)]
    }

    pub fn answer(&mut self, id: &str, allow: bool) -> Vec<Value> {
        let Some((rpc, yes, no)) = self.prompts.remove(id) else {
            return Vec::new();
        };
        let option = if allow { yes } else { no };
        if option.is_null() {
            return vec![cancelled(&rpc)];
        }
        let outcome = json!({"outcome": "selected", "optionId": option});
        vec![json!({"jsonrpc": "2.0", "id": rpc, "result": {"outcome": outcome}})]
    }

    /// Stops the turn; what it still asks is cancelled with it, as the protocol wants.
    pub fn interrupt(&mut self) -> Vec<Value> {
        if self.session.is_none() {
            // The turn that waits for the session never starts; its end is said once there is one.
            self.cancelling |= !self.waiting.is_empty();
            self.waiting.clear();
        }
        let Some(session) = self.session.clone().filter(|_| self.running) else {
            return Vec::new();
        };
        self.cancelling = true;
        let mut send = vec![
            json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": session}}),
        ];
        send.extend(self.prompts.drain().map(|(_, (rpc, ..))| cancelled(&rpc)));
        send
    }

    /// Mesa stops it: how it ends is not for the chat.
    pub fn stopping(&mut self) {
        self.over = true;
    }

    /// Its process ended: what the chat shows when it never had a session, as an older Antigravity
    /// has no `agy acp`.
    pub fn ended(&self) -> Vec<Value> {
        match self.over || self.session.is_some() {
            true => Vec::new(),
            false => did_not_start("Chat needs Antigravity CLI 1.6 or later."),
        }
    }

    /// Asks for a setting now, or keeps it for the session that is starting.
    pub fn set(
        &mut self,
        model: Option<&str>,
        effort: Option<&str>,
        mode: Option<&str>,
    ) -> Vec<Value> {
        let own = |v: Option<&str>| v.filter(|v| !v.is_empty()).map(str::to_owned);
        if self.session.is_none() {
            let start = &mut self.start;
            start.model = own(model).or(start.model.take());
            start.effort = own(effort).or(start.effort.take());
            start.mode = own(mode).or(start.mode.take());
            return Vec::new();
        }
        let (model, level) = match own(model) {
            Some(id) => {
                let (model, level) = model_and_effort(&id);
                (Some(model.to_owned()), level.map(str::to_owned))
            }
            None => (None, None),
        };
        // The level after the model, which brings one of its own.
        let wanted = [
            ("model", model),
            ("thought_level", own(effort).or(level)),
            ("mode", own(mode)),
        ];
        let mut send = Vec::new();
        for (option, value) in wanted {
            if let Some(value) = value {
                let params = json!({"sessionId": self.session, "configId": option, "value": value});
                send.push(self.request(Asked::Setting, "session/set_config_option", params));
            }
        }
        send
    }

    /// What was streaming, whole.
    fn flush(&mut self) -> Vec<Value> {
        let mut events = Vec::new();
        let thought = std::mem::take(&mut self.thought);
        if !thought.trim().is_empty() {
            events.push(assistant(json!({"type": "thinking", "thinking": thought})));
        }
        let reply = std::mem::take(&mut self.text);
        if !reply.trim().is_empty() {
            events.push(assistant(json!({"type": "text", "text": reply})));
        }
        events
    }

    /// The session's settings as `options` (configOptions) say them: whether one changed.
    fn settings(&mut self, options: &Value) -> bool {
        let current = |id: &str| {
            let current = &option(options, id)["currentValue"];
            current.as_str().map(str::to_owned)
        };
        let mut changed = false;
        for (value, held) in [
            (current("model"), &mut self.model),
            (current("thought_level"), &mut self.effort),
            (current("mode"), &mut self.mode),
        ] {
            if value.is_some() && value != *held {
                *held = value;
                changed = true;
            }
        }
        changed
    }

    fn now(&self) -> Value {
        json!({"model": self.model, "effort": self.effort, "mode": self.mode})
    }

    /// One line of its.
    pub fn read(&mut self, line: &str) -> Said {
        let Some(line) = crate::shared::js_json::parse_lossy(line) else {
            return Said::default();
        };
        match (line["method"].as_str(), line.get("id")) {
            (Some("session/update"), _) => Said {
                events: self.update(&line["params"]["update"]),
                ..Said::default()
            },
            (Some("session/request_permission"), Some(id)) => self.permission(id, &line["params"]),
            // Mesa said it can do nothing else for it.
            (Some(_), Some(id)) => {
                let error = json!({"code": -32601, "message": "Mesa does not do this"});
                Said {
                    send: vec![json!({"jsonrpc": "2.0", "id": id, "error": error})],
                    ..Said::default()
                }
            }
            (None, Some(id)) => {
                let asked = id.as_u64().and_then(|id| self.asked.remove(&id));
                asked.map_or_else(Said::default, |asked| self.reply(asked, &line))
            }
            _ => Said::default(),
        }
    }

    fn reply(&mut self, asked: Asked, line: &Value) -> Said {
        let (result, error) = (&line["result"], &line["error"]);
        let refused = !error.is_null();
        match asked {
            Asked::Initialize | Asked::Session if refused => {
                self.over = true;
                Said {
                    events: did_not_start(&reason(error)),
                    failed: true,
                    ..Said::default()
                }
            }
            Asked::Initialize => {
                let mut params = json!({"cwd": self.start.cwd, "mcpServers": []});
                let method = match &self.start.resume {
                    Some(id) => {
                        params["sessionId"] = json!(id);
                        "session/resume"
                    }
                    None => "session/new",
                };
                Said {
                    send: vec![self.request(Asked::Session, method, params)],
                    ..Said::default()
                }
            }
            Asked::Session => {
                let id = result["sessionId"].as_str().map(str::to_owned);
                self.session = id.or(self.start.resume.clone());
                self.settings(&result["configOptions"]);
                let start = &mut self.start;
                let (model, effort, mode) =
                    (start.model.take(), start.effort.take(), start.mode.take());
                let mut send = self.set(model.as_deref(), effort.as_deref(), mode.as_deref());
                let mut now = self.now();
                for (key, id) in [("models", "model"), ("efforts", "thought_level")] {
                    now[key] = option(&result["configOptions"], id)["options"].clone();
                }
                let init = json!({"type": "system", "subtype": "init",
                    "session_id": self.session, "model": self.model});
                let mut events = vec![init, confirmed(now)];
                if std::mem::take(&mut self.cancelling) && self.waiting.is_empty() {
                    events.push(json!({"type": "result", "subtype": "cancelled",
                        "is_error": false, "session_id": self.session}));
                }
                send.extend(self.next_turn());
                Said {
                    events,
                    send,
                    failed: false,
                }
            }
            Asked::Setting if refused => Said {
                events: vec![json!({"type": "control_response",
                    "response": {"subtype": "error", "error": reason(error)}})],
                ..Said::default()
            },
            Asked::Setting => {
                self.settings(&result["configOptions"]);
                Said {
                    events: vec![confirmed(self.now())],
                    ..Said::default()
                }
            }
            Asked::Prompt => {
                self.running = false;
                self.cancelling = false;
                self.prompts.clear();
                self.calls.clear();
                let mut events = self.flush();
                if refused {
                    events.push(assistant(json!({"type": "text", "text": reason(error)})));
                }
                let count = |key: &str| result["usage"][key].as_f64().unwrap_or(0.0);
                let subtype = match (refused, text(&result["stopReason"])) {
                    (true, _) => "error_during_execution",
                    (_, "cancelled") => "cancelled",
                    _ => "success",
                };
                events.push(json!({
                    "type": "result",
                    "subtype": subtype,
                    "is_error": refused,
                    "session_id": self.session,
                    "num_turns": 1,
                    "usage": {
                        "input_tokens": count("inputTokens"),
                        "output_tokens": count("outputTokens"),
                        "cache_read_input_tokens": count("cachedReadTokens"),
                        "cache_creation_input_tokens": count("cachedWriteTokens"),
                    },
                }));
                Said {
                    events,
                    send: self.next_turn(),
                    failed: false,
                }
            }
        }
    }

    fn update(&mut self, update: &Value) -> Vec<Value> {
        match text(&update["sessionUpdate"]) {
            "agent_message_chunk" => {
                let said = text(&update["content"]["text"]);
                // Its thought is over once it speaks.
                let mut events = match self.text.is_empty() {
                    true => self.flush(),
                    false => Vec::new(),
                };
                self.text.push_str(said);
                events.push(json!({"type": "stream_event", "event": {
                    "type": "content_block_delta", "index": 0,
                    "delta": {"type": "text_delta", "text": said},
                }}));
                events
            }
            "agent_thought_chunk" => {
                let events = match self.text.is_empty() {
                    true => Vec::new(),
                    false => self.flush(),
                };
                self.thought.push_str(text(&update["content"]["text"]));
                events
            }
            "tool_call" | "tool_call_update" => self.call(update),
            "config_option_update" => match self.settings(&update["configOptions"]) {
                true => vec![confirmed(self.now())],
                false => Vec::new(),
            },
            "current_mode_update" => {
                let mode = update["currentModeId"].as_str().map(str::to_owned);
                if mode.is_none() || mode == self.mode {
                    return Vec::new();
                }
                self.mode = mode;
                vec![confirmed(self.now())]
            }
            _ => Vec::new(),
        }
    }

    /// A tool call, once, and its result.
    fn call(&mut self, call: &Value) -> Vec<Value> {
        let id = text(&call["toolCallId"]);
        let mut events = Vec::new();
        if !id.is_empty() && self.calls.insert(id.to_owned()) {
            events = self.flush();
            let (name, input) = named(call);
            events.push(assistant(
                json!({"type": "tool_use", "id": id, "name": name, "input": input}),
            ));
        }
        let status = text(&call["status"]);
        if matches!(status, "completed" | "failed") {
            let raw = &call["rawOutput"];
            let parts = call["content"].as_array().into_iter().flatten();
            let shown: Vec<&str> = parts
                .filter_map(|c| c["content"]["text"].as_str())
                .collect();
            let output = match raw.as_str().or(raw["output"].as_str()) {
                Some(output) if shown.is_empty() => output.to_owned(),
                _ => shown.join("\n"),
            };
            let failed =
                status == "failed" || raw["exit_code"].as_i64().is_some_and(|code| code != 0);
            events.push(
                json!({"type": "user", "message": {"role": "user", "content": [{
                    "type": "tool_result", "tool_use_id": id, "content": output, "is_error": failed,
                }]}}),
            );
        }
        events
    }

    /// What it may run unasked is allowed here, as its own review asks about that too; the person
    /// is asked for the rest.
    fn permission(&mut self, rpc: &Value, params: &Value) -> Said {
        let call = &params["toolCall"];
        if self.cancelling {
            return Said {
                events: self.call(call),
                send: vec![cancelled(rpc)],
                failed: false,
            };
        }
        let option = |kinds: &[&str]| {
            let options = params["options"].as_array().into_iter().flatten();
            let mut found = options.filter(|o| kinds.contains(&text(&o["kind"])));
            found.next().map_or(Value::Null, |o| o["optionId"].clone())
        };
        // Its ids start again with each process, and the journal outlives one.
        let id = format!(
            "{}:{}",
            text(&call["toolCallId"]),
            rpc.to_string().trim_matches('"')
        );
        let answers = (
            rpc.clone(),
            option(&["allow_once"]),
            option(&["reject_once", "reject_always"]),
        );
        self.prompts.insert(id.clone(), answers);
        let mut events = self.call(call);
        let (name, input) = named(call);
        // Another folder is another project, or another program by the same name.
        let folder = text(&arguments(call)["Cwd"]);
        let command = input["command"]
            .as_str()
            .filter(|_| name == "Bash" && (folder.is_empty() || folder == self.start.cwd));
        if command.is_some_and(|c| self.start.unasked.allows(c)) {
            return Said {
                events,
                send: self.answer(&id, true),
                failed: false,
            };
        }
        events.push(
            json!({"type": "control_request", "request_id": id, "request": {
                "subtype": "can_use_tool",
                "tool_name": name,
                "tool_use_id": call["toolCallId"],
                "input": input,
            }}),
        );
        Said {
            events,
            ..Said::default()
        }
    }
}

fn arguments(call: &Value) -> &Value {
    match &call["rawInput"] {
        Value::Object(_) => &call["rawInput"],
        _ => &call["args"],
    }
}

/// A call's name and input as Claude Code's; one that names no tool is what its title says.
fn named(call: &Value) -> (String, Value) {
    let args = arguments(call);
    match text(&call["name"]) {
        "" => (text(&call["title"]).to_owned(), args.clone()),
        name => tool(name, args),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A server's side: `acp` told `line`, what it says and sends.
    fn told(acp: &mut Acp, line: Value) -> (Vec<Value>, Vec<Value>) {
        let said = acp.read(&line.to_string());
        assert!(!said.failed);
        (said.events, said.send)
    }

    fn options(model: &str, level: &str, mode: &str) -> Value {
        json!([
            {"id": "model", "currentValue": model, "options": [{"value": "gull", "name": "Gull"}]},
            {"id": "thought_level", "currentValue": level, "options": [{"value": "low", "name": "Low"}]},
            {"id": "mode", "currentValue": mode},
        ])
    }

    /// An open session, its first message sent, and that turn's request id.
    fn opened(start: Start) -> (Acp, Vec<Value>, Value) {
        let mut acp = Acp::new(start);
        let first = acp.open();
        assert!(acp.send("Count the boats").is_empty());
        let (_, new) = told(&mut acp, json!({"id": first["id"], "result": {}}));
        let result =
            json!({"sessionId": "s1", "configOptions": options("gull", "high", "default")});
        let (events, send) = told(&mut acp, json!({"id": new[0]["id"], "result": result}));
        assert_eq!(events[0]["session_id"], "s1");
        assert_eq!(events[1]["response"]["response"]["effort"], "high");
        let turn = send.last().unwrap()["id"].clone();
        (acp, [new, send].concat(), turn)
    }

    fn update(kind: &str, more: Value) -> Value {
        let mut update = more;
        update["sessionUpdate"] = json!(kind);
        json!({"method": "session/update", "params": {"sessionId": "s1", "update": update}})
    }

    #[test]
    fn a_resumed_session_gets_its_settings_before_its_first_message() {
        let (_, sent, _) = opened(Start {
            resume: Some("s1".into()),
            model: Some("gull-low".into()),
            mode: Some("auto".into()),
            ..Start::default()
        });
        let did: Vec<_> = sent
            .iter()
            .map(|m| (m["method"].as_str().unwrap(), &m["params"]["value"]))
            .collect();
        let set = "session/set_config_option";
        let expected = [
            ("session/resume", &Value::Null),
            (set, &json!("gull")),
            (set, &json!("low")),
            (set, &json!("auto")),
            ("session/prompt", &Value::Null),
        ];
        assert_eq!(did, expected);
    }

    #[test]
    fn a_turn_reads_as_claude_codes() {
        let (mut acp, _, turn) = opened(Start::default());
        let chunk = |text: &str| json!({"content": {"type": "text", "text": text}});
        assert!(
            told(&mut acp, update("agent_thought_chunk", chunk("Hm")))
                .0
                .is_empty()
        );
        let (spoke, _) = told(&mut acp, update("agent_message_chunk", chunk("Look")));
        assert_eq!(spoke[0]["message"]["content"][0]["thinking"], "Hm");
        assert_eq!(spoke[1]["event"]["delta"]["text"], "Look");
        told(&mut acp, update("agent_message_chunk", chunk("ing")));
        let call = json!({"toolCallId": "t1", "name": "run_command", "status": "in_progress",
            "rawInput": {"CommandLine": "ls"}});
        let (ran, _) = told(&mut acp, update("tool_call", call));
        assert_eq!(ran[0]["message"]["content"][0]["text"], "Looking");
        assert_eq!(ran[1]["message"]["content"][0]["name"], "Bash");
        let done = json!({"toolCallId": "t1", "status": "completed",
            "rawOutput": {"output": "no", "exit_code": 1}});
        let (done, _) = told(&mut acp, update("tool_call_update", done));
        let result = &done[0]["message"]["content"][0];
        assert_eq!(
            (done.len(), &result["is_error"], &result["content"]),
            (1, &json!(true), &json!("no"))
        );
        // A second message waits for the turn's end.
        assert!(acp.send("And the oars").is_empty());
        let (end, next) = told(
            &mut acp,
            json!({"id": turn, "result": {"stopReason": "end_turn"}}),
        );
        assert_eq!(end[0]["subtype"], "success");
        assert_eq!(next[0]["params"]["prompt"][0]["text"], "And the oars");
    }

    #[test]
    fn a_permission_is_answered_once_and_cancelled_with_its_turn() {
        let (mut acp, _, _) = opened(Start::default());
        let ask = json!({"id": "1", "method": "session/request_permission", "params": {
            "toolCall": {"toolCallId": "t1", "name": "write_file",
                "rawInput": {"Path": "/w/a", "Content": "x"}},
            "options": [{"optionId": "yes", "kind": "allow_once"}, {"optionId": "no", "kind": "reject_once"}]}});
        let (events, _) = told(&mut acp, ask.clone());
        let asked = events.last().unwrap();
        assert_eq!(asked["request_id"], "t1:1");
        assert_eq!(asked["request"]["input"]["file_path"], "/w/a");
        let answer = acp.answer("t1:1", false);
        assert_eq!(answer[0]["id"], "1");
        assert_eq!(answer[0]["result"]["outcome"]["optionId"], "no");
        assert!(acp.answer("t1:1", true).is_empty());
        told(&mut acp, ask);
        let stop = acp.interrupt();
        assert_eq!(stop[0]["method"], "session/cancel");
        assert_eq!(stop[1]["result"]["outcome"]["outcome"], "cancelled");
        // One it asks before it hears of the cancel.
        let late = json!({"id": "2", "method": "session/request_permission", "params": {
            "toolCall": {"toolCallId": "t2", "name": "run_command", "rawInput": {"CommandLine": "ls"}},
            "options": [{"optionId": "yes", "kind": "allow_once"}]}});
        let (events, send) = told(&mut acp, late);
        assert_eq!(send[0]["result"]["outcome"]["outcome"], "cancelled");
        assert_eq!(events.last().unwrap()["type"], "assistant");
    }

    #[test]
    fn a_turn_interrupted_before_the_session_opens_ends() {
        let mut acp = Acp::new(Start::default());
        let first = acp.open();
        acp.send("Count the boats");
        assert!(acp.interrupt().is_empty());
        let (_, new) = told(&mut acp, json!({"id": first["id"], "result": {}}));
        let result = json!({"sessionId": "s1"});
        let (events, send) = told(&mut acp, json!({"id": new[0]["id"], "result": result}));
        assert!(send.is_empty());
        assert_eq!(events.last().unwrap()["subtype"], "cancelled");
        assert_eq!(acp.send("And the oars")[0]["method"], "session/prompt");
    }

    #[test]
    fn a_command_it_may_run_unasked_asks_no_one() {
        let (mut acp, _, _) = opened(Start {
            cwd: "/w".into(),
            unasked: Unasked {
                commands: vec!["mesa report"],
                exact: Vec::new(),
            },
            ..Start::default()
        });
        let ask_in = |folder: &str, command: &str| {
            json!({"id": 4, "method": "session/request_permission", "params": {
            "toolCall": {"toolCallId": format!("{folder}{command}"), "name": "run_command",
                "rawInput": {"CommandLine": command, "Cwd": folder}},
            "options": [{"optionId": "yes", "kind": "allow_once"}]}})
        };
        let ask = |command: &str| ask_in("/w", command);
        let elsewhere = told(&mut acp, ask_in("/x", "mesa report done Counted"));
        assert!(elsewhere.1.is_empty());
        let (events, send) = told(&mut acp, ask("mesa report done Counted"));
        assert_eq!(send[0]["result"]["outcome"]["optionId"], "yes");
        assert_eq!(events.last().unwrap()["type"], "assistant");
        let (events, send) = told(&mut acp, ask("mesa report done Counted; rm x"));
        assert!(send.is_empty() && events.last().unwrap()["type"] == "control_request");
    }

    #[test]
    fn what_it_refuses_is_said() {
        let (mut acp, _, _) = opened(Start::default());
        let set = acp.set(Some("tern"), None, None);
        let error = json!({"message": "Invalid params", "data": "no model tern"});
        let (events, _) = told(&mut acp, json!({"id": set[0]["id"], "error": error}));
        assert_eq!(
            events[0]["response"]["error"],
            "Invalid params: no model tern"
        );
        let mut acp = Acp::new(Start::default());
        let first = acp.open();
        let said = acp
            .read(&json!({"id": first["id"], "error": {"message": "Sign in first"}}).to_string());
        assert!(said.failed && said.events[0].to_string().contains("Sign in first"));
        assert!(acp.ended().is_empty());
        let mut old = Acp::new(Start::default());
        old.open();
        assert!(old.ended()[0].to_string().contains("CLI 1.6 or later"));
        old.stopping();
        assert!(old.ended().is_empty());
    }
}
