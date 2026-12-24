//! A native conversation's messages and the steps between them, as each agent's transcripts read
//! them (agents/transcripts.ts messageOf, agents/steps.ts readTurns, agents/claude/transcripts.ts
//! and agents/codex/transcripts.ts messages, agents/claude/steps.ts claudeStepEvents,
//! agents/codex/steps.ts codexStepEvents). `None` is unsure: a line JSON.parse and serde_json might
//! read apart, a cut that would split a surrogate pair, a path Node resolves against its own cwd.

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::agents::reading::codex_command::{self, script_output};
use crate::sessions::native::history::parsed;
use crate::shared::formats::schema::{is_js_space, js_trim};

/// MESSAGE_TAIL.
pub const TAIL: u64 = 2 << 20;
/// STEP_TEXT and HUNK_LINES.
const STEP_TEXT: usize = 32 << 10;
pub const HUNK_LINES: usize = 2000;

/// One message: who wrote it, its text, when, the line that holds it, and whether it is only
/// tool results.
pub struct Message {
    pub role: String,
    pub text: String,
    pub at: Option<String>,
    pub line: String,
    pub tool: bool,
    /// Sent while a turn ran, which goes on with it.
    pub mid_turn: bool,
}

/// What a step is: a tool call, an edit of one file, or a passage of reasoning.
#[derive(Clone)]
pub enum StepKind {
    Tool {
        kind: &'static str,
        name: String,
        target: String,
        output: String,
    },
    Edit {
        path: String,
        added: usize,
        removed: usize,
        hunk: Vec<String>,
    },
    Thought {
        text: String,
    },
}

/// TranscriptStep: its id, what it is, and its status (`done` for a thought).
#[derive(Clone)]
pub struct Step {
    pub id: String,
    pub status: &'static str,
    pub kind: StepKind,
    /// When a transcript's line started it.
    pub at: Option<String>,
}

/// Steps, each with how many messages (or replies) come before it.
pub type Placed = Vec<(Step, usize)>;

/// What one line says about steps: a step it starts, or a result of an earlier one.
pub enum Event {
    Start(Step),
    Result {
        id: String,
        failed: bool,
        output: String,
    },
}

/// A transcript read: its messages oldest first, each step with how many messages come before
/// it, and whether the file is longer than what was read.
pub struct Turns {
    pub messages: Vec<Message>,
    pub steps: Vec<(Step, usize)>,
    pub truncated: bool,
}

/// `transcripts.messages(file)` for `agent`; `None` when unsure or the file does not read.
pub fn read(file: &Path, agent: &str) -> Option<Turns> {
    read_last(file, agent, TAIL)
}

/// `read` over the last `bytes` of the file.
pub fn read_last(file: &Path, agent: &str, bytes: u64) -> Option<Turns> {
    let (lines, truncated) = last_lines(file, bytes).ok()?;
    let (messages, steps) = turns(&lines, agent, true)?;
    Some(Turns {
        messages,
        steps,
        truncated,
    })
}

/// The messages and placed steps of `lines` (readTurns), Codex's startup user messages before its
/// first turn_context left out; without `with_steps`, the messages only.
pub fn turns(lines: &[String], agent: &str, with_steps: bool) -> Option<(Vec<Message>, Placed)> {
    let mut entries = Vec::with_capacity(lines.len());
    let mut first_turn = None;
    for (index, line) in lines.iter().enumerate() {
        let mut entry = parsed(line)?;
        if agent == "antigravity" {
            entry = entry.and_then(|e| crate::agents::antigravity::lines::as_claude(&e));
        }
        if agent == "codex"
            && first_turn.is_none()
            && line.contains("turn_context")
            && entry.as_ref().and_then(|e| e.get("type")) == Some(&json!("turn_context"))
        {
            first_turn = Some(index);
        }
        entries.push(entry);
    }
    let mut messages: Vec<Message> = Vec::new();
    let mut steps: Vec<(Step, usize)> = Vec::new();
    // byId: the newest step of each id, as a Map set again keeps.
    let mut by_id: HashMap<String, usize> = HashMap::new();
    for (index, (entry, line)) in entries.iter().zip(lines).enumerate() {
        let events = match entry {
            Some(e) if with_steps && agent == "codex" => codex_events(e)?,
            Some(e) if with_steps => claude_events(e)?,
            _ => Vec::new(),
        };
        for event in events {
            match event {
                Event::Start(mut step) => {
                    let at = entry.as_ref().and_then(|e| e.get("timestamp"));
                    step.at = at.and_then(Value::as_str).map(str::to_owned);
                    by_id.insert(step.id.clone(), steps.len());
                    steps.push((step, messages.len()));
                }
                Event::Result { id, failed, output } => {
                    for &at in by_id.values() {
                        finish(&mut steps[at].0, &id, failed, &output)?;
                    }
                }
            }
        }
        let Some(entry) = entry else { continue };
        let message = if agent == "codex" {
            codex_message(entry, line)
                .filter(|m| !(m.role == "user" && first_turn.is_none_or(|t| index < t)))
        } else {
            claude_message(entry, line)
        };
        messages.extend(message);
    }
    Some((messages, steps))
}

/// liveTail's first read: the lines in the last MESSAGE_TAIL bytes, the one cut there left out,
/// a last line with no newline kept; and whether the file is longer.
pub fn tail_lines(file: &Path) -> std::io::Result<(Vec<String>, bool)> {
    last_lines(file, TAIL)
}

fn last_lines(file: &Path, tail: u64) -> std::io::Result<(Vec<String>, bool)> {
    let mut f = fs::File::open(file)?;
    let size = f.metadata()?.len();
    let floor = size.saturating_sub(tail);
    f.seek(SeekFrom::Start(floor))?;
    let mut bytes = Vec::new();
    f.by_ref().take(size - floor).read_to_end(&mut bytes)?;
    let mut parts: Vec<&[u8]> = bytes.split(|b| *b == b'\n').collect();
    // The part after the last newline: a line still being written, or nothing.
    let last = parts.pop().unwrap_or_default();
    let whole = parts.len();
    let mut lines: Vec<String> = parts
        .into_iter()
        .enumerate()
        .filter(|(i, _)| floor == 0 || *i > 0)
        .map(|(_, l)| String::from_utf8_lossy(l).into_owned())
        .collect();
    if !last.is_empty() && (floor == 0 || whole > 0) {
        lines.push(String::from_utf8_lossy(last).into_owned());
    }
    Ok((lines, floor > 0))
}

/// messageOf: a user or assistant message's text, its string content or its blocks' texts and
/// tool results' joined; none when it is none or has no text.
fn message_of(raw: Option<&Value>, at: Option<&Value>, line: &str) -> Option<Message> {
    let message = raw?.as_object()?;
    let role = message.get("role")?.as_str()?;
    if role != "user" && role != "assistant" {
        return None;
    }
    let blocks: &[Value] = match message.get("content") {
        Some(Value::Array(blocks)) => blocks,
        _ => &[],
    };
    let parts: Vec<&str> = match message.get("content") {
        Some(Value::String(s)) => vec![s.as_str()],
        _ => blocks
            .iter()
            .filter_map(|part| {
                let part = part.as_object()?;
                match part.get("text") {
                    Some(Value::String(t)) => Some(t.as_str()),
                    _ if part.get("type") == Some(&json!("tool_result")) => {
                        part.get("content")?.as_str()
                    }
                    _ => None,
                }
            })
            .collect(),
    };
    let mut text = parts.join("\n");
    if text.is_empty() {
        return None;
    }
    // Codex marks the plan in its message, which its app-server gives without the marks.
    if role == "assistant" && text.contains("<proposed_plan>\n") {
        text = text
            .replace("<proposed_plan>\n", "")
            .replace("\n</proposed_plan>", "");
    }
    let tool = blocks
        .iter()
        .any(|p| p.get("type") == Some(&json!("tool_result")))
        && !blocks
            .iter()
            .any(|p| p.get("text").is_some_and(Value::is_string));
    Some(Message {
        role: role.to_owned(),
        text,
        at: at.and_then(Value::as_str).map(str::to_owned),
        line: line.to_owned(),
        tool,
        mid_turn: false,
    })
}

/// Claude Code's messageIn: a user or assistant line, sidechains and meta lines left out; a
/// slash command's `system` `local_command` line as the person's.
fn claude_message(entry: &Map<String, Value>, line: &str) -> Option<Message> {
    let text = |k: &str| entry.get(k).and_then(Value::as_str);
    if text("type") == Some("system") && text("subtype") == Some("local_command") {
        let mut raw = Map::new();
        raw.insert("role".into(), json!("user"));
        if let Some(content) = entry.get("content") {
            raw.insert("content".into(), content.clone());
        }
        return message_of(Some(&Value::Object(raw)), entry.get("timestamp"), line);
    }
    if text("type") == Some("attachment") {
        return typed_mid_turn(entry, line);
    }
    if !matches!(text("type"), Some("user" | "assistant"))
        || entry.get("isSidechain") == Some(&Value::Bool(true))
        || entry.get("isMeta") == Some(&Value::Bool(true))
    {
        return None;
    }
    message_of(entry.get("message"), entry.get("timestamp"), line)
}

/// What the person sent while a turn ran, which Claude Code keeps as an attachment, at the time they
/// sent it; not a task's news or another agent's message, queued the same way.
fn typed_mid_turn(entry: &Map<String, Value>, line: &str) -> Option<Message> {
    let queued = entry.get("attachment")?;
    let typed = queued["type"] == "queued_command"
        && queued["commandMode"] == "prompt"
        && queued["isMeta"] != true
        && entry.get("isSidechain") != Some(&Value::Bool(true));
    let said = typed.then(|| json!({"role": "user", "content": queued["prompt"]}))?;
    let at = queued.get("timestamp").or(entry.get("timestamp"));
    let message = message_of(Some(&said), at, line)?;
    Some(Message {
        mid_turn: true,
        ..message
    })
}

/// Codex's messageIn: a response item that is a message.
fn codex_message(entry: &Map<String, Value>, line: &str) -> Option<Message> {
    let payload = entry.get("payload")?;
    (entry.get("type") == Some(&json!("response_item"))
        && payload.get("type") == Some(&json!("message")))
    .then(|| message_of(Some(payload), entry.get("timestamp"), line))?
}

/// `stringOf`: a field as a string, empty when it is none.
fn text(value: Option<&Value>) -> &str {
    value.and_then(Value::as_str).unwrap_or("")
}

/// `firstLine`: its first non-blank line, trimmed; empty for no string.
pub fn first_line(value: Option<&Value>) -> String {
    first_line_of(text(value))
}

pub fn first_line_of(text: &str) -> String {
    js_trim(
        text.split('\n')
            .find(|l| !js_trim(l).is_empty())
            .unwrap_or(""),
    )
    .to_owned()
}

/// `keep`: `text` cut to what a step keeps, saying so when cut.
pub fn keep(text: &str) -> Option<String> {
    let units = text.encode_utf16().count();
    if units <= STEP_TEXT {
        return Some(text.to_owned());
    }
    let head = crate::tickets::service::utf16_head(text, STEP_TEXT)?;
    Some(format!(
        "{head}\n[{} more characters on the Mac]",
        units - STEP_TEXT
    ))
}

/// `resultText`: a tool result's string, or its text blocks' joined, kept.
fn result_text(content: Option<&Value>) -> Option<String> {
    match content {
        Some(Value::String(s)) => keep(s),
        Some(Value::Array(parts)) => keep(
            &parts
                .iter()
                .filter_map(|p| p.as_object()?.get("text")?.as_str())
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        _ => Some(String::new()),
    }
}

/// `editHunk`: an edit replacing `before` with `after` as hunk lines, added and removed counted.
pub fn edit_hunk(before: &str, after: &str) -> (usize, usize, Vec<String>) {
    let split = |s: &str| -> Vec<String> {
        if s.is_empty() {
            Vec::new()
        } else {
            s.split('\n').map(str::to_owned).collect()
        }
    };
    let (old, next) = (split(before), split(after));
    let mut head = 0;
    while head < old.len() && head < next.len() && old[head] == next[head] {
        head += 1;
    }
    let mut tail = 0;
    while tail < old.len() - head
        && tail < next.len() - head
        && old[old.len() - 1 - tail] == next[next.len() - 1 - tail]
    {
        tail += 1;
    }
    let removed = &old[head..old.len() - tail];
    let added = &next[head..next.len() - tail];
    let hunk = old[..head]
        .iter()
        .map(|l| format!(" {l}"))
        .chain(removed.iter().map(|l| format!("-{l}")))
        .chain(added.iter().map(|l| format!("+{l}")))
        .chain(old[old.len() - tail..].iter().map(|l| format!(" {l}")))
        .take(HUNK_LINES)
        .collect();
    (added.len(), removed.len(), hunk)
}

/// `inFolder`: an absolute path under `cwd` relative to it (path.relative), else as written.
fn in_folder(cwd: &str, written: &str) -> Option<String> {
    if cwd.is_empty() || !written.starts_with('/') {
        return Some(written.to_owned());
    }
    // path.relative resolves a relative cwd against the process's own.
    if !cwd.starts_with('/') {
        return None;
    }
    let parts = |p: &str| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for c in p.split('/') {
            match c {
                "" | "." => {}
                ".." => {
                    out.pop();
                }
                c => out.push(c.to_owned()),
            }
        }
        out
    };
    let (from, to) = (parts(cwd), parts(written));
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut rel: Vec<String> = vec!["..".to_owned(); from.len() - common];
    rel.extend(to[common..].iter().cloned());
    let inside = rel.join("/");
    Some(if !inside.is_empty() && !inside.starts_with("..") {
        inside
    } else {
        written.to_owned()
    })
}

/// claudeStepEvents: an assistant line's tool_use and thinking blocks start steps, a user line's
/// tool_result blocks finish tool calls; a sidechain's are a subagent's.
fn claude_events(entry: &Map<String, Value>) -> Option<Vec<Event>> {
    let Some(blocks) = entry
        .get("message")
        .and_then(|m| m.get("content"))
        .and_then(Value::as_array)
    else {
        return Some(Vec::new());
    };
    if entry.get("isSidechain") == Some(&Value::Bool(true)) {
        return Some(Vec::new());
    }
    let role = entry.get("type").and_then(Value::as_str);
    let mut events = block_events(
        role,
        blocks,
        text(entry.get("cwd")),
        text(entry.get("uuid")),
    )?;
    // A Code Mode script's own call: its result block is empty, what it printed is beside it.
    if entry.get("isVirtual") == Some(&Value::Bool(true)) {
        let printed = entry.get("toolUseResult").and_then(|r| r.get("stdout"));
        for event in &mut events {
            if let Event::Result { output, .. } = event
                && output.is_empty()
            {
                *output = keep(text(printed))?;
            }
        }
    }
    Some(events)
}

/// claudeBlockEvents: a user message's tool_result blocks finish tool calls, an assistant
/// message's tool_use and thinking blocks start steps; a thought is `<prefix>:<block>`.
pub fn block_events(
    role: Option<&str>,
    blocks: &[Value],
    cwd: &str,
    prefix: &str,
) -> Option<Vec<Event>> {
    let mut events = Vec::new();
    for (at, block) in blocks.iter().enumerate() {
        let kind = block.get("type").and_then(Value::as_str);
        if role == Some("user") {
            if kind == Some("tool_result")
                && let Some(id) = block.get("tool_use_id").and_then(Value::as_str)
            {
                events.push(Event::Result {
                    id: id.to_owned(),
                    failed: block.get("is_error") == Some(&Value::Bool(true)),
                    output: result_text(block.get("content"))?,
                });
            }
        } else if role == Some("assistant") {
            if kind == Some("tool_use") {
                events.extend(claude_tool(block, cwd)?.map(Event::Start));
            } else if kind == Some("thinking") && !js_trim(text(block.get("thinking"))).is_empty() {
                events.push(Event::Start(Step {
                    id: format!("{prefix}:{at}"),
                    status: "done",
                    kind: StepKind::Thought {
                        text: keep(text(block.get("thinking")))?,
                    },
                    at: None,
                }));
            }
        }
    }
    Some(events)
}

/// Whether call `id` started `step`.
pub fn of_call(step: &Step, id: &str) -> bool {
    step.id
        .strip_prefix(id)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
}

/// finishSteps for one step: a call's result finishes the step it started (a patch's edits are
/// `<id>:<n>`); a thought has none.
pub fn finish(step: &mut Step, id: &str, failed: bool, output: &str) -> Option<()> {
    if !of_call(step, id) || matches!(step.kind, StepKind::Thought { .. }) {
        return Some(());
    }
    step.status = if failed { "failed" } else { "done" };
    if let StepKind::Tool {
        kind, output: kept, ..
    } = &mut step.kind
        && *kind != "script"
    {
        *kept = keep(output)?;
    }
    Some(())
}

/// Claude Code's tools by kind, and which input field names their target.
fn claude_kind(name: &str) -> (&'static str, &'static str) {
    match name {
        "Read" => ("read", "file_path"),
        "Grep" | "Glob" => ("search", "pattern"),
        "LS" => ("list", "path"),
        "Bash" => ("command", "command"),
        "WebSearch" => ("web", "query"),
        "WebFetch" => ("web", "url"),
        "Task" | "Agent" => ("agent", "description"),
        "TodoWrite" => ("plan", ""),
        // Code Mode's script; its tool calls follow as steps of their own.
        "REPL" => ("script", "description"),
        _ => ("other", ""),
    }
}

/// toolOf: a tool_use block as a step, an edit for Edit, MultiEdit, Write and NotebookEdit.
fn claude_tool(block: &Value, cwd: &str) -> Option<Option<Step>> {
    let id = text(block.get("id"));
    let name = text(block.get("name"));
    // Code Mode's waits and tool lookups do nothing a reader follows.
    if id.is_empty() || matches!(name, "" | "Poll" | "searchTools" | "describeTool") {
        return Some(None);
    }
    let empty = Map::new();
    let input = block
        .get("input")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let field = |k: &str| text(input.get(k));
    let written = if field("file_path").is_empty() {
        field("notebook_path")
    } else {
        field("file_path")
    };
    let path = in_folder(cwd, written)?;
    let parts: Option<Vec<(&str, &str)>> = match name {
        "Edit" => Some(vec![(field("old_string"), field("new_string"))]),
        "MultiEdit" => match input.get("edits") {
            Some(Value::Array(edits)) => {
                let mut parts = Vec::new();
                for edit in edits {
                    // A null edit throws in core.
                    if edit.is_null() {
                        return None;
                    }
                    parts.push((text(edit.get("old_string")), text(edit.get("new_string"))));
                }
                Some(parts)
            }
            _ => None,
        },
        "Write" => Some(vec![("", field("content"))]),
        "NotebookEdit" => Some(vec![("", field("new_source"))]),
        _ => None,
    };
    if let Some(parts) = parts
        && !path.is_empty()
    {
        let (mut added, mut removed, mut hunk) = (0, 0, Vec::new());
        for (before, after) in parts {
            let (a, r, h) = edit_hunk(before, after);
            added += a;
            removed += r;
            hunk.extend(h);
        }
        return Some(Some(Step {
            id: id.to_owned(),
            status: "running",
            kind: StepKind::Edit {
                path,
                added,
                removed,
                hunk,
            },
            at: None,
        }));
    }
    let (kind, key) = claude_kind(name);
    let target = match key {
        "file_path" => in_folder(cwd, field(key))?,
        "" => String::new(),
        key => first_line(input.get(key)),
    };
    Some(Some(tool(id, kind, name, target, "running")))
}

pub(super) fn tool(
    id: &str,
    kind: &'static str,
    name: &str,
    target: String,
    status: &'static str,
) -> Step {
    Step {
        id: id.to_owned(),
        status,
        kind: StepKind::Tool {
            kind,
            name: name.to_owned(),
            target,
            output: String::new(),
        },
        at: None,
    }
}

/// Codex's tools by kind; any other name is `other`.
pub(super) fn codex_kind(name: &str) -> &'static str {
    match name {
        "shell" | "exec" | "exec_command" | "local_shell" => "command",
        "update_plan" => "plan",
        "web_search" => "web",
        "view_image" => "read",
        "spawn_agent" => "agent",
        _ => "other",
    }
}

/// codexStepEvents: function, custom and shell calls start tool calls (apply_patch its edits),
/// their outputs finish them, a reasoning summary is a thought.
fn codex_events(entry: &Map<String, Value>) -> Option<Vec<Event>> {
    let none = Some(Vec::new());
    if entry.get("type") != Some(&json!("response_item")) {
        return none;
    }
    let Some(payload) = entry.get("payload") else {
        return none;
    };
    let field = |k: &str| text(payload.get(k));
    Some(match payload.get("type").and_then(Value::as_str) {
        Some("function_call" | "custom_tool_call" | "local_shell_call") => {
            codex_call(payload)?.into_iter().map(Event::Start).collect()
        }
        Some("function_call_output" | "custom_tool_call_output")
            if !field("call_id").is_empty() =>
        {
            let output = result_text(payload.get("output"))?;
            let (printed, failed) = script_output(&output);
            vec![Event::Result {
                id: field("call_id").to_owned(),
                failed: failed || exit_failed(printed),
                output: printed.to_owned(),
            }]
        }
        Some("web_search_call") if !field("id").is_empty() => {
            let query = payload.get("action").and_then(|a| a.get("query"));
            vec![Event::Start(tool(
                field("id"),
                "web",
                "web_search",
                first_line(query),
                "done",
            ))]
        }
        Some("reasoning") => {
            let summary = match payload.get("summary") {
                Some(Value::Array(parts)) => parts
                    .iter()
                    .map(|p| text(p.get("text")))
                    .collect::<Vec<_>>()
                    .join("\n\n"),
                _ => String::new(),
            };
            if js_trim(&summary).is_empty() || field("id").is_empty() {
                return none;
            }
            vec![Event::Start(Step {
                id: field("id").to_owned(),
                status: "done",
                kind: StepKind::Thought {
                    text: keep(&summary)?,
                },
                at: None,
            })]
        }
        _ => Vec::new(),
    })
}

/// `outputOf`'s check: a JSON output that says it exited non-zero.
fn exit_failed(output: &str) -> bool {
    let head: String = {
        let mut units = 0;
        output
            .chars()
            .take_while(|c| {
                units += c.len_utf16();
                units <= 2000
            })
            .collect()
    };
    let mut rest = head.as_str();
    while let Some(at) = rest.find("\"exit_code\"") {
        rest = &rest[at + 11..];
        let after = rest.trim_start_matches(is_js_space);
        let Some(after) = after.strip_prefix(':') else {
            continue;
        };
        let after = after.trim_start_matches(is_js_space);
        let digits = after.strip_prefix('-').unwrap_or(after);
        let n = digits.bytes().take_while(u8::is_ascii_digit).count();
        if n > 0 {
            let exit = &after[..after.len() - digits.len() + n];
            return exit != "0";
        }
    }
    false
}

/// A call's `arguments`, parsed when they are a JSON object (an array reads as one with no
/// fields); `None` when JSON.parse and serde_json might read them apart.
fn arguments_of(raw: Option<&Value>) -> Option<Map<String, Value>> {
    Some(match crate::shared::formats::js_json::parse(text(raw))? {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    })
}

/// `a ?? b`: a field that is neither missing nor null.
fn given<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    map.get(key).filter(|v| !v.is_null())
}

/// `commandLine`: an argv's command, out of the shell it runs in, or the string itself, on one line.
fn command_line(command: Option<&Value>) -> String {
    match command {
        Some(Value::Array(words)) => {
            let words: Vec<&str> = words.iter().map(|w| w.as_str().unwrap_or("")).collect();
            first_line_of(&codex_command::of_words(&words))
        }
        other => first_line(other),
    }
}

/// callSteps: one call as its steps.
fn codex_call(payload: &Value) -> Option<Vec<Step>> {
    let field = |k: &str| text(payload.get(k));
    let id = if field("call_id").is_empty() {
        field("id")
    } else {
        field("call_id")
    };
    let name = if field("name").is_empty() {
        "local_shell"
    } else {
        field("name")
    };
    if id.is_empty() {
        return Some(Vec::new());
    }
    let args = arguments_of(payload.get("arguments"))?;
    let input = if field("input").is_empty() {
        text(args.get("input"))
    } else {
        field("input")
    };
    if name == "apply_patch" {
        return patch_edits(id, input);
    }
    if name == "exec" && payload.get("type") == Some(&json!("custom_tool_call")) {
        return codex_command::script_steps(id, input);
    }
    let kind = codex_kind(name);
    let target = if payload.get("type") == Some(&json!("local_shell_call")) {
        command_line(payload.get("action").and_then(|a| a.get("command")))
    } else if kind == "command" {
        let input = Value::String(input.to_owned());
        command_line(
            given(&args, "command")
                .or(given(&args, "cmd"))
                .or(Some(&input)),
        )
    } else {
        let empty = json!("");
        first_line(
            given(&args, "query")
                .or(given(&args, "path"))
                .or(given(&args, "message"))
                .or(Some(&empty)),
        )
    };
    Some(vec![tool(id, kind, name, target, "running")])
}

/// patchEdits: each file an apply_patch patch adds, deletes or updates, as an edit.
pub(super) fn patch_edits(id: &str, patch: &str) -> Option<Vec<Step>> {
    let mut edits: Vec<(String, Vec<String>)> = Vec::new();
    for line in patch.split('\n') {
        let named = ["*** Add File: ", "*** Delete File: ", "*** Update File: "]
            .iter()
            .find_map(|p| line.strip_prefix(p))
            .filter(|rest| !rest.is_empty() && !rest.contains(['\r', '\u{2028}', '\u{2029}']));
        if let Some(rest) = named {
            edits.push((js_trim(rest).to_owned(), Vec::new()));
        } else if line.starts_with(['-', '+', ' '])
            && !line.starts_with("***")
            && let Some(last) = edits.last_mut()
        {
            last.1.push(line.to_owned());
        }
    }
    Some(
        edits
            .into_iter()
            .enumerate()
            .map(|(at, (path, lines))| Step {
                id: if at > 0 {
                    format!("{id}:{at}")
                } else {
                    id.to_owned()
                },
                status: "running",
                kind: StepKind::Edit {
                    path,
                    added: lines.iter().filter(|l| l.starts_with('+')).count(),
                    removed: lines.iter().filter(|l| l.starts_with('-')).count(),
                    hunk: lines.into_iter().take(HUNK_LINES).collect(),
                },
                at: None,
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hunks_paths_and_exits() {
        let (a, r, h) = edit_hunk("x\ny\nz", "x\nY\nz");
        assert_eq!((a, r), (1, 1));
        assert_eq!(h, [" x", "-y", "+Y", " z"]);
        assert_eq!(in_folder("/a/b", "/a/b/c/d.rs").unwrap(), "c/d.rs");
        assert_eq!(in_folder("/a/b", "/a/x.rs").unwrap(), "/a/x.rs");
        assert!(exit_failed(r#"{"exit_code": 2}"#));
        assert!(!exit_failed(r#"{"exit_code":0}"#));
        let steps = patch_edits("c", "*** Update File: a.rs\n+x\n-y\n*** Add File: b\n+z").unwrap();
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[1].id, "c:1");
    }

    #[test]
    fn a_code_mode_script_reads_as_what_it_did() {
        let lines: Vec<String> = [
            r#"{"type":"assistant","cwd":"/w","message":{"role":"assistant","content":[{"type":"tool_use","id":"s","name":"REPL","input":{"description":"Add a lantern","code":"await $`ls`"}}]}}"#,
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","id":"p","name":"Poll","input":{}}]}}"#,
            r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"s","content":"<repl-output>raw</repl-output>"}]}}"#,
            r#"{"type":"assistant","isVirtual":true,"cwd":"/w","message":{"role":"assistant","content":[{"type":"tool_use","id":"b","name":"Bash","input":{"command":"ls"}}]}}"#,
            r#"{"type":"user","isVirtual":true,"toolUseResult":{"stdout":"notes.txt"},"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"b","content":""}]}}"#,
            r#"{"type":"assistant","isVirtual":true,"cwd":"/w","message":{"role":"assistant","content":[{"type":"tool_use","id":"e","name":"Edit","input":{"file_path":"/w/notes.txt","old_string":"a","new_string":"a\nb"}}]}}"#,
        ]
        .map(str::to_owned)
        .to_vec();
        let (_, steps) = turns(&lines, "claude", true).unwrap();
        let ids: Vec<&str> = steps.iter().map(|(s, _)| s.id.as_str()).collect();
        assert_eq!(ids, ["s", "b", "e"]);
        let tool = |at: usize| match &steps[at].0.kind {
            StepKind::Tool {
                kind,
                target,
                output,
                ..
            } => (*kind, target.as_str(), output.as_str()),
            _ => panic!("not a tool"),
        };
        assert_eq!(tool(0), ("script", "Add a lantern", ""));
        assert_eq!(tool(1), ("command", "ls", "notes.txt"));
        assert!(matches!(&steps[2].0.kind, StepKind::Edit { path, .. } if path == "notes.txt"));
    }

    #[test]
    fn a_message_sent_mid_turn_is_read_in_its_place() {
        let queued = |mode: &str, more: &str| {
            format!(
                r#"{{"type":"attachment","isSidechain":false,"timestamp":"t9","attachment":{{"type":"queued_command","prompt":"{mode} text","commandMode":"{mode}","timestamp":"t2"{more}}}}}"#
            )
        };
        let said = |text: &str| {
            format!(
                r#"{{"type":"assistant","timestamp":"t3","message":{{"role":"assistant","content":[{{"type":"text","text":"{text}"}}]}}}}"#
            )
        };
        let lines = [
            said("one"),
            queued("prompt", ""),
            queued("prompt", r#","isMeta":true"#),
            queued("task-notification", ""),
            said("two"),
        ];
        let (messages, _) = turns(&lines, "claude", false).unwrap();
        let read: Vec<_> = messages.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(read, ["one", "prompt text", "two"]);
        assert_eq!(messages[1].role, "user");
        assert_eq!(messages[1].at.as_deref(), Some("t2"));
    }

    #[test]
    fn codex_drops_startup_user_lines() {
        let lines: Vec<String> = [
            r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"AGENTS"}]}}"#,
            r#"{"type":"turn_context"}"#,
            r#"{"type":"response_item","timestamp":"t","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"hi"}]}}"#,
            r#"{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"<proposed_plan>\n1. Paint it\n</proposed_plan>"}]}}"#,
        ]
        .map(str::to_owned)
        .to_vec();
        let (m, _) = turns(&lines, "codex", false).unwrap();
        assert_eq!(m.len(), 2);
        assert_eq!(m[1].text, "1. Paint it");
        assert_eq!(m[0].text, "hi");
        assert_eq!(m[0].at.as_deref(), Some("t"));
    }
}
