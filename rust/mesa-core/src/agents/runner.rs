//! A Structured session's agent process under `mesa host` (agents/runner.ts, ADR-0029): Claude
//! Code's stream-json (agents/claude/stream/runner.ts), Codex's app-server
//! (agents/codex/appserver/runner.ts) and Antigravity's ACP server (agents/antigravity/acp.rs, whose lines are
//! read as Claude Code's), one long-lived child speaking JSON lines on stdio, each line it prints
//! read with what it signals, and the messages and answers Mesa sends written.

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use serde_json::{Map, Value, json};

use crate::agents::antigravity::acp::{Acp, Start};
use crate::agents::codex;

/// `RunnerSignal`: what `mesa host` shows of one event.
#[derive(Default)]
pub struct Signal {
    pub model: Option<String>,
    pub doing: Option<String>,
    /// The turn is over; a message now starts the next one.
    pub turn_ended: bool,
    /// What the agent said of a turn that ended because it failed.
    pub failed: Option<String>,
    /// The process's running list price, when the agent says one.
    pub cost: Option<f64>,
    /// The conversation's id, when the agent picks it (Codex's thread, Antigravity's session).
    pub session_id: Option<String>,
}

/// `HostLaunch`: the agent's conversation, and its own arguments (the adapters' hostArgs).
pub struct Launch<'a> {
    pub session_id: Option<&'a str>,
    /// Continue `session_id`'s conversation rather than start one.
    pub resume: bool,
    /// The conversation to go on in a copy of; `session_id` is the copy's, when Mesa picks it.
    pub fork_point: Option<&'a str>,
    pub fork: Option<&'a str>,
    pub args: Vec<String>,
    /// Codex's, for a bot: its host runs Mesa's own reads for it (agents/codex/own_reads.rs). In each mode, as a
    /// conversation is given its tools once, when it starts, and its bot can be set to only read later.
    pub own_reads: bool,
    /// What Antigravity's session starts with that `args` cannot say; the conversation and the
    /// folder are filled in here.
    pub acp: Start,
}

/// A message to an agent: its words, and the image files it is given with them.
#[derive(Clone, Default)]
struct Message {
    text: String,
    images: Vec<String>,
}

impl Message {
    /// Codex's input items, the images first.
    fn input(&self) -> Value {
        let images = self.images.iter();
        let mut items: Vec<Value> = images
            .map(|path| json!({"type": "localImage", "path": path}))
            .collect();
        items.push(json!({"type": "text", "text": self.text, "text_elements": []}));
        json!(items)
    }
}

/// Codex's runner state: its thread, the turn running, and what waits on them.
#[derive(Default)]
struct Codex {
    cwd: String,
    own_reads: bool,
    resume: Option<String>,
    /// `resume` is the thread to fork.
    fork: bool,
    fork_point: Option<String>,
    requests: u64,
    thread_id: Option<String>,
    turn_id: Option<String>,
    /// A turn/start is sent and its turn/started not yet read: a message now waits to steer it.
    starting: bool,
    waiting: Vec<Message>,
    /// Each request it waits on Mesa for, by its id's string form.
    awaiting: HashMap<String, Value>,
    /// Each steer by its request id, sent again if Codex refuses it.
    steers: HashMap<String, Message>,
    /// Explicit Chat steers get a verdict instead of an automatic retry.
    verdicts: HashMap<String, std::sync::mpsc::Sender<bool>>,
    /// The model, effort, approval policy and sandbox the next turn starts with.
    overrides: Map<String, Value>,
    /// The model and effort its thread opened with, which a collaboration mode has to name.
    opened: (Value, Value),
    /// Whether it plans; none until it first did, as Codex keeps the mode it was last given.
    plans: Option<bool>,
    /// What Mesa itself tells the chat next: a request it declined, or why no thread opened.
    told: Option<String>,
    /// No thread opened: there is nothing to go on with.
    unopened: bool,
}

struct PendingCatalog {
    conversation: Option<String>,
    received: std::sync::mpsc::Sender<()>,
}

/// `AgentRunner`: one agent process; `None` stdin is a child that never started.
pub struct Runner {
    codex: Option<Mutex<Codex>>,
    acp: Option<Mutex<Acp>>,
    /// Claude's control requests so far (`mesa-<n>`).
    controls: Mutex<u64>,
    catalogs: Mutex<HashMap<String, PendingCatalog>>,
    /// Who waits for Claude's connectors, by request id.
    connectors: Mutex<HashMap<String, std::sync::mpsc::Sender<Value>>>,
    stdin: Mutex<Option<ChildStdin>>,
    child: Mutex<Option<Child>>,
    pid: Option<u32>,
    /// Reaped: its pid may name another process now.
    ended: std::sync::atomic::AtomicBool,
    /// Mesa stops it: how it ends is not for the chat.
    stopping: std::sync::atomic::AtomicBool,
}

/// A parser's field, none when it is JS `undefined` or missing.
fn defined(v: &Value) -> Option<&Value> {
    (!v.is_null() && !claude_stream_events::js::is_undefined(v)).then_some(v)
}

/// Starts `agent` in this folder with the process's environment, as the host's spawner does; Codex
/// and Antigravity are sent `initialize` at once. Its lines are read from `watch`.
pub fn start(agent: &str, launch: &Launch) -> Arc<Runner> {
    let codex = agent == "codex";
    let args: Vec<String> = if agent == "antigravity" {
        std::iter::once("acp".to_owned())
            .chain(launch.args.iter().cloned())
            .collect()
    } else if codex {
        // startCodexHost: the thread resumed only when there is one.
        std::iter::once("app-server".to_owned())
            .chain(launch.args.iter().cloned())
            .collect()
    } else {
        // claudeStreamArgs, through startClaudeHost.
        let mut args: Vec<String> = [
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            "--permission-prompt-tool",
            "stdio",
            "--prompt-suggestions",
            "true",
        ]
        .map(str::to_owned)
        .to_vec();
        if let Some(source) = launch.fork {
            args.extend(["--resume", source, "--fork-session"].map(str::to_owned));
            if let Some(point) = launch.fork_point {
                args.extend(["--resume-session-at", point].map(str::to_owned));
            }
        }
        if let Some(id) = launch.session_id.filter(|s| !s.is_empty()) {
            let flag = if launch.resume {
                "--resume"
            } else {
                "--session-id"
            };
            args.extend([flag.to_owned(), id.to_owned()]);
        }
        args.extend(launch.args.iter().cloned());
        args
    };
    let (program, _) = crate::agents::command::binary(agent).unwrap_or((agent, ""));
    let mut child = Command::new(program)
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok();
    let stdin = child.as_mut().and_then(|c| c.stdin.take());
    let pid = child.as_ref().map(Child::id);
    let cwd = std::env::current_dir().map_or(String::new(), |d| d.display().to_string());
    let resume = launch
        .session_id
        .filter(|_| launch.resume)
        .filter(|s| !s.is_empty())
        .or(launch.fork)
        .map(str::to_owned);
    let fork = launch.fork.is_some();
    let acp = (agent == "antigravity").then(|| {
        Mutex::new(Acp::new(Start {
            cwd: cwd.clone(),
            resume: resume.clone(),
            fork,
            ..launch.acp.clone()
        }))
    });
    let state = codex.then(|| {
        Mutex::new(Codex {
            cwd,
            own_reads: launch.own_reads,
            resume,
            fork,
            fork_point: launch.fork_point.map(str::to_owned),
            ..Codex::default()
        })
    });
    let runner = Arc::new(Runner {
        codex: state,
        acp,
        controls: Mutex::new(0),
        catalogs: Mutex::default(),
        connectors: Mutex::default(),
        stdin: Mutex::new(stdin),
        child: Mutex::new(child),
        pid,
        ended: std::sync::atomic::AtomicBool::new(false),
        stopping: std::sync::atomic::AtomicBool::new(false),
    });
    if let Some(c) = &runner.codex {
        let mut c = c.lock().unwrap_or_else(|e| e.into_inner());
        let params = json!({
            "clientInfo": {"name": "mesa", "title": "Mesa", "version": "0"},
            "capabilities": {"experimentalApi": true},
        });
        runner.request(&mut c, "initialize", params);
    }
    runner.acp(|acp| vec![acp.open()]);
    runner
}

impl Runner {
    /// One JSON line to the agent's stdin; a child that ended takes none, which is no error.
    fn write(&self, message: &Value) {
        let mut stdin = self.stdin.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(stdin) = stdin.as_mut() {
            let line = format!("{}\n", crate::shared::formats::js_json::compact(message));
            let _ = stdin
                .write_all(line.as_bytes())
                .and_then(|()| stdin.flush());
        }
    }

    /// Codex: a request whose id names its method, so its response is typed on its own.
    fn request(&self, c: &mut Codex, method: &str, params: Value) -> String {
        c.requests += 1;
        let id = format!("{method}#{}", c.requests);
        self.write(&json!({"id": id, "method": method, "params": params}));
        id
    }

    /// Ask this process for metadata only. ACP pushes its whole list on each change.
    pub(crate) fn refresh_commands(&self, conversation: Option<String>) -> Option<()> {
        if self.acp.is_some() {
            return None;
        }
        let id = format!("mesa-commands-{}", crate::shared::state::uuid()?);
        let request = match self.codex() {
            Some(c) => {
                json!({"id": id, "method":"skills/list","params":{"cwds":[c.cwd],"forceReload":true}})
            }
            None => {
                json!({"type":"control_request","request_id":id,"request":{"subtype":"initialize"}})
            }
        };
        let (send, reply) = std::sync::mpsc::channel();
        self.catalogs.lock().ok()?.insert(
            id.clone(),
            PendingCatalog {
                conversation,
                received: send,
            },
        );
        self.write(&request);
        let received = reply.recv_timeout(std::time::Duration::from_secs(2)).ok();
        self.catalogs.lock().ok()?.remove(&id);
        received
    }

    /// For a discovery reply, whether the caller is still waiting. Late replies are private too.
    pub(crate) fn catalog_reply(&self, event: &Value, conversation: Option<&str>) -> Option<bool> {
        let id = if self.codex.is_some() {
            &event["id"]
        } else {
            &event["response"]["request_id"]
        };
        let id = id.as_str().filter(|id| id.starts_with("mesa-commands-"))?;
        let sender = self
            .catalogs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id);
        Some(sender.is_some_and(|s| {
            s.conversation.as_deref() == conversation && s.received.send(()).is_ok()
        }))
    }

    /// Claude: its connectors and their tools now, as some connect late; none when it does not say.
    pub(crate) fn connectors(&self) -> Option<Value> {
        if self.acp.is_some() || self.codex.is_some() {
            return None;
        }
        let id = format!("mesa-connectors-{}", crate::shared::state::uuid()?);
        let (send, reply) = std::sync::mpsc::channel();
        self.connectors.lock().ok()?.insert(id.clone(), send);
        self.write(&json!({"type": "control_request", "request_id": id, "request": {"subtype": "mcp_status"}}));
        let received = reply.recv_timeout(std::time::Duration::from_secs(4)).ok();
        self.connectors.lock().ok()?.remove(&id);
        received
    }

    /// Whether `event` answers `connectors`: it goes to who asked alone, as it can hold keys.
    pub(crate) fn connectors_reply(&self, event: &Value) -> bool {
        // A line with half an emoji in a tool's words comes as its text, and is still the answer.
        let text = event.as_str().filter(|l| l.contains("mesa-connectors-"));
        let read = text.and_then(crate::shared::formats::js_json::parse_lossy);
        let response = &read.as_ref().unwrap_or(event)["response"];
        let id = response["request_id"].as_str();
        let Some(id) = id.filter(|id| id.starts_with("mesa-connectors-")) else {
            return false;
        };
        let mut waiting = self.connectors.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(asker) = waiting.remove(id) {
            let _ = asker.send(response["response"].clone());
        }
        true
    }

    /// Claude: a control request.
    fn control(&self, request: Value) {
        let mut n = self.controls.lock().unwrap_or_else(|e| e.into_inner());
        *n += 1;
        let id = format!("mesa-{n}");
        self.write(&json!({"type": "control_request", "request_id": id, "request": request}));
    }

    /// Claude: the answer to its control request `request_id`.
    fn answer(&self, request_id: &str, response: Value) {
        self.write(&json!({
            "type": "control_response",
            "response": {"subtype": "success", "request_id": request_id, "response": response},
        }));
    }

    fn codex(&self) -> Option<std::sync::MutexGuard<'_, Codex>> {
        Some(
            self.codex
                .as_ref()?
                .lock()
                .unwrap_or_else(|e| e.into_inner()),
        )
    }

    /// Antigravity's: what `act` gives is written; whether this is its runner.
    fn acp(&self, act: impl FnOnce(&mut Acp) -> Vec<Value>) -> bool {
        let Some(acp) = &self.acp else {
            return false;
        };
        // Written under the lock, so its lines go out in the order they were made.
        let mut acp = acp.lock().unwrap_or_else(|e| e.into_inner());
        for message in act(&mut acp) {
            self.write(&message);
        }
        true
    }

    /// A user message; while a turn runs, Claude queues it, Codex steers the turn with it and
    /// Antigravity's waits here for the turn's end.
    pub fn send(&self, text: &str, images: &[String]) {
        if self.acp(|acp| acp.send(text, images)) {
            return;
        }
        match self.codex() {
            Some(mut c) => {
                let (text, images) = (text.to_owned(), images.to_vec());
                self.codex_send(&mut c, Message { text, images });
            }
            None => {
                self.write(&json!({"type": "user", "message": {"role": "user", "content": text}}))
            }
        }
    }

    pub fn steer(&self, text: &str, images: &[String]) -> Option<std::sync::mpsc::Receiver<bool>> {
        let mut c = self.codex()?;
        let input = Message {
            text: text.into(),
            images: images.to_vec(),
        }
        .input();
        let params = json!({"threadId": c.thread_id.as_ref()?, "expectedTurnId":c.turn_id.as_ref()?, "input":input});
        let (send, recv) = std::sync::mpsc::channel();
        let id = self.request(&mut c, "turn/steer", params);
        c.verdicts.insert(id, send);
        Some(recv)
    }

    fn codex_send(&self, c: &mut Codex, message: Message) {
        let Some(thread) = c.thread_id.clone().filter(|_| !c.starting) else {
            return c.waiting.push(message);
        };
        // Its requests take no image: with one, the words go as a message.
        let command = codex::command(&message.text).filter(|_| message.images.is_empty());
        if let Some(turn) = c.turn_id.clone() {
            // A command is a turn of its own, after this one.
            if command.is_some() {
                return c.waiting.push(message);
            }
            let input = message.input();
            let params = json!({"threadId": thread, "expectedTurnId": turn, "input": input});
            let id = self.request(c, "turn/steer", params);
            c.steers.insert(id, message);
            return;
        }
        c.starting = true;
        if let Some((method, mut params)) = command {
            params["threadId"] = json!(thread);
            self.request(c, method, params);
            return;
        }
        let mut params = Map::new();
        params.insert("threadId".into(), json!(thread));
        params.insert("input".into(), message.input());
        params.extend(c.overrides.clone());
        if let Some(plans) = c.plans {
            let set = |key: &str, opened: &Value| c.overrides.get(key).unwrap_or(opened).clone();
            let settings = json!({
                "model": set("model", &c.opened.0),
                "reasoning_effort": set("effort", &c.opened.1),
                "developer_instructions": null,
            });
            let mode = if plans { "plan" } else { "default" };
            let mode = json!({"mode": mode, "settings": settings});
            params.insert("collaborationMode".into(), mode);
        }
        self.request(c, "turn/start", Value::Object(params));
    }

    fn flush(&self, c: &mut Codex) {
        for message in std::mem::take(&mut c.waiting) {
            self.codex_send(c, message);
        }
    }

    /// Codex plans from its next turn, or stops planning; its approval preset stays.
    pub fn set_planning(&self, plans: bool) {
        if let Some(mut c) = self.codex() {
            c.plans = Some(plans);
        }
    }

    /// Answers a permission request by its id; `permissions`, Claude's suggestions or what Codex
    /// remembers, make it "allow always".
    pub fn allow(&self, request_id: &str, input: &Value, permissions: Option<&Value>) {
        let permissions = permissions.filter(|p| p.as_array().is_some_and(|l| !l.is_empty()));
        let always = permissions.is_some();
        if self.acp(|acp| acp.allow(request_id, input, always)) {
            return;
        }
        if let Some(mut c) = self.codex() {
            if let Some(asked) = c.awaiting.remove(request_id) {
                self.write(&codex::requests::accept(&asked, input, always));
            }
            return;
        }
        if crate::agents::one_by_one::is_part(request_id) {
            return;
        }
        let mut response = json!({"behavior": "allow", "updatedInput": input});
        if let Some(list) = permissions {
            response["updatedPermissions"] = list.clone();
        }
        self.answer(request_id, response);
    }

    /// Denies a request; whether the agent hears `message` with it.
    pub fn deny(&self, request_id: &str, message: &str) -> bool {
        if self.acp(|acp| acp.deny(request_id)) {
            return false;
        }
        if let Some(mut c) = self.codex() {
            let Some(asked) = c.awaiting.remove(request_id) else {
                return false;
            };
            let (reply, heard) = codex::requests::decline(&asked, message);
            self.write(&reply);
            return heard;
        }
        self.answer(request_id, json!({"behavior": "deny", "message": message}));
        true
    }

    /// Stops the turn in progress; the process stays up for the next message.
    pub fn interrupt(&self) {
        if self.acp(Acp::interrupt) {
            return;
        }
        let Some(mut c) = self.codex() else {
            return self.control(json!({"subtype": "interrupt"}));
        };
        if let (Some(thread), Some(turn)) = (c.thread_id.clone(), c.turn_id.clone()) {
            self.request(
                &mut c,
                "turn/interrupt",
                json!({"threadId": thread, "turnId": turn}),
            );
        }
    }

    /// Claude (`set_model`, `/effort`) and Antigravity at once, Codex from its next turn.
    pub fn set_model(&self, model: Option<&str>, effort: Option<&str>) {
        if self.acp(|acp| acp.set(model, effort, None)) {
            return;
        }
        let model = model.filter(|m| !m.is_empty());
        let effort = effort.filter(|e| !e.is_empty());
        if let Some(mut c) = self.codex() {
            if let Some(m) = model {
                c.overrides.insert("model".into(), json!(m));
            }
            if let Some(e) = effort {
                c.overrides.insert("effort".into(), json!(e));
            }
            return;
        }
        if let Some(m) = model {
            self.control(json!({"subtype": "set_model", "model": m}));
        }
        // No control request sets effort: the command does, answered by a synthetic reply.
        if let Some(e) = effort {
            let content = format!("/effort {e}");
            self.write(&json!({"type": "user", "message": {"role": "user", "content": content}}));
        }
    }

    /// A Claude permission mode or an Antigravity mode at once, a Codex approval preset
    /// (presets.ts) or its plan mode from its next turn.
    pub fn set_permission_mode(&self, mode: &str) {
        if self.acp(|acp| acp.set(None, None, Some(mode))) {
            return;
        }
        let Some(mut c) = self.codex() else {
            return self.control(json!({"subtype": "set_permission_mode", "mode": mode}));
        };
        if mode == "plan" || c.plans.is_some() {
            c.plans = Some(mode == "plan");
        }
        if let Some((_, policy, sandbox, _)) = crate::agents::permission_modes::CODEX_PRESETS
            .iter()
            .find(|p| p.0 == mode)
        {
            c.overrides.insert("approvalPolicy".into(), json!(policy));
            c.overrides
                .insert("sandboxPolicy".into(), json!({"type": sandbox}));
        }
    }

    /// Ends the process (SIGTERM, as `child.kill()`).
    pub fn stop(&self) {
        self.stopping.store(true, Ordering::SeqCst);
        if let Some(pid) = self.pid.filter(|_| !self.ended.load(Ordering::SeqCst)) {
            crate::shared::process::terminate(pid);
        }
    }

    /// Reads the agent's lines until it ends, each to `on_line` with what it signals, after
    /// Codex's runner acts on it; the thread gives the exit code, none for a signal or no start.
    pub fn watch(
        self: &Arc<Self>,
        mut on_line: impl FnMut(&str, Option<Signal>) + Send + 'static,
    ) -> JoinHandle<Option<i32>> {
        let runner = self.clone();
        let stdout = self
            .child
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
            .and_then(|c| c.stdout.take());
        std::thread::spawn(move || {
            let mut read = |line: &str| {
                if runner.acp.is_some() {
                    return runner.read_acp(line, &mut on_line);
                }
                if runner.codex().is_some()
                    && let Some(asked) = codex::own_reads::asked(line)
                {
                    // Beside the turn, which can still be stopped.
                    let runner = runner.clone();
                    std::thread::spawn(move || runner.write(&codex::own_reads::answered(&asked)));
                    return;
                }
                let signal = runner.read(line);
                on_line(line, signal);
                let told = runner.codex().map(|mut c| (c.told.take(), c.unopened));
                if let Some((Some(said), unopened)) = told {
                    on_line(&said, None);
                    if unopened {
                        runner.stop();
                    }
                }
            };
            if let Some(stdout) = stdout {
                let mut reader = std::io::BufReader::new(stdout);
                let mut bytes = Vec::new();
                while reader.read_until(b'\n', &mut bytes).is_ok_and(|n| n > 0) {
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    bytes.clear();
                    // lineSplitter: a blank line is none; the last one may have no newline.
                    let line = text.strip_suffix('\n').unwrap_or(&text);
                    if !crate::shared::formats::schema::js_trim(line).is_empty() {
                        read(line);
                    }
                }
            }
            if !runner.stopping.load(Ordering::SeqCst) {
                let mut unopened = Vec::new();
                runner.acp(|acp| {
                    unopened = acp.ended();
                    Vec::new()
                });
                runner.tell(&unopened, &mut on_line);
            }
            let mut child = runner.child.lock().unwrap_or_else(|e| e.into_inner());
            *runner.stdin.lock().unwrap_or_else(|e| e.into_inner()) = None;
            let code = child.as_mut()?.wait().ok()?.code();
            runner.ended.store(true, Ordering::SeqCst);
            code
        })
    }

    /// One line of Antigravity's, each line of Claude Code's it stands for to `on_line`; a server
    /// with no session to go on with is stopped, as the others end by themselves.
    fn read_acp(&self, line: &str, on_line: &mut impl FnMut(&str, Option<Signal>)) {
        let mut said = crate::agents::antigravity::acp::Said::default();
        self.acp(|acp| {
            said = acp.read(line);
            std::mem::take(&mut said.send)
        });
        self.tell(&said.events, on_line);
        if said.failed {
            self.stop();
        }
    }

    /// Antigravity's `events`, as Claude Code's lines.
    fn tell(&self, events: &[Value], on_line: &mut impl FnMut(&str, Option<Signal>)) {
        for event in events {
            let line = crate::shared::formats::js_json::compact(event);
            let mut signal = self.read(&line);
            if event["subtype"] == "init" {
                let signal = signal.get_or_insert_default();
                signal.session_id = event["session_id"].as_str().map(str::to_owned);
            }
            on_line(&line, signal);
        }
    }

    /// One line's signal (claudeSignal, codexSignal), Codex's runner tracking it first.
    fn read(&self, line: &str) -> Option<Signal> {
        let Some(mut c) = self.codex() else {
            let e = claude_stream_events::port::parse_stream_line(line.to_owned()).ok()?;
            return claude_signal(&e);
        };
        let e = codex_appserver_events::port::parse_app_server_line(line.to_owned()).ok()?;
        self.track(&mut c, &e, line);
        codex_signal(&e)
    }

    /// codex runner.ts `track`: what the runner itself does on an event.
    fn track(&self, c: &mut Codex, e: &Value, line: &str) {
        let text = |k: &str| e[k].as_str().unwrap_or_default().to_owned();
        match e["type"].as_str().unwrap_or_default() {
            "response" => {
                let method = text("method");
                let ok = e["ok"] == true;
                if method == "initialize" {
                    self.write(&json!({"method": "initialized"}));
                    let cwd = c.cwd.clone();
                    let method = match c.fork {
                        true => "thread/fork",
                        false => "thread/resume",
                    };
                    match c.resume.clone() {
                        Some(thread) => {
                            let mut params = json!({"threadId": thread, "cwd": cwd});
                            if let Some(point) = &c.fork_point {
                                params["lastTurnId"] = json!(point);
                            }
                            self.request(c, method, params)
                        }
                        None => {
                            let mut params = json!({"cwd": cwd});
                            if c.own_reads {
                                params["dynamicTools"] = codex::own_reads::tools();
                            }
                            self.request(c, "thread/start", params)
                        }
                    };
                } else if method == "turn/steer" {
                    if let Some(verdict) = c.verdicts.remove(&text("id")) {
                        let _ = verdict.send(ok);
                        return;
                    }
                    let steered = c.steers.remove(&text("id"));
                    // Refused as the turn ended: the message starts the next one; mid-turn it waits.
                    if let Some(steered) = steered.filter(|_| !ok) {
                        if c.turn_id.is_some() {
                            c.waiting.push(steered);
                        } else {
                            self.codex_send(c, steered);
                        }
                    }
                } else if !ok && codex::opens_thread(&method) {
                    let answer: Value = serde_json::from_str(line).unwrap_or_default();
                    let why = answer["error"]["message"].as_str();
                    let why = why.unwrap_or("it gave no reason");
                    let why = format!("Codex could not open this conversation: {why}");
                    c.told = Some(codex::said("mesa-unopened", &why));
                    c.unopened = true;
                } else if !ok && codex::starts_turn(&method) {
                    c.starting = false;
                    self.flush(c);
                }
            }
            "thread" => {
                c.thread_id = Some(text("threadId"));
                let opened: Value = serde_json::from_str(line).unwrap_or_default();
                let effort = opened["result"]["reasoningEffort"].clone();
                c.opened = (e["model"].clone(), effort);
                let cwd = c.cwd.clone();
                self.request(c, "skills/list", json!({"cwds": [cwd]}));
                self.request(c, "model/list", json!({}));
                self.request(c, "account/rateLimits/read", json!({}));
                self.flush(c);
            }
            "turn_started" => {
                c.turn_id = Some(text("turnId"));
                c.starting = false;
                self.flush(c);
            }
            "turn_completed" => {
                c.turn_id = None;
                c.starting = false;
                self.request(c, "account/usage/read", json!({}));
                self.flush(c);
            }
            "approval" | "server_request" => {
                let asked: Value = serde_json::from_str(line).unwrap_or_default();
                match codex::requests::read(&asked) {
                    Some(codex::requests::Asked::Refused(reply, why)) => {
                        self.write(&reply);
                        let id = format!("mesa-declined-{}", text("requestId"));
                        c.told = Some(codex::said(&id, &why));
                    }
                    Some(_) => {
                        c.awaiting.insert(text("requestId"), asked);
                    }
                    None => {}
                }
            }
            "resolved" => {
                c.awaiting.remove(&text("requestId"));
            }
            _ => {}
        }
    }
}

/// claude/stream/runner.ts `claudeSignal`.
fn claude_signal(e: &Value) -> Option<Signal> {
    let doing = |d: &str| {
        Some(Signal {
            doing: Some(d.to_owned()),
            ..Signal::default()
        })
    };
    match e["type"].as_str()? {
        "init" => {
            let model = e["model"].as_str().filter(|m| !m.is_empty())?;
            Some(Signal {
                model: Some(model.to_owned()),
                ..Signal::default()
            })
        }
        "permission_request" => doing(&format!(
            "waiting for permission: {}",
            e["toolName"].as_str().unwrap_or_default()
        )),
        // The process's running total (measured: it grows turn by turn).
        "result" => Some(Signal {
            doing: Some("idle".into()),
            turn_ended: true,
            failed: (e["isError"] == true)
                .then(|| e["result"].as_str().unwrap_or_default().to_owned()),
            cost: defined(&e["costUsd"]).and_then(Value::as_f64),
            ..Signal::default()
        }),
        "delta" | "assistant" => doing("working"),
        _ => None,
    }
}

/// steps.ts `firstLine`: the first line with anything on it, trimmed.
fn first_line(text: &str) -> &str {
    let line = text
        .split('\n')
        .find(|l| !crate::shared::formats::schema::js_trim(l).is_empty());
    crate::shared::formats::schema::js_trim(line.unwrap_or_default())
}

/// codex/appserver/runner.ts `codexSignal`.
fn codex_signal(e: &Value) -> Option<Signal> {
    let doing = |d: &str| {
        Some(Signal {
            doing: Some(d.to_owned()),
            ..Signal::default()
        })
    };
    let ended = |failed: bool| {
        Some(Signal {
            doing: Some("idle".into()),
            turn_ended: true,
            failed: failed.then(|| e["error"].as_str().unwrap_or_default().to_owned()),
            ..Signal::default()
        })
    };
    match e["type"].as_str()? {
        "thread" => Some(Signal {
            session_id: e["threadId"].as_str().map(str::to_owned),
            model: e["model"]
                .as_str()
                .filter(|m| !m.is_empty())
                .map(str::to_owned),
            ..Signal::default()
        }),
        "approval" => {
            // One line, short: the status is redrawn in place on the window's last line.
            let what = if e["kind"] == "command" {
                let command = defined(&e["command"]).and_then(Value::as_str);
                match first_line(command.unwrap_or_default()) {
                    "" => "a command",
                    line => line,
                }
            } else {
                "a file change"
            };
            let what = crate::vault::map::clip(what, 60);
            doing(&format!("waiting for permission: {what}"))
        }
        "server_request" => doing("waiting for an answer"),
        "turn_completed" => ended(e["status"] == "failed"),
        // A turn Codex refused never completes.
        "response"
            if e["ok"] != true && codex::starts_turn(e["method"].as_str().unwrap_or_default()) =>
        {
            ended(true)
        }
        "turn_started" | "resolved" | "delta" | "item_started" => doing("working"),
        _ => None,
    }
}
