//! A Structured session's chat (sessions/host/live-chat.ts `liveChat`, ADR-0029): its
//! transcript's chat with its journal folded in (sessions/native/stream-chat.ts for Claude's
//! stream-json, codex-stream-chat.ts for Codex's app-server events) and merged with it
//! (chat_merge.rs), and the prompt Claude suggests next. `None` is unsure.

mod updates;

use std::collections::HashSet;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agents::reading::codex_command;
use crate::agents::reading::turns::{
    Event, HUNK_LINES, Inspection, Step, StepKind, first_line_of, in_folder, keep,
};
use crate::cli::dispatch::Call;
use crate::cli::output::fail;
use crate::sessions::host::chat_merge::{History, Hosted, beside, merge};
use crate::shared::formats::schema::js_trim;

/// StreamChat: finished items, the run in progress, the reply streaming, the command waiting on
/// its output, the fold's count and the folder steps name files against.
#[derive(Clone, Default)]
struct Stream {
    hosted: Hosted,
    suggestion: Option<String>,
    last_uuid: Option<String>,
    items: Vec<Value>,
    run: Vec<Step>,
    /// The runs closed with a call still going, each with its item and time: its result comes later,
    /// as a message sent mid-turn closes the run around it.
    going: Vec<(usize, Vec<Step>, String)>,
    /// The steps already in the chat: an agent may name one again.
    begun: HashSet<String>,
    live: String,
    thought: Option<String>,
    command: Option<usize>,
    seq: usize,
    cwd: String,
    stats: crate::agents::reading::turn_stats::TurnStats,
    turn_start: usize,
}

impl Stream {
    /// closeRun: the open run closed into an item.
    fn close_run(&mut self, at: &str) {
        let steps: Vec<&Step> = self.run.iter().collect();
        if let Some(run) = crate::sessions::native::chat::chat_run(&steps, Some(at)) {
            let steps = std::mem::take(&mut self.run);
            if steps.iter().any(|s| s.status == "running") {
                self.going.push((self.items.len(), steps, at.to_owned()));
            }
            self.items.push(run);
        }
    }

    /// A step the open run starts, once.
    fn begin(&mut self, step: Step) {
        if self.begun.insert(step.id.clone()) {
            self.run.push(step);
        }
    }

    /// What `change` does to the steps still in hand, the closed runs' items read again.
    fn change(&mut self, mut change: impl FnMut(&mut Step) -> Option<()>) -> Option<()> {
        self.run.iter_mut().try_for_each(&mut change)?;
        for (item, steps, at) in &mut self.going {
            steps.iter_mut().try_for_each(&mut change)?;
            let steps: Vec<&Step> = steps.iter().collect();
            self.items[*item] = crate::sessions::native::chat::chat_run(&steps, Some(at))?;
        }
        Some(())
    }

    /// A call's result, in the run that has it.
    fn finish(&mut self, id: &str, failed: bool, output: &str, at: &str) -> Option<()> {
        self.change(|step| {
            crate::agents::reading::turns::finish(step, id, failed, output, Some(at))
        })
    }

    /// add: one more message, numbered by the fold.
    fn add(&mut self, at: &str, text: &str, from: &str) {
        let id = format!("stream:{}", self.seq);
        let mut item = crate::sessions::native::chat::message(&id, Some(at), text, from);
        // The stream's order: at, text, from, id.
        if let Some(object) = item.as_object_mut() {
            let id = object.shift_remove("id");
            object.extend(id.map(|id| ("id".to_owned(), id)));
        }
        self.items.push(item);
        self.seq += 1;
    }

    /// streamChatSent: a prompt, or a slash command whose output follows.
    fn sent(&mut self, text: &str, at: &str) {
        self.close_run(at);
        if self.stats.started.is_none() {
            self.stats.start(at);
        }
        let command = text.starts_with('/');
        self.add(at, text, if command { "command" } else { "you" });
        if command {
            self.command = Some(self.items.len() - 1);
        }
    }

    /// withCommand: the waiting command item with `key` set; its output read as a report too
    /// when the command has one (`/usage`).
    fn with_command(&mut self, key: &str, value: Value) {
        if let Some(item) = self.command.and_then(|c| self.items.get_mut(c))
            && item["from"] == "command"
        {
            let command = item["text"].as_str().unwrap_or_default();
            let report = (key == "output")
                .then(|| crate::usage::limits::plan_usage::command_report(command, value.as_str()?))
                .flatten();
            if let Some(report) = report {
                item["usage"] = report;
            }
            item[key] = value;
        }
    }

    /// endStreamChatTurn: nothing live or running any more.
    fn end_turn(&mut self, at: &str, text: &str, error: bool, turns: Option<f64>) {
        self.change(|step| {
            if step.status == "running" {
                step.status = if matches!(step.kind, StepKind::Thought { .. }) {
                    "done"
                } else {
                    "failed"
                };
            }
            Some(())
        });
        self.close_run(at);
        if !js_trim(&self.live).is_empty() {
            let live = std::mem::take(&mut self.live);
            self.add(at, &live, "agent");
        }
        self.live.clear();
        let waiting = self.command.and_then(|c| self.items.get(c));
        if let Some(item) = waiting.filter(|i| i["from"] == "command") {
            let unanswered = item.get("output").is_none();
            if unanswered && turns == Some(0.0) && !text.is_empty() {
                self.with_command("output", json!(text));
            }
            if error {
                self.with_command("error", json!(true));
            }
        }
        self.thought = None;
        self.going.clear();
    }

    /// foldStreamEvent: one of Claude's stream events.
    fn claude(&mut self, e: &Value, at: &str) -> Option<()> {
        if e["sidechain"] == true {
            return Some(());
        }
        // It can start a turn by itself, as when a task it left in the background ends.
        if matches!(e["type"].as_str(), Some("delta" | "assistant")) && self.stats.started.is_none()
        {
            self.stats.start(at);
        }
        match e["type"].as_str() {
            Some("delta") if e["kind"] == "text" => self.live.push_str(e["text"].as_str()?),
            Some("delta") if e["kind"] == "thinking" => {
                let id = self
                    .thought
                    .get_or_insert_with(|| format!("stream:{}:thought:{}", self.seq, e["index"]))
                    .clone();
                self.thinking(&id, e["text"].as_str()?, at, false)?;
            }
            Some("assistant") => {
                for (index, block) in e["content"].as_array()?.iter().enumerate() {
                    if block["type"] == "text" {
                        self.live.clear();
                        self.close_run(at);
                        let text = block["text"].as_str()?;
                        if e["synthetic"] == true && self.command.is_some() {
                            self.with_command("output", json!(text));
                        } else {
                            self.add(at, text, "agent");
                        }
                        continue;
                    }
                    let Some(raw) = raw(block) else { continue };
                    let prefix = format!("stream:{}:{index}", self.seq);
                    let events = crate::agents::reading::turns::block_events(
                        Some("assistant"),
                        &[raw],
                        &self.cwd,
                        &prefix,
                    )?;
                    for event in events {
                        if let Event::Start(mut step) = event {
                            if let StepKind::Thought { text } = &step.kind {
                                let id = self
                                    .thought
                                    .take()
                                    .unwrap_or_else(|| format!("{prefix}:thought"));
                                self.thinking(&id, text, at, true)?;
                            } else {
                                step.at = Some(at.into());
                                self.begin(step);
                            }
                        }
                    }
                }
                self.seq += 1;
            }
            Some("user") => {
                let blocks: Vec<Value> = e["content"].as_array()?.iter().filter_map(raw).collect();
                for event in crate::agents::reading::turns::block_events(
                    Some("user"),
                    &blocks,
                    &self.cwd,
                    "",
                )? {
                    if let Event::Result { id, failed, output } = event {
                        self.finish(&id, failed, &output, at)?;
                    }
                }
            }
            Some("result") => {
                let turns = e.get("turns").and_then(Value::as_f64);
                let error = e["isError"] == true;
                self.end_turn(at, e["result"].as_str().unwrap_or(""), error, turns);
            }
            _ => {}
        }
        Some(())
    }

    /// foldCodexEvent: one of Codex's app-server events.
    fn codex(&mut self, e: &Value, at: &str) -> Option<()> {
        match e["type"].as_str() {
            Some("delta") if e["kind"] == "text" => self.live.push_str(e["text"].as_str()?),
            Some("delta") if e["kind"] == "reasoning" => {
                self.thinking(e["itemId"].as_str()?, e["text"].as_str()?, at, false)?
            }
            Some("delta") if e["kind"] == "output" => {
                self.output(e["itemId"].as_str()?, e["text"].as_str()?, at)?
            }
            Some("item_started") => self.started(&e["item"], at)?,
            Some("item_completed") => self.completed(&e["item"], at)?,
            Some("turn_completed") => {
                let failed = e["status"] == "failed";
                self.end_turn(at, "", failed, None);
                if let Some(error) = e["error"].as_str().filter(|s| failed && !s.is_empty()) {
                    self.add(at, error, "agent");
                }
            }
            _ => {}
        }
        Some(())
    }

    /// started: an item's steps in the run, once each.
    fn started(&mut self, item: &Value, at: &str) -> Option<()> {
        let id = item["id"].as_str()?;
        let tool = |kind, name: String, target: String| {
            vec![Step {
                id: id.to_owned(),
                status: "running",
                kind: StepKind::Tool {
                    kind,
                    name,
                    target,
                    output: String::new(),
                },
                inspect: Inspection::input(match kind {
                    "command" => &item["command"],
                    "web" => &item["query"],
                    _ => &item["arguments"],
                }),
                at: Some(at.into()),
            }]
        };
        let text = |k: &str| item[k].as_str().unwrap_or("");
        let steps = match item["kind"].as_str() {
            Some("commandExecution") => {
                let command = codex_command::of_line(text("command"));
                tool("command", "shell".into(), first_line_of(&command))
            }
            Some("fileChange") => item["changes"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(at, change)| {
                    change_edit(
                        if at > 0 {
                            format!("{id}:{at}")
                        } else {
                            id.to_owned()
                        },
                        change,
                        &self.cwd,
                    )
                })
                .collect(),
            Some("mcpToolCall") => tool(
                "other",
                format!("mcp__{}__{}", text("server"), text("tool")),
                String::new(),
            ),
            Some("webSearch") => tool("web", "web_search".into(), first_line_of(text("query"))),
            _ => Vec::new(),
        };
        for mut step in steps {
            step.at = Some(at.into());
            self.begin(step);
        }
        Some(())
    }

    fn completed(&mut self, item: &Value, at: &str) -> Option<()> {
        let id = item["id"].as_str()?;
        let text = item["text"].as_str().unwrap_or("");
        match item["kind"].as_str() {
            // What it says mid-turn (`phase` commentary) is a message too, as Claude's is.
            // A plan is what its Plan mode says in the end.
            Some("agentMessage") => {
                self.live.clear();
                if js_trim(text).is_empty() {
                    return Some(());
                }
                self.close_run(at);
                self.add(at, text, "agent");
            }
            Some("reasoning") => {
                self.thinking(id, text, at, true)?;
            }
            Some("contextCompaction") => self.with_command("output", json!("Context compacted")),
            kind => {
                self.started(item, at)?;
                let status = item["status"].as_str();
                let failed = matches!(status, Some("failed" | "declined"))
                    || (kind == Some("commandExecution")
                        && item["exitCode"].as_f64().is_some_and(|c| c != 0.0))
                    || (kind == Some("mcpToolCall")
                        && item["error"].as_str().is_some_and(|e| !e.is_empty()));
                let output = match kind {
                    Some("commandExecution") => item["output"].as_str().unwrap_or(""),
                    Some("mcpToolCall") => item["error"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .or(item["output"].as_str())
                        .unwrap_or(""),
                    _ => "",
                };
                self.finish(id, failed, output, at)?;
            }
        }
        Some(())
    }

    /// streamChatItems: finished items, the run in progress and the reply streaming.
    fn into_snapshot(self) -> Snapshot {
        let mut items = self.items;
        let steps: Vec<&Step> = self.run.iter().collect();
        items.extend(crate::sessions::native::chat::chat_run(&steps, None));
        if !self.live.is_empty() {
            let id = format!("stream:{}", self.seq);
            items.push(json!({"id": id, "at": null, "text": self.live, "from": "agent", "streaming": true}));
        }
        if let (Some(first), Some(started)) = (items.get_mut(self.turn_start), self.stats.started) {
            first["turnStartedAt"] = json!(crate::shared::state::iso(started));
        }
        // What the agent says splits a turn's steps into runs: the newest stay open across them.
        crate::sessions::native::work::show_newest(
            items[self.turn_start..]
                .iter_mut()
                .filter_map(|item| item.get_mut("steps")?.as_array_mut())
                .flatten(),
        );
        Snapshot {
            items,
            hosted: self.hosted,
            suggestion: self.suggestion,
        }
    }
}

/// The transcript's raw block a stream block stands for, so the steps' ids match.
fn raw(block: &Value) -> Option<Value> {
    let mut out = Map::new();
    let mut put = |k: &str, v: Option<&Value>| {
        if let Some(v) = v.filter(|v| !v.is_null()) {
            out.insert(k.to_owned(), v.clone());
        }
    };
    match block["type"].as_str()? {
        "tool_use" => {
            put("type", Some(&json!("tool_use")));
            put("id", block.get("id"));
            put("name", block.get("name"));
            put("input", block.get("input"));
        }
        "thinking" => {
            put("type", Some(&json!("thinking")));
            put("thinking", block.get("text"));
        }
        "tool_result" => {
            put("type", Some(&json!("tool_result")));
            put("tool_use_id", block.get("toolUseId"));
            put("is_error", block.get("isError"));
            put("content", block.get("content"));
        }
        _ => return None,
    }
    Some(Value::Object(out))
}

/// changeEdit: a file change's diff as an edit, a new file's whole text as added.
fn change_edit(id: String, change: &Value, cwd: &str) -> Step {
    let path = change["path"].as_str().unwrap_or_default();
    let diff = change["diff"].as_str().unwrap_or_default();
    let lines: Vec<&str> = diff
        .split('\n')
        .filter(|l| {
            l.starts_with(['-', '+', ' ']) && !l.starts_with("+++ ") && !l.starts_with("--- ")
        })
        .collect();
    let counted = |sign| lines.iter().filter(|l| l.starts_with(sign)).count();
    let (added, removed, hunk) = if change["change"] == "add" && counted('+') == 0 {
        crate::agents::reading::turns::edit_hunk("", diff)
    } else {
        let hunk = lines
            .iter()
            .take(HUNK_LINES)
            .map(|l| (*l).to_owned())
            .collect();
        (counted('+'), counted('-'), hunk)
    };
    Step {
        id,
        status: "running",
        kind: StepKind::Edit {
            path: in_folder(cwd, path).unwrap_or_else(|| path.to_owned()),
            added,
            removed,
            hunk,
        },
        inspect: Inspection {
            edit_name: Some("fileChange".into()),
            input: keep(diff),
            ..Inspection::default()
        },
        at: None,
    }
}

/// A journal entry: its time, what Mesa sent, or the event the agent printed.
type Entry = (String, Option<Value>, Option<Value>);

/// The chat merged with its journal, and the suggestion.
pub type Folded = (Vec<Value>, Option<String>);

/// journalEntries: each line's time and what Mesa sent or the event the agent printed (as
/// JSON.stringify gives it back); a line that is not JSON is skipped.
fn entries(lines: &[&str]) -> Option<Vec<Entry>> {
    let mut out = Vec::new();
    for line in lines {
        let Some(entry) = crate::shared::formats::js_json::parse_lossy(line) else {
            continue;
        };
        let at = match entry.get("at") {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(s)) => s.clone(),
            Some(_) => return None,
        };
        match (entry.get("sent"), entry.get("event")) {
            (Some(sent), _) if crate::shared::formats::js_json::truthy(sent) => {
                out.push((at, Some(sent.clone()), None))
            }
            (_, Some(event)) => out.push((at, None, Some(event.clone()))),
            _ => {}
        }
    }
    Some(out)
}

fn parse_event(agent: &str, line: &str) -> Option<Value> {
    if agent == "codex" {
        codex_appserver_events::port::parse_app_server_line(line.to_owned()).ok()
    } else {
        claude_stream_events::port::parse_stream_line(line.to_owned()).ok()
    }
}

/// What a message Mesa sent says, with the names of the images sent beside it.
fn said(sent: &Value) -> String {
    let text = sent["text"].as_str().unwrap_or_default().to_owned();
    let images = sent["images"].as_array().into_iter().flatten();
    let images = images.filter_map(|path| Path::new(path.as_str()?).file_name()?.to_str());
    let images: Vec<String> = images.map(|name| format!("Image: {name}")).collect();
    let parts = [text, images.join("\n")];
    parts
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Continue the same fold across writes, including open steps and a streaming reply.
fn append(s: &mut Stream, lines: &[&str], agent: &str) -> Option<()> {
    for (at, sent, event) in entries(lines)? {
        let kind = sent.as_ref().and_then(|s| s["type"].as_str());
        if let Some(sent) = &sent {
            if kind == Some("user") {
                s.suggestion = None;
            }
            let said = said(sent);
            if kind == Some("user") && !said.is_empty() {
                s.sent(&said, &at);
                if let Some(id) = sent.get("sendId") {
                    s.items.last_mut()?["sendId"] = id.clone();
                }
            } else if kind == Some("allow") && agent == "codex" {
                s.answered(sent, &at);
            } else if kind == Some("model") && agent == "claude" {
                // `/model` (claude answers its control request, not the chat), then `/effort`.
                if let Some(model) = sent["model"].as_str() {
                    let started = s.stats.started;
                    s.sent(&format!("/model {model}"), &at);
                    s.command = None;
                    // It is no turn: claude answers nothing in the chat.
                    s.stats.started = started;
                }
                if let Some(effort) = sent["effort"].as_str() {
                    s.sent(&format!("/effort {effort}"), &at);
                }
            }
        } else if let Some(event) = event {
            let raw = crate::shared::formats::js_json::compact(&event);
            let mut e = parse_event(agent, &raw)?;
            if agent != "claude" {
                s.hosted.push(&at, &raw);
            } else {
                match e["type"].as_str() {
                    Some("init") => s.suggestion = None,
                    Some("suggestion") => {
                        let text = js_trim(e["text"].as_str()?);
                        s.suggestion = (!text.is_empty()).then(|| text.to_owned());
                    }
                    _ => {}
                }
            }
            s.facts(&event, &e, &at);
            if e["item"]["kind"] == "mcpToolCall" {
                let call = &event["params"]["item"];
                e["item"]["arguments"] = call["arguments"].clone();
                if !call["result"].is_null() {
                    e["item"]["output"] =
                        json!(crate::shared::formats::js_json::compact(&call["result"]));
                }
            }
            if agent == "codex" {
                s.codex(&e, &at)?;
            } else {
                s.claude(&e, &at)?;
            }
            if matches!(e["type"].as_str(), Some("turn_completed" | "result")) {
                let point = match agent {
                    "codex" => event["params"]["turn"]["id"].as_str(),
                    "claude" => s.last_uuid.as_deref(),
                    _ => None,
                };
                if let Some(point) = point.filter(|p| !p.is_empty())
                    && let Some(reply) = s.items[s.turn_start..]
                        .iter_mut()
                        .rev()
                        .find(|m| m["from"] == "agent")
                {
                    reply["forkPoint"] = json!(point);
                }
                s.last_uuid = None;
                s.settle(&at);
            } else if agent == "claude" && e["type"] == "assistant" && e["sidechain"] != true {
                s.last_uuid = event["uuid"].as_str().map(str::to_owned);
            }
        }
    }
    Some(())
}

/// LiveChatDeps.folder of record `r`: the folder its steps name files against; `Err` when
/// refused, printed.
pub fn folder(call: &Call, r: &Map<String, Value>) -> Option<Result<String, ExitCode>> {
    let refused = |(code, message): crate::sessions::start::launch::Refusal| {
        Some(Err(fail(call.json, code, &message)))
    };
    // The record schema requires a project.
    let project = r.get("project").and_then(Value::as_str).unwrap_or_default();
    let dir = if project == crate::sessions::record::store::GENERAL_PROJECT {
        None
    } else {
        if let Err(code) = crate::profile::config::loaded(call) {
            return Some(Err(code));
        }
        match crate::sessions::start::launch::project_dir(call, project)? {
            Ok(dir) => dir,
            Err(refusal) => return refused(refusal),
        }
    };
    match crate::sessions::start::launch::folder_of(r, dir.as_deref()) {
        Ok(folder) => Some(Ok(folder)),
        Err(refusal) => refused(refusal),
    }
}

#[derive(Default)]
pub(crate) struct Journal {
    pub tail: crate::agents::reading::tail::Tail,
    stream: Stream,
}

#[derive(Default)]
pub(crate) struct Snapshot {
    pub hosted: Hosted,
    items: Vec<Value>,
    suggestion: Option<String>,
}

impl Journal {
    pub fn read(&mut self, file: &Path, folder: &str, agent: &str) -> Option<Snapshot> {
        if self.stream.cwd != folder {
            *self = Self::default();
        }
        let update = match self.tail.update(file, agent, u64::MAX) {
            Ok(update) => update,
            Err(error) => {
                *self = Self::default();
                return (error.kind() == std::io::ErrorKind::NotFound).then(Snapshot::default);
            }
        };
        if update.reset {
            self.stream = Stream {
                cwd: folder.to_owned(),
                ..Default::default()
            };
        }
        let text = String::from_utf8_lossy(&update.bytes);
        let lines = super::session::journal_lines(&text);
        if append(&mut self.stream, &lines, agent).is_none() {
            *self = Self::default();
            return None;
        }
        // A valid last entry without a newline is visible, but may still change.
        let mut preview = self.stream.clone();
        let partial = self.tail.partial();
        if !partial.is_empty() {
            append(&mut preview, &[&partial], agent)?;
        }
        Some(preview.into_snapshot())
    }
}

impl Snapshot {
    pub fn fold(self, agent: &str, history: &History) -> Option<Folded> {
        let mut items = if agent == "claude" {
            merge(history.items.clone(), self.items)?
        } else {
            beside(history, self.items)
        };
        crate::sessions::native::chat::identify(&mut items);
        Some((items, self.suggestion))
    }
}

/// `history` with journal `lines` of `agent`'s session merged in, and the suggestion.
pub fn folded(lines: &[&str], folder: &str, agent: &str, history: &History) -> Option<Folded> {
    let mut stream = Stream {
        cwd: folder.to_owned(),
        ..Default::default()
    };
    append(&mut stream, lines, agent)?;
    stream.into_snapshot().fold(agent, history)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn journal_items(lines: &[&str], folder: &str, agent: &str) -> Option<Vec<Value>> {
        let mut stream = Stream {
            cwd: folder.to_owned(),
            ..Default::default()
        };
        append(&mut stream, lines, agent)?;
        Some(stream.into_snapshot().items)
    }

    fn lines(entries: &[String]) -> Vec<&str> {
        entries.iter().map(String::as_str).collect()
    }

    fn event(at: &str, event: Value) -> String {
        json!({"at": format!("2026-12-01T{at}.000Z"), "event": event}).to_string()
    }

    fn sent(at: &str, sent: Value) -> String {
        json!({"at": format!("2026-12-01T{at}.000Z"), "sent": sent}).to_string()
    }

    #[test]
    fn folds_a_command() {
        let lines = [
            r#"{"at":"x","sent":{"type":"user","text":"/usage"}}"#,
            r#"{"at":"y","event":{"type":"result","subtype":"success","is_error":false,"result":"out","num_turns":0}}"#,
        ];
        let items = journal_items(&lines, "/w", "claude").unwrap();
        assert_eq!(items[0]["output"], "out");
        assert_eq!(items[0]["id"], "stream:0");
    }

    #[test]
    fn a_result_reaches_the_step_a_message_came_after() {
        let call = json!({"type": "tool_use", "id": "c1", "name": "Bash", "input": {"command": "mkdir boats"}});
        let asked =
            json!({"type": "assistant", "message": {"role": "assistant", "content": [call]}});
        let denied = json!({"type": "tool_result", "tool_use_id": "c1", "content": "denied", "is_error": true});
        let entries = [
            event("10:00:01", asked.clone()),
            sent("10:00:02", json!({"type": "user", "text": "Leave it"})),
            event(
                "10:00:03",
                json!({"type": "user", "message": {"role": "user", "content": [denied]}}),
            ),
            // Antigravity names a call again when its answer comes.
            event("10:00:04", asked),
        ];
        let items = journal_items(&lines(&entries), "/w", "antigravity").unwrap();
        assert_eq!(items.len(), 2, "{items:?}");
        assert_eq!(items[0]["steps"][0]["status"], "failed");
        assert_eq!(items[1]["text"], "Leave it");
    }

    #[test]
    fn a_turn_keeps_its_newest_steps_open_between_what_claude_says() {
        let says = |block: Value| json!({"type": "assistant", "message": {"role": "assistant", "content": [block]}});
        let mut entries = vec![sent(
            "10:00:00",
            json!({"type": "user", "text": "Paint it"}),
        )];
        for n in 1..=6 {
            let call = json!({"type": "tool_use", "id": format!("c{n}"), "name": "Bash",
                "input": {"command": "ls", "description": format!("Look {n}")}});
            let done =
                json!({"type": "tool_result", "tool_use_id": format!("c{n}"), "content": "ok"});
            let at = format!("10:00:0{n}");
            entries.push(event(&at, says(call)));
            entries.push(event(
                &at,
                json!({"type": "user", "message": {"role": "user", "content": [done]}}),
            ));
            entries.push(event(
                &at,
                says(json!({"type": "text", "text": format!("Saw {n}")})),
            ));
        }
        let open = |entries: &[String]| -> Vec<Value> {
            let items = journal_items(&lines(entries), "/w", "claude").unwrap();
            let steps = items.iter().filter_map(|i| i["steps"].as_array()).flatten();
            steps
                .filter(|s| s["visible"] == true)
                .map(|s| s["purpose"].clone())
                .collect()
        };
        assert_eq!(
            open(&entries),
            ["Look 2", "Look 3", "Look 4", "Look 5", "Look 6"]
        );
        entries.push(event(
            "10:00:09",
            json!({"type": "result", "subtype": "success", "is_error": false, "result": "", "num_turns": 7}),
        ));
        assert!(open(&entries).is_empty());
    }

    #[test]
    fn a_turn_says_when_it_started_until_it_ends() {
        let says = |text: &str| json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": text}]}});
        let done = json!({"type": "result", "subtype": "success", "is_error": false, "result": "", "num_turns": 1, "duration_ms": 9000});
        let started = |entries: &[String]| -> Vec<Value> {
            let items = journal_items(&lines(entries), "/w", "claude").unwrap();
            items
                .iter()
                .filter_map(|i| i.get("turnStartedAt").cloned())
                .collect()
        };
        let mut entries = vec![
            sent("09:00:00", json!({"type": "model", "model": "tern"})),
            sent("10:00:00", json!({"type": "user", "text": "Paint it"})),
            event("10:00:05", says("Painting")),
            sent("10:00:06", json!({"type": "user", "text": "And the mast"})),
        ];
        assert_eq!(started(&entries), ["2026-12-01T10:00:00.000Z"]);
        entries.push(event("10:00:09", done.clone()));
        assert!(started(&entries).is_empty());
        // Woken by a task of its own, with no prompt: both turns keep their time.
        entries.push(event("12:00:00", says("The coat is dry")));
        assert_eq!(started(&entries), ["2026-12-01T12:00:00.000Z"]);
        entries.push(event("12:00:09", done));
        let mut items = journal_items(&lines(&entries), "/w", "claude").unwrap();
        crate::sessions::native::chat::identify(&mut items);
        let closed = items.iter().filter(|i| i["footer"]["elapsedMs"] == 9000);
        assert_eq!(closed.count(), 2);
    }

    #[test]
    fn a_blank_codex_message_is_none() {
        let item = json!({"type": "agentMessage", "id": "m", "phase": "commentary", "text": " "});
        let entry = event(
            "10:00:01",
            json!({"method": "item/completed", "params": {"item": item}}),
        );
        assert!(journal_items(&[&entry], "/w", "codex").unwrap().is_empty());
    }

    #[test]
    fn a_codex_command_is_the_command_itself() {
        let item = json!({"type": "commandExecution", "id": "exec-1", "status": "completed",
            "command": "/bin/zsh -lc \"touch tide.txt && ls\"", "exitCode": 0, "aggregatedOutput": ""});
        let entries = [
            event(
                "10:00:00",
                json!({"method": "item/started", "params": {"item": item}}),
            ),
            event(
                "10:00:01",
                json!({"method": "item/completed", "params": {"item": item}}),
            ),
        ];
        let items = journal_items(&lines(&entries), "/w", "codex").unwrap();
        assert_eq!(items[0]["steps"].as_array().unwrap().len(), 1);
        assert_eq!(items[0]["steps"][0]["line"], "shell touch tide.txt && ls");
        assert_eq!(items[0]["steps"][0]["status"], "done");
    }

    #[test]
    fn a_message_names_the_images_sent_with_it() {
        let images = json!(["/w/tide chart.png"]);
        let entries = [sent(
            "10:00:00",
            json!({"type": "user", "text": "Read it", "images": images}),
        )];
        let items = journal_items(&lines(&entries), "/w", "codex").unwrap();
        assert_eq!(items[0]["text"], "Read it\n\nImage: tide chart.png");
    }

    #[test]
    fn a_plan_to_start_on_is_in_its_prompt() {
        let asked = r#"{"at":"x","event":{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"ExitPlanMode","input":{"plan":"Paint the boat"}}}}"#;
        let prompt = |line: &str| {
            crate::sessions::host::structured::journal_prompt(&[line], "s", "claude")
                .unwrap()
                .unwrap()
        };
        assert_eq!(prompt(asked)["plan"], "Paint the boat");
        assert!(
            prompt(&asked.replace("ExitPlanMode", "Write"))
                .get("plan")
                .is_none()
        );
    }

    #[test]
    fn an_edit_to_allow_is_in_its_prompt() {
        let asked = |tool: &str, input: Value| {
            let line = json!({"at": "x", "event": {"type": "control_request", "request_id": "r1",
                "request": {"subtype": "can_use_tool", "tool_name": tool, "input": input}}})
            .to_string();
            crate::sessions::host::structured::journal_prompt(&[&line], "s", "claude")
                .unwrap()
                .unwrap()
        };
        let notes = |tool: &str, input: Value| asked(tool, input)["edit"]["notes"].clone();
        let edit = json!({"file_path": "/w/a.py", "old_string": "x\ny", "new_string": "x\nz"});
        let prompt = asked("Edit", edit.clone());
        assert_eq!(prompt["summary"], "/w/a.py");
        assert_eq!(
            prompt["edit"],
            json!({"hunk": [" x", "-y", "+z"], "notes": []})
        );
        let mut every = edit;
        every["replace_all"] = json!(true);
        let several = json!({"file_path": "/w/a.py", "edits": [every.clone()]});
        assert_eq!(
            notes("Edit", every),
            json!(["Replaces every match in the file."])
        );
        assert_eq!(
            notes("MultiEdit", several),
            json!(["Some of these replace every match in the file."])
        );
        let long = json!({"file_path": "/w/a.py", "content": "x\n".repeat(2004)});
        assert_eq!(
            notes("Write", long),
            json!([
                "This becomes the whole file. Anything already in it is replaced.",
                "Changed lines not shown: 5."
            ])
        );
        for (tool, input) in [
            ("Bash", json!({"command": "ls"})),
            (
                "NotebookEdit",
                json!({"notebook_path": "/w/a.ipynb", "new_source": ""}),
            ),
        ] {
            assert!(asked(tool, input).get("edit").is_none());
        }
    }
}
