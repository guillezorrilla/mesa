//! A Structured session's chat (sessions/host/live-chat.ts `liveChat`, ADR-0029): its
//! transcript's chat with its journal folded in (sessions/native/stream-chat.ts for Claude's
//! stream-json, codex-stream-chat.ts for Codex's app-server events) and merged after it
//! (merge-chat.ts), and the prompt Claude suggests next. `None` is unsure.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::fail;
use crate::schema::js_trim;
use crate::turns::{Event, HUNK_LINES, Step, StepKind, first_line_of, keep};

/// StreamChat: finished items, the run in progress, the reply streaming, the command waiting on
/// its output, the fold's count and the folder steps name files against.
struct Stream {
    items: Vec<Value>,
    run: Vec<Step>,
    live: String,
    command: Option<usize>,
    seq: usize,
    cwd: String,
}

impl Stream {
    /// closeRun: the open run closed into an item.
    fn close_run(&mut self, at: &str) {
        let steps: Vec<&Step> = self.run.iter().collect();
        if let Some(run) = crate::chat::chat_run(&steps, Some(at)) {
            self.items.push(run);
            self.run.clear();
        }
    }

    /// add: one more message, numbered by the fold.
    fn add(&mut self, at: &str, text: &str, from: &str) {
        let id = format!("stream:{}", self.seq);
        self.items
            .push(json!({"at": at, "text": text, "from": from, "id": id}));
        self.seq += 1;
    }

    /// streamChatSent: a prompt, or a slash command whose output follows.
    fn sent(&mut self, text: &str, at: &str) {
        self.close_run(at);
        let command = text.starts_with('/');
        self.add(at, text, if command { "command" } else { "you" });
        if command {
            self.command = Some(self.items.len() - 1);
        }
    }

    /// withCommand: the waiting command item with `key` set.
    fn with_command(&mut self, key: &str, value: Value) {
        if let Some(item) = self.command.and_then(|c| self.items.get_mut(c))
            && item["from"] == "command"
        {
            item[key] = value;
        }
    }

    /// endStreamChatTurn: nothing live or running any more.
    fn end_turn(&mut self, at: &str, text: &str, error: bool, turns: Option<f64>) {
        for step in &mut self.run {
            if !matches!(step.kind, StepKind::Thought { .. }) && step.status == "running" {
                step.status = "failed";
            }
        }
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
        self.command = None;
    }

    /// foldStreamEvent: one of Claude's stream events.
    fn claude(&mut self, e: &Value, at: &str) -> Option<()> {
        if e["sidechain"] == true {
            return Some(());
        }
        match e["type"].as_str() {
            Some("delta") if e["kind"] == "text" => self.live.push_str(e["text"].as_str()?),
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
                    let events =
                        crate::turns::block_events(Some("assistant"), &[raw], &self.cwd, &prefix)?;
                    for event in events {
                        if let Event::Start(step) = event {
                            self.run.push(step);
                        }
                    }
                }
                self.seq += 1;
            }
            Some("user") => {
                let blocks: Vec<Value> = e["content"].as_array()?.iter().filter_map(raw).collect();
                for event in crate::turns::block_events(Some("user"), &blocks, &self.cwd, "")? {
                    if let Event::Result { id, failed, output } = event {
                        for step in &mut self.run {
                            crate::turns::finish(step, &id, failed, &output)?;
                        }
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
            Some("item_started") => self.started(&e["item"])?,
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
    fn started(&mut self, item: &Value) -> Option<()> {
        let id = item["id"].as_str()?;
        if self.run.iter().any(|s| s.id == id) {
            return Some(());
        }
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
            }]
        };
        let text = |k: &str| item[k].as_str().unwrap_or("");
        let steps = match item["kind"].as_str() {
            Some("commandExecution") => {
                tool("command", "shell".into(), first_line_of(text("command")))
            }
            Some("fileChange") => item["changes"]
                .as_array()?
                .iter()
                .enumerate()
                .map(|(at, change)| {
                    change_edit(
                        if at > 0 {
                            format!("{id}:{at}")
                        } else {
                            id.to_owned()
                        },
                        change,
                    )
                })
                .collect::<Option<Vec<_>>>()?,
            Some("mcpToolCall") => tool(
                "other",
                format!("mcp__{}__{}", text("server"), text("tool")),
                String::new(),
            ),
            Some("webSearch") => tool("web", "web_search".into(), first_line_of(text("query"))),
            _ => Vec::new(),
        };
        self.run.extend(steps);
        Some(())
    }

    fn completed(&mut self, item: &Value, at: &str) -> Option<()> {
        let id = item["id"].as_str()?;
        let text = item["text"].as_str().unwrap_or("");
        let thought = |text: &str| -> Option<Step> {
            Some(Step {
                id: id.to_owned(),
                status: "done",
                kind: StepKind::Thought { text: keep(text)? },
            })
        };
        match item["kind"].as_str() {
            Some("agentMessage") if item["phase"] == "commentary" => {
                self.live.clear();
                if !js_trim(text).is_empty() {
                    self.run.push(thought(text)?);
                }
            }
            Some("agentMessage") => {
                self.live.clear();
                self.close_run(at);
                self.add(at, text, "agent");
            }
            Some("reasoning") => {
                if !js_trim(text).is_empty() {
                    self.run.push(thought(text)?);
                }
            }
            Some("contextCompaction") => self.with_command("output", json!("Context compacted")),
            kind => {
                self.started(item)?;
                let status = item["status"].as_str();
                let failed = matches!(status, Some("failed" | "declined"))
                    || (kind == Some("commandExecution")
                        && item["exitCode"].as_f64().is_some_and(|c| c != 0.0))
                    || (kind == Some("mcpToolCall")
                        && item["error"].as_str().is_some_and(|e| !e.is_empty()));
                let output = match kind {
                    Some("commandExecution") => item["output"].as_str().unwrap_or(""),
                    Some("mcpToolCall") => item["error"].as_str().unwrap_or(""),
                    _ => "",
                };
                for step in &mut self.run {
                    crate::turns::finish(step, id, failed, output)?;
                }
            }
        }
        Some(())
    }

    /// streamChatItems: finished items, the run in progress and the reply streaming.
    fn into_items(self) -> Vec<Value> {
        let mut items = self.items;
        let steps: Vec<&Step> = self.run.iter().collect();
        items.extend(crate::chat::chat_run(&steps, None));
        if !self.live.is_empty() {
            let id = format!("stream:{}", self.seq);
            items.push(json!({"id": id, "at": null, "text": self.live, "from": "agent"}));
        }
        items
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
fn change_edit(id: String, change: &Value) -> Option<Step> {
    let diff = change["diff"].as_str()?;
    let lines: Vec<&str> = diff
        .split('\n')
        .filter(|l| {
            l.starts_with(['-', '+', ' ']) && !l.starts_with("+++ ") && !l.starts_with("--- ")
        })
        .collect();
    let counted = |sign| lines.iter().filter(|l| l.starts_with(sign)).count();
    let (added, removed, hunk) = if change["change"] == "add" && counted('+') == 0 {
        crate::turns::edit_hunk("", diff)
    } else {
        let hunk = lines
            .iter()
            .take(HUNK_LINES)
            .map(|l| (*l).to_owned())
            .collect();
        (counted('+'), counted('-'), hunk)
    };
    Some(Step {
        id,
        status: "running",
        kind: StepKind::Edit {
            path: change["path"].as_str()?.to_owned(),
            added,
            removed,
            hunk,
        },
    })
}

/// A journal entry: its time, what Mesa sent, or the event the agent printed.
type Entry = (String, Option<Value>, Option<String>);

/// The chat merged with its journal, and the suggestion.
pub type Folded = (Vec<Value>, Option<String>);

/// journalEntries: each line's time and what Mesa sent or the event the agent printed (as
/// JSON.stringify gives it back); a line that is not JSON is skipped.
fn entries(lines: &[&str]) -> Option<Vec<Entry>> {
    let mut out = Vec::new();
    for line in lines {
        let Some(entry) = crate::js_json::parse(line)? else {
            continue;
        };
        let at = match entry.get("at") {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(s)) => s.clone(),
            Some(_) => return None,
        };
        match (entry.get("sent"), entry.get("event")) {
            (Some(sent), _) if crate::js_json::truthy(sent) => {
                out.push((at, Some(sent.clone()), None))
            }
            (_, Some(event)) => out.push((at, None, Some(crate::js_json::compact(event)))),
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

/// journalItems: the journal folded into chat items, oldest first.
fn journal_items(lines: &[&str], cwd: &str, agent: &str) -> Option<Vec<Value>> {
    let mut s = Stream {
        items: Vec::new(),
        run: Vec::new(),
        live: String::new(),
        command: None,
        seq: 0,
        cwd: cwd.to_owned(),
    };
    for (at, sent, event) in entries(lines)? {
        let kind = sent.as_ref().and_then(|s| s["type"].as_str());
        if let Some(sent) = &sent {
            if kind == Some("user") && sent["text"].as_str().is_some_and(|t| !t.is_empty()) {
                s.sent(sent["text"].as_str()?, &at);
            } else if kind == Some("model") && agent == "claude" {
                // `/model` (claude answers its control request, not the chat), then `/effort`.
                if let Some(model) = sent["model"].as_str() {
                    s.sent(&format!("/model {model}"), &at);
                    s.command = None;
                }
                if let Some(effort) = sent["effort"].as_str() {
                    s.sent(&format!("/effort {effort}"), &at);
                }
            }
        } else if let Some(event) = event {
            let e = parse_event(agent, &event)?;
            if agent == "codex" {
                s.codex(&e, &at)?;
            } else {
                s.claude(&e, &at)?;
            }
        }
    }
    Some(s.into_items())
}

/// journalSuggestion: Claude's newest suggestion since the last message sent and turn start.
fn suggestion(lines: &[&str], agent: &str) -> Option<Option<String>> {
    if agent != "claude" {
        return Some(None);
    }
    let mut found = None;
    for (_, sent, event) in entries(lines)? {
        if sent.as_ref().is_some_and(|s| s["type"] == "user") {
            found = None;
        } else if let Some(event) = event {
            let e = parse_event(agent, &event)?;
            match e["type"].as_str() {
                Some("init") => found = None,
                Some("suggestion") => {
                    let text = js_trim(e["text"].as_str()?);
                    found = (!text.is_empty()).then(|| text.to_owned());
                }
                _ => {}
            }
        }
    }
    Some(found)
}

/// near: either stamp unknown, or within five seconds; `None` when one does not read here.
fn near(a: &Value, b: &Value) -> Option<bool> {
    let (Some(a), Some(b)) = (
        a.as_str().filter(|s| !s.is_empty()),
        b.as_str().filter(|s| !s.is_empty()),
    ) else {
        return Some(true);
    };
    Some((crate::schema::iso_ms(a)? - crate::schema::iso_ms(b)?).abs() <= 5_000)
}

/// same: a run's id or a shared step, else who said what, within moments.
fn same(a: &Value, b: &Value) -> Option<bool> {
    if a["from"] != b["from"] {
        return Some(false);
    }
    if a["from"] == "steps" {
        let ids = |v: &Value| -> Vec<Value> {
            v["steps"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|s| s["id"].clone())
                .collect()
        };
        let theirs = ids(b);
        return Some(a["id"] == b["id"] || ids(a).iter().any(|i| theirs.contains(i)));
    }
    if a["text"] != b["text"] {
        return Some(false);
    }
    near(&a["at"], &b["at"])
}

/// mergeChat: the transcript's chat with the stream's items past its end, kept once where they
/// overlap longest.
fn merge(history: Vec<Value>, live: Vec<Value>) -> Option<Vec<Value>> {
    if live.is_empty() {
        return Some(history);
    }
    let matches = |at: usize, from: usize, length: usize| -> Option<bool> {
        for i in 0..length {
            if !same(&history[at + i], &live[from + i])? {
                return Some(false);
            }
        }
        Some(true)
    };
    for start in 0..history.len() {
        let overlap = live.len().min(history.len() - start);
        if matches(start, 0, overlap)? {
            let rest = live[overlap..].to_vec();
            return Some(history.into_iter().chain(rest).collect());
        }
    }
    if !history.is_empty() {
        for from in 1..live.len() {
            let overlap = history.len().min(live.len() - from);
            if matches(0, from, overlap)? {
                let rest = live[from + overlap..].to_vec();
                return Some(history.into_iter().chain(rest).collect());
            }
        }
    }
    let since = history
        .first()
        .and_then(|h| h["at"].as_str())
        .filter(|s| !s.is_empty());
    let mut kept = Vec::new();
    for item in &live {
        let at = item["at"].as_str().filter(|s| !s.is_empty());
        let before =
            matches!((since, at), (Some(s), Some(a)) if crate::collate::js_cmp(a, s).is_lt());
        let mut had = false;
        for h in &history {
            if same(h, item)? {
                had = true;
                break;
            }
        }
        if !before && !had {
            kept.push(item.clone());
        }
    }
    Some(history.into_iter().chain(kept).collect())
}

/// LiveChatDeps.folder of record `r`: the folder its steps name files against; `Err` when
/// refused, printed, or `None` for a `quiet` caller that cannot print one.
pub fn folder(
    call: &Call,
    r: &Map<String, Value>,
    quiet: bool,
) -> Option<Result<String, ExitCode>> {
    let refused = |(code, message): crate::launch::Refusal| {
        (!quiet).then(|| Err(fail(call.json, code, &message)))
    };
    let project = r.get("project")?.as_str()?;
    let dir = if project == crate::records::GENERAL_PROJECT {
        None
    } else {
        if quiet {
            crate::config::load(Path::new(&crate::profile::path(call, "config")?))??;
        } else if let Err(code) = crate::config::open(call)? {
            return Some(Err(code));
        }
        match crate::launch::project_dir(call, project)? {
            Ok(dir) => dir,
            Err(refusal) => return refused(refusal),
        }
    };
    match crate::launch::folder_of(r, dir.as_deref()) {
        Ok(folder) => Some(Ok(folder)),
        Err(refusal) => refused(refusal),
    }
}

/// The journal file of session `id`.
pub fn journal_file(call: &Call, id: &str) -> Option<std::path::PathBuf> {
    Some(Path::new(&crate::profile::path(call, "journals")?).join(format!("{id}.jsonl")))
}

/// readJournal's text, empty when there is none.
pub fn journal(file: &Path) -> Option<String> {
    match std::fs::read(file) {
        Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
        Err(_) => None,
    }
}

/// readJournal's lines of journal `text`.
pub fn lines(text: &str) -> Vec<&str> {
    text.split('\n').filter(|l| !l.is_empty()).collect()
}

/// `history` (oldest first) with journal `lines` of `agent`'s session merged in, and the
/// suggestion.
pub fn folded(lines: &[&str], folder: &str, agent: &str, history: Vec<Value>) -> Option<Folded> {
    let items = journal_items(lines, folder, agent)?;
    Some((merge(history, items)?, suggestion(lines, agent)?))
}

/// liveChat for Structured record `r`: `history` (oldest first) with its journal merged in, and
/// the suggestion; `Err` when its folder is refused (as `folder`).
pub fn fold(
    call: &Call,
    r: &Map<String, Value>,
    id: &str,
    history: Vec<Value>,
    quiet: bool,
) -> Option<Result<Folded, ExitCode>> {
    let folder = match folder(call, r, quiet)? {
        Ok(folder) => folder,
        Err(code) => return Some(Err(code)),
    };
    let text = journal(&journal_file(call, id)?)?;
    Some(Ok(folded(
        &lines(&text),
        &folder,
        r.get("agent")?.as_str()?,
        history,
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_past_the_overlap_and_folds_a_turn() {
        let m = |text: &str| json!({"id": text, "at": "2026-12-01T00:00:00.000Z", "text": text, "from": "agent"});
        let merged = merge(vec![m("a"), m("b")], vec![m("b"), m("c")]).unwrap();
        assert_eq!(
            merged.iter().map(|v| v["text"].clone()).collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        let lines = [
            r#"{"at":"x","sent":{"type":"user","text":"/usage"}}"#,
            r#"{"at":"y","event":{"type":"result","subtype":"success","is_error":false,"result":"out","num_turns":0}}"#,
        ];
        let items = journal_items(&lines, "/w", "claude").unwrap();
        assert_eq!(items[0]["output"], "out");
        assert_eq!(items[0]["id"], "stream:0");
    }
}
