//! Antigravity's Agent Client Protocol server (`agy acp`, JSON-RPC 2.0 lines on stdio) for a
//! Structured session (ADR-0045): what it says, turned into the lines Claude Code's stream-json
//! would have, so the journal, the chat, the prompts and the controls read one format; and what
//! Mesa asks of it. It holds no process: agents/runner.rs writes what this gives it.

use std::collections::{HashMap, VecDeque};

use serde_json::{Value, json};

use crate::agents::antigravity::lines::{model_and_effort, tool};
use crate::agents::antigravity::questions::{Filled, Form, declined};
use crate::agents::only_reads::OnlyReads;
use crate::agents::unasked::Unasked;
use crate::bots::advisor::only_reads::ONLY_READS;

/// The conversation, and what it starts with; an unset one is Antigravity's own.
#[derive(Clone, Default)]
pub struct Start {
    pub cwd: String,
    pub resume: Option<String>,
    /// Go on in a copy of `resume`, which stays as it is.
    pub fork: bool,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub mode: Option<String>,
    /// The commands it runs with no one asked.
    pub unasked: Unasked,
    /// Of a bot that only reads: what it may do, and nobody is asked for more.
    pub only_reads: Option<OnlyReads>,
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

/// A permission it waits for: its request's id, and the options that answer it, null for one it
/// does not offer.
struct Permission {
    rpc: Value,
    once: Value,
    always: Value,
    deny: Value,
}

/// A tool call in the journal, and whether its result is too.
struct Call {
    id: String,
    ended: bool,
    /// What the person's answer made of it, and whether that failed it.
    answered: Option<(String, bool)>,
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
    /// The messages not sent yet, as the blocks of a prompt.
    waiting: VecDeque<Vec<Value>>,
    /// The settings not asked for yet, and whether one is: Antigravity answers requests side by side, so
    /// two at once undo each other.
    unset: VecDeque<(&'static str, String)>,
    setting: bool,
    /// The permission requests not answered yet, by the id Mesa gives them.
    prompts: HashMap<String, Permission>,
    /// The questions not answered yet.
    forms: Vec<Form>,
    /// The requests its form was declined without, which nothing waits on now.
    withdrawn: Vec<String>,
    /// The reply and the thought streaming.
    text: String,
    thought: String,
    /// The turn's tool calls.
    calls: Vec<Call>,
    /// The slash commands it takes, once it has said them.
    commands: Option<Vec<Value>>,
    model: Option<String>,
    effort: Option<String>,
    mode: Option<String>,
    /// The models it offers and the levels of the one it runs, as last said.
    models: Value,
    efforts: Value,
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

fn answered(rpc: &Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": rpc, "result": result})
}

/// The images at `paths` and `text` as a prompt's blocks; one that does not read is said in the text.
fn blocks(text: &str, paths: &[String]) -> Vec<Value> {
    let mut blocks = Vec::new();
    let mut text = text.to_owned();
    for path in paths {
        match crate::sessions::input::image::read_image(path) {
            Ok((bytes, mime)) => blocks.push(json!({"type": "image", "mimeType": mime,
                "data": crate::shared::formats::base64url::standard(&bytes)})),
            Err(failure) => {
                text.push_str(&format!(
                    "\n\n({path} is not attached: {})",
                    failure.message
                ));
            }
        }
    }
    blocks.push(json!({"type": "text", "text": text}));
    blocks
}

fn tool_result(id: &str, output: &str, failed: bool) -> Value {
    json!({"type": "user", "message": {"role": "user", "content": [{
        "type": "tool_result", "tool_use_id": id, "content": output, "is_error": failed,
    }]}})
}

fn cancelled(rpc: &Value) -> Value {
    answered(rpc, json!({"outcome": {"outcome": "cancelled"}}))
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
            "clientCapabilities": {"elicitation": {"form": {}}},
            "clientInfo": {"name": "mesa", "title": "Mesa", "version": "0"},
        });
        self.request(Asked::Initialize, "initialize", params)
    }

    /// A message with the images at `images`: the next turn, or kept for when this one ends.
    pub fn send(&mut self, message: &str, images: &[String]) -> Vec<Value> {
        self.waiting.push_back(blocks(message, images));
        self.next()
    }

    /// What goes to it now: the next setting, or the next turn once all are set.
    fn next(&mut self) -> Vec<Value> {
        if self.setting {
            return Vec::new();
        }
        let Some((option, value)) = self.unset.pop_front() else {
            return self.next_turn();
        };
        self.setting = true;
        let params = json!({"sessionId": self.session, "configId": option, "value": value});
        vec![self.request(Asked::Setting, "session/set_config_option", params)]
    }

    fn next_turn(&mut self) -> Vec<Value> {
        let Some(session) = self.session.clone().filter(|_| !self.running) else {
            return Vec::new();
        };
        let Some(message) = self.waiting.pop_front() else {
            return Vec::new();
        };
        self.running = true;
        let prompt = json!({"sessionId": session, "prompt": message});
        vec![self.request(Asked::Prompt, "session/prompt", prompt)]
    }

    /// The answer to the request `id`: a question's is in `input`; `always` also allows what is like
    /// it from now on, where the request offers that.
    pub fn allow(&mut self, id: &str, input: &Value, always: bool) -> Vec<Value> {
        let form = self.forms.iter_mut().enumerate();
        let mut form = form.filter_map(|(at, f)| Some((at, f.asks(id)?, f)));
        if let Some((at, question, form)) = form.next() {
            let filled = form.answer(question, input);
            return filled.map_or_else(Vec::new, |filled| self.fill(at, filled));
        }
        self.choose(id, |p| if always { p.always } else { p.once })
    }

    pub fn deny(&mut self, id: &str) -> Vec<Value> {
        match self.forms.iter().position(|f| f.asks(id).is_some()) {
            Some(at) => self.fill(at, declined("Declined")),
            None => self.choose(id, |p| p.deny),
        }
    }

    fn choose(&mut self, id: &str, option: impl FnOnce(Permission) -> Value) -> Vec<Value> {
        let Some(permission) = self.prompts.remove(id) else {
            return Vec::new();
        };
        let rpc = permission.rpc.clone();
        let option = option(permission);
        if option.is_null() {
            return vec![cancelled(&rpc)];
        }
        let outcome = json!({"outcome": "selected", "optionId": option});
        vec![answered(&rpc, json!({"outcome": outcome}))]
    }

    /// Sends the form at `at` back.
    fn fill(&mut self, at: usize, filled: Filled) -> Vec<Value> {
        let form = self.forms.remove(at);
        self.withdrawn.extend(form.open());
        if let Some(call) = self.calls.iter_mut().find(|c| c.id == form.call) {
            call.answered = Some((filled.said, filled.declined));
        }
        vec![answered(&form.rpc, filled.result)]
    }

    /// Stops the turn; what it still asks is cancelled with it, as the protocol wants.
    pub fn interrupt(&mut self) -> Vec<Value> {
        if self.session.is_none() || self.setting && !self.running {
            // The turn that waits for the session or a setting never starts; its end is said once that
            // is there.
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
        send.extend(self.prompts.drain().map(|(_, p)| cancelled(&p.rpc)));
        let forms = self.forms.drain(..);
        send.extend(forms.map(|f| answered(&f.rpc, json!({"action": "cancel"}))));
        send
    }

    /// Its process ended by itself: what the chat shows when it never had a session, as an older Antigravity
    /// has no `agy acp`.
    pub fn ended(&self) -> Vec<Value> {
        match self.session {
            Some(_) => Vec::new(),
            None => did_not_start("Chat needs Antigravity CLI 1.6 or later."),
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
        let wanted = wanted.into_iter();
        self.unset
            .extend(wanted.filter_map(|(option, value)| Some((option, value?))));
        self.next()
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

    /// The session's settings as `options` (configOptions, always all of them) say them, with the
    /// lists that are new; none when nothing changed.
    fn settings(&mut self, options: &Value) -> Option<Value> {
        options.as_array()?;
        let current = |id: &str| {
            let current = &option(options, id)["currentValue"];
            current.as_str().map(str::to_owned)
        };
        // A model may have no levels.
        let effort = current("thought_level");
        let mut changed = effort != self.effort;
        self.effort = effort;
        for (value, held) in [
            (current("model"), &mut self.model),
            (current("mode"), &mut self.mode),
        ] {
            if value.is_some() && value != *held {
                *held = value;
                changed = true;
            }
        }
        let mut now = self.now();
        for (key, id, held) in [
            ("models", "model", &mut self.models),
            ("efforts", "thought_level", &mut self.efforts),
        ] {
            let listed = option(options, id)["options"].as_array().cloned();
            let listed = json!(listed.unwrap_or_default());
            if listed != *held {
                now[key] = listed.clone();
                *held = listed;
                changed = true;
            }
        }
        changed.then_some(now)
    }

    /// Its conversation, as Claude Code's first line says one.
    fn init(&self) -> Value {
        let mut init = json!({"type": "system", "subtype": "init",
            "session_id": self.session, "model": self.model});
        if let Some(commands) = &self.commands {
            let names: Vec<_> = commands.iter().filter_map(|c| c["name"].as_str()).collect();
            init["slash_commands"] = json!(names);
            init["availableCommands"] = json!(commands);
        }
        init
    }

    fn now(&self) -> Value {
        json!({"model": self.model, "effort": self.effort, "mode": self.mode})
    }

    /// One line of its.
    pub fn read(&mut self, line: &str) -> Said {
        let mut said = self.heard(line);
        let gone = self.withdrawn.drain(..);
        let gone = gone.map(|id| json!({"type": "control_cancel_request", "request_id": id}));
        said.events.splice(0..0, gone);
        said
    }

    fn heard(&mut self, line: &str) -> Said {
        let Some(line) = crate::shared::formats::js_json::parse_lossy(line) else {
            return Said::default();
        };
        match (line["method"].as_str(), line.get("id")) {
            (Some("session/update"), _) => Said {
                events: self.update(&line["params"]["update"]),
                ..Said::default()
            },
            (Some("session/request_permission"), Some(id)) => self.permission(id, &line["params"]),
            (Some("elicitation/create"), Some(id)) => self.question(id, &line["params"]),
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

    /// The end of a turn stopped before it was sent, unless another message waits now.
    fn never_started(&mut self) -> Option<Value> {
        (std::mem::take(&mut self.cancelling) && self.waiting.is_empty()).then(|| {
            json!({"type": "result", "subtype": "cancelled",
                "is_error": false, "session_id": self.session})
        })
    }

    fn reply(&mut self, asked: Asked, line: &Value) -> Said {
        let (result, error) = (&line["result"], &line["error"]);
        let refused = !error.is_null();
        match asked {
            Asked::Initialize | Asked::Session if refused => Said {
                events: did_not_start(&reason(error)),
                failed: true,
                ..Said::default()
            },
            Asked::Initialize => {
                let mut params = json!({"cwd": self.start.cwd, "mcpServers": []});
                let method = match &self.start.resume {
                    Some(id) => {
                        params["sessionId"] = json!(id);
                        match self.start.fork {
                            true => "session/fork",
                            false => "session/resume",
                        }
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
                let now = self.settings(&result["configOptions"]);
                let now = now.unwrap_or_else(|| self.now());
                let start = &mut self.start;
                let (model, effort, mode) =
                    (start.model.take(), start.effort.take(), start.mode.take());
                let mut events = vec![self.init(), confirmed(now)];
                events.extend(self.never_started());
                Said {
                    events,
                    send: self.set(model.as_deref(), effort.as_deref(), mode.as_deref()),
                    failed: false,
                }
            }
            Asked::Setting => {
                self.setting = false;
                let event = match refused {
                    true => json!({"type": "control_response",
                        "response": {"subtype": "error", "error": reason(error)}}),
                    false => {
                        let now = self.settings(&result["configOptions"]);
                        confirmed(now.unwrap_or_else(|| self.now()))
                    }
                };
                let mut events = vec![event];
                if !self.running {
                    events.extend(self.never_started());
                }
                Said {
                    events,
                    send: self.next(),
                    failed: false,
                }
            }
            Asked::Prompt => {
                self.running = false;
                self.cancelling = false;
                self.prompts.clear();
                self.forms.clear();
                let mut events = self.flush();
                // One it never said the end of has none coming.
                let open = std::mem::take(&mut self.calls).into_iter();
                events.extend(open.filter(|c| !c.ended).map(|c| {
                    let (output, failed) = c.answered.unwrap_or((String::new(), true));
                    tool_result(&c.id, &output, failed)
                }));
                if refused {
                    events.push(assistant(json!({"type": "text", "text": reason(error)})));
                }
                let count = |key: &str| result["usage"][key].as_f64();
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
                    send: self.next(),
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
                let mut events = match self.text.is_empty() {
                    true => Vec::new(),
                    false => self.flush(),
                };
                let chunk = text(&update["content"]["text"]);
                self.thought.push_str(chunk);
                events.push(json!({"type":"stream_event","event":{
                    "type":"content_block_delta","index":0,
                    "delta":{"type":"thinking_delta","thinking":chunk},
                }}));
                events
            }
            "plan" => vec![json!({"type":"plan","entries":update["entries"]})],
            "tool_call" | "tool_call_update" => self.call(update),
            "available_commands_update" => {
                let Some(listed) = update["availableCommands"].as_array() else {
                    return Vec::new();
                };
                if self.commands.as_ref() == Some(listed) {
                    return Vec::new();
                }
                self.commands = Some(listed.clone());
                // Said with its session, when it has none yet.
                self.session.iter().map(|_| self.init()).collect()
            }
            "config_option_update" => {
                let now = self.settings(&update["configOptions"]);
                now.into_iter().map(confirmed).collect()
            }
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
        if !id.is_empty() && !self.calls.iter().any(|c| c.id == id) {
            self.calls.push(Call {
                id: id.to_owned(),
                ended: false,
                answered: None,
            });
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
            let mut failed =
                status == "failed" || raw["exit_code"].as_i64().is_some_and(|code| code != 0);
            let mut output = output;
            if let Some(call) = self.calls.iter_mut().find(|c| c.id == id) {
                call.ended = true;
                // Antigravity says a question is completed, and neither the answer nor a refusal.
                if let Some((said, declined)) = call.answered.take() {
                    failed |= declined;
                    output = if output.is_empty() { said } else { output };
                }
            }
            events.push(tool_result(id, &output, failed));
        }
        events
    }

    /// A form for the person: a request each question, or declined when a card cannot show it.
    fn question(&mut self, rpc: &Value, params: &Value) -> Said {
        if self.cancelling {
            return Said {
                send: vec![answered(rpc, json!({"action": "cancel"}))],
                ..Said::default()
            };
        }
        let nobody = self.start.only_reads.is_some();
        let Some(form) = Form::of(rpc, params).filter(|_| !nobody) else {
            let refusal = declined(match nobody {
                true => ONLY_READS,
                false => "Mesa cannot show this question",
            });
            let id = text(&params["toolCallId"]);
            if let Some(call) = self.calls.iter_mut().find(|c| c.id == id) {
                call.answered = Some((refusal.said, true));
            }
            return Said {
                send: vec![answered(rpc, refusal.result)],
                ..Said::default()
            };
        };
        let mut events = self.flush();
        events.extend(form.requests());
        self.forms.push(form);
        Said {
            events,
            ..Said::default()
        }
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
        let always = option(&["allow_always"]);
        let permission = Permission {
            rpc: rpc.clone(),
            once: option(&["allow_once"]),
            always: always.clone(),
            deny: option(&["reject_once", "reject_always"]),
        };
        self.prompts.insert(id.clone(), permission);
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
                send: self.allow(&id, &Value::Null, false),
                failed: false,
            };
        }
        // Its hook refused the rest already, and its turn goes on; a denial here ends the turn.
        if let Some(own) = &self.start.only_reads {
            let conversation = self.session.as_deref().unwrap_or_default();
            let may = own.may(conversation, text(&call["name"]), arguments(call), |tool| {
                own.knows(tool)
            });
            if !may && let Some(call) = self.calls.iter_mut().find(|c| call["toolCallId"] == c.id) {
                call.answered = Some((ONLY_READS.to_owned(), true));
            }
            let send = match may {
                true => self.allow(&id, &Value::Null, false),
                false => self.deny(&id),
            };
            return Said {
                events,
                send,
                failed: false,
            };
        }
        let mut request = json!({
            "subtype": "can_use_tool",
            "tool_name": name,
            "tool_use_id": call["toolCallId"],
            "input": input,
        });
        // What makes Mesa offer "Allow always", as Claude Code's suggested rules do.
        if !always.is_null() {
            request["permission_suggestions"] = json!([{"optionId": always}]);
        }
        events.push(json!({"type": "control_request", "request_id": id, "request": request}));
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
mod tests;
