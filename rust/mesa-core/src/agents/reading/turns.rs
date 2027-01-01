//! A native conversation's messages and the steps between them, as each agent's transcripts read
//! them (agents/transcripts.ts messageOf, agents/steps.ts readTurns, agents/claude/transcripts.ts
//! messages, agents/claude/steps.ts claudeStepEvents); codex_turns.rs reads Codex's lines. `None` is
//! unsure: a line JSON.parse and serde_json might read apart, a cut that would split a surrogate
//! pair, a path Node resolves against its own cwd.

use super::tail::Tail;
use std::collections::{HashMap, VecDeque};
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::agents::reading::codex_turns::{codex_events, codex_message};
use crate::sessions::native::history::parsed;
use crate::shared::formats::schema::js_trim;

/// MESSAGE_TAIL.
pub const TAIL: u64 = 2 << 20;
/// STEP_TEXT and HUNK_LINES.
const STEP_TEXT: usize = 32 << 10;
pub const HUNK_LINES: usize = 2000;

/// One message: who wrote it, its text, when, the line that holds it, and whether it is only
/// tool results.
#[derive(Clone)]
pub struct Message {
    pub role: String,
    pub text: String,
    pub at: Option<String>,
    pub line: String,
    pub tool: bool,
    /// Sent while a turn ran, which goes on with it.
    pub mid_turn: bool,
    pub footer: Value,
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

/// Extra fields for local inspection. Shared conversations keep only the summary.
#[derive(Clone, Default)]
pub struct Inspection {
    pub input: Option<String>,
    /// The command target contains the entire invocation, not a multiline preview.
    pub single_command: bool,
    pub edit_name: Option<Box<str>>,
    /// The file as the agent named it, to open: a target is short, and from the folder it was in.
    pub file: Option<Box<str>>,
    pub result: Option<Box<str>>,
    pub output_at: Option<Box<str>>,
}

impl Inspection {
    pub fn input(value: &Value) -> Self {
        let input = match value {
            Value::Null => None,
            Value::String(text) => keep(text),
            _ => keep(&crate::shared::formats::js_json::compact(value)),
        };
        Self {
            input,
            ..Self::default()
        }
    }
}

/// TranscriptStep: its id, what it is, and its status (`done` for a thought).
#[derive(Clone)]
pub struct Step {
    pub id: String,
    pub status: &'static str,
    pub kind: StepKind,
    pub inspect: Inspection,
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
    Reader::default().read(file, agent, bytes)
}

/// A watch keeps parsed lines by their original byte positions. Re-fold the exact window
/// since its leading prompt, turn_context or tool call can slide out on any append.
#[derive(Default)]
pub(crate) struct Reader {
    pub tail: Tail,
    lines: VecDeque<(u64, Line)>,
}

impl Reader {
    pub fn read(&mut self, file: &Path, agent: &str, bytes: u64) -> Option<Turns> {
        let update = self.tail.update(file, agent, bytes).ok()?;
        if update.reset {
            self.lines.clear();
        }
        let floor = self.tail.floor();
        while floor > 0 && self.lines.front().is_some_and(|(at, _)| *at <= floor) {
            self.lines.pop_front();
        }
        let mut at = update.start;
        for raw in update.bytes.split_inclusive(|b| *b == b'\n') {
            let line = String::from_utf8_lossy(&raw[..raw.len() - 1]);
            let Some(parsed) = parse_line(&line, agent, true) else {
                *self = Self::default();
                return None;
            };
            if parsed.message.is_some()
                || !parsed.events.is_empty()
                || parsed.context
                || parsed.facts.is_some()
            {
                self.lines.push_back((at, parsed));
            }
            at += raw.len() as u64;
        }
        let floor = update.size.saturating_sub(bytes);
        let visible = |start: u64| floor == 0 || start > floor;
        let lines = self
            .lines
            .iter()
            .filter(|(at, _)| visible(*at))
            .map(|(_, line)| line);
        let last = self.tail.partial();
        let partial = if visible(at) && !last.is_empty() {
            Some(parse_line(&last, agent, true)?)
        } else {
            None
        };
        let (messages, steps) = fold(lines.chain(partial.iter()), agent, true)?;
        Some(Turns {
            messages,
            steps,
            truncated: floor > 0,
        })
    }
}

#[derive(Default)]
struct Line {
    at: Option<String>,
    facts: Option<Facts>,
    message: Option<Message>,
    events: Vec<Event>,
    context: bool,
}

/// Keep only the statistics the fold can use, never a second copy of a tool payload.
#[derive(Default)]
struct Facts {
    model: Value,
    usage: Value,
    error: Option<String>,
    duration: Value,
}

fn parse_line(line: &str, agent: &str, with_steps: bool) -> Option<Line> {
    let mut entry = parsed(line)?;
    if agent == "antigravity" {
        entry = entry.and_then(|e| crate::agents::antigravity::lines::as_claude(&e));
    }
    let Some(entry) = entry else {
        return Some(Line::default());
    };
    let mut events = match agent {
        _ if !with_steps => Vec::new(),
        "codex" => codex_events(&entry)?,
        _ => claude_events(&entry)?,
    };
    let at = entry
        .get("timestamp")
        .and_then(Value::as_str)
        .map(str::to_owned);
    for event in &mut events {
        if let Event::Start(step) = event {
            // A rollout can omit an item id, and a Claude block can lack its parent uuid.
            if step.id.is_empty()
                || (step.id.starts_with(':') && matches!(step.kind, StepKind::Thought { .. }))
            {
                step.id
                    .insert_str(0, &crate::shared::hash::sha256(line.as_bytes()));
            }
            step.at = at.clone();
        }
    }
    let message = if agent == "codex" {
        codex_message(&entry, line)
    } else {
        claude_message(&entry, line)
    };
    let kind = text(entry.get("type"));
    let mut parsed = Line {
        at,
        context: kind == "turn_context" && line.contains("turn_context"),
        message,
        events,
        facts: None,
    };
    if !with_steps {
        return Some(parsed);
    }
    if agent == "codex" {
        let payload = entry.get("payload").unwrap_or(&Value::Null);
        if kind == "turn_context" {
            parsed.facts.get_or_insert_default().model = payload["model"].clone();
        }
        if payload["type"] == "token_count" {
            parsed.facts.get_or_insert_default().usage =
                payload["info"]["total_token_usage"].clone();
        }
        if payload["type"] == "error" {
            parsed.facts.get_or_insert_default().error =
                payload["message"].as_str().map(str::to_owned);
        }
    } else if kind == "assistant" && entry.get("isSidechain") != Some(&Value::Bool(true)) {
        if let Some(raw) = entry.get("message") {
            parsed.facts = Some(Facts {
                model: raw["model"].clone(),
                usage: raw["usage"].clone(),
                error: parsed
                    .message
                    .as_ref()
                    .filter(|_| entry.get("isApiErrorMessage") == Some(&Value::Bool(true)))
                    .map(|m| m.text.clone()),
                ..Default::default()
            });
        }
    } else if text(entry.get("subtype")) == "turn_duration" {
        parsed.facts = Some(Facts {
            duration: entry.get("durationMs").cloned().unwrap_or_default(),
            ..Default::default()
        });
    }
    Some(parsed)
}

/// The messages and placed steps of `lines` (readTurns), Codex's startup user messages before its
/// first turn_context left out; without `with_steps`, the messages only.
pub fn turns(lines: &[String], agent: &str, with_steps: bool) -> Option<(Vec<Message>, Placed)> {
    let lines = lines
        .iter()
        .map(|line| parse_line(line, agent, with_steps))
        .collect::<Option<Vec<_>>>()?;
    fold(&lines, agent, with_steps)
}

fn fold<'a>(
    lines: impl IntoIterator<Item = &'a Line>,
    agent: &str,
    with_steps: bool,
) -> Option<(Vec<Message>, Placed)> {
    let mut started = false;
    let mut messages: Vec<Message> = Vec::new();
    let mut steps: Vec<(Step, usize)> = Vec::new();
    let mut stats = super::turn_stats::TurnStats::default();
    let mut reply: Option<usize> = None;
    // byId: the newest step of each id, as a Map set again keeps.
    let mut by_id: HashMap<String, usize> = HashMap::new();
    for line in lines {
        for event in &line.events {
            match event {
                Event::Start(step) => {
                    // A line can say something and call a tool (Antigravity's do): the words come first.
                    let said = line.message.as_ref().is_some_and(|m| m.role == "assistant")
                        && !matches!(step.kind, StepKind::Thought { .. });
                    by_id.insert(step.id.clone(), steps.len());
                    steps.push((step.clone(), messages.len() + usize::from(said)));
                }
                Event::Result { id, failed, output } => {
                    for &at in by_id.values() {
                        finish(&mut steps[at].0, id, *failed, output, line.at.as_deref())?;
                    }
                }
            }
        }
        started |= line.context;
        let message = line
            .message
            .as_ref()
            .filter(|m| agent != "codex" || started || m.role != "user");
        if with_steps {
            if message.is_some_and(|m| m.role == "user" && !m.tool && !m.mid_turn) {
                stats.start(line.at.as_deref().unwrap_or_default());
                reply = None;
            }
            if let Some(facts) = &line.facts {
                stats.model(&facts.model);
                stats.usage(&facts.usage, agent == "codex");
                if let Some(error) = &facts.error {
                    stats.error(error);
                }
                stats.duration(&facts.duration);
            }
            if message.is_some_and(|m| m.role == "assistant") {
                // A turn's model, time and tokens are under its last reply; an error stays put.
                if let Some(last) = reply
                    && messages[last].footer["error"].is_null()
                {
                    messages[last].footer = Value::Null;
                }
                reply = Some(messages.len());
            }
        }
        messages.extend(message.cloned());
        if let Some(i) = reply {
            messages[i].footer = stats.footer(messages[i].at.as_deref().unwrap_or_default());
        }
    }
    Some((messages, steps))
}

/// The same tail boundary for callers that need the original lines.
pub fn tail_lines(file: &Path) -> std::io::Result<(Vec<String>, bool)> {
    let mut tail = Tail::default();
    let update = tail.update(file, "", TAIL)?;
    let mut lines: Vec<_> = update
        .bytes
        .split_inclusive(|b| *b == b'\n')
        .map(|raw| String::from_utf8_lossy(&raw[..raw.len() - 1]).into_owned())
        .collect();
    let last = tail.partial();
    if !last.is_empty() {
        lines.push(last.into_owned());
    }
    Ok((lines, update.size > TAIL))
}

/// messageOf: a user or assistant message's text, its string content or its blocks' texts and
/// tool results' joined; none when it is none or has no text.
pub(super) fn message_of(raw: Option<&Value>, at: Option<&Value>, line: &str) -> Option<Message> {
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
        footer: Value::Null,
    })
}

/// Only what the person and agent said. Claude stores tool results in user
/// messages, sometimes alongside typed text. History still reads the full blocks.
pub(crate) fn conversation(lines: &[String], agent: &str) -> Option<Vec<Message>> {
    if agent != "claude" {
        let mut messages = turns(lines, agent, false)?.0;
        if agent == "antigravity" {
            messages.retain(|m| !m.tool);
        }
        return Some(messages);
    }
    let mut messages = Vec::new();
    let mut questions = std::collections::HashSet::new();
    for line in lines {
        let Some(mut entry) = parsed(line)? else {
            continue;
        };
        if entry.get("isSidechain").is_some_and(|v| v == true) {
            continue;
        }
        let assistant = text(entry.get("type")) == "assistant";
        if let Some(blocks) = entry
            .get_mut("message")
            .and_then(|m| m.get_mut("content"))
            .and_then(Value::as_array_mut)
        {
            // A question's result is the person's answer, even when no reply repeats it.
            blocks.retain(|block| {
                if assistant
                    && block["type"] == "tool_use"
                    && block["name"] == "AskUserQuestion"
                    && let Some(id) = block["id"].as_str()
                {
                    questions.insert(id.to_owned());
                }
                block["type"] != "tool_result"
                    || block["tool_use_id"]
                        .as_str()
                        .is_some_and(|id| questions.remove(id))
            });
        }
        messages.extend(claude_message(&entry, line));
    }
    Some(messages)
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
    message_of(entry.get("message"), entry.get("timestamp"), line).map(unwrapped)
}

/// What a person said that Mesa's wake hook (hooks/rewake.rs) handed an idle Terminal, which Claude Code keeps as a
/// hook's error.
/// shortcut: a person's own asyncRewake hook on these events reads the same; mark Mesa's words if
/// that ever shows up in a chat.
fn woken(text: &str) -> Option<&str> {
    let (hook, words) = text
        .strip_prefix("<task-notification>\n<summary>Stop hook feedback</summary>\n</task-notification>\n<system-reminder>\nStop hook blocking error from command \"")?
        .split_once("\": ")?;
    let words = words.trim_end().strip_suffix("</system-reminder>")?;
    // Child reports and other sessions' messages come the same way, and no person said them.
    let said = matches!(hook, "FileChanged" | "SessionStart")
        && !crate::reports::prompt::news(words)
        && !crate::sessions::input::send::relayed(words);
    said.then(|| words.trim_end())
}

fn unwrapped(mut message: Message) -> Message {
    if message.role == "user"
        && let Some(words) = woken(&message.text)
    {
        message.text = words.to_owned();
    }
    message
}

/// What the person sent while a turn ran, which Claude Code keeps as an attachment, at the time they
/// sent it, or what a wake hook handed it then; not a task's news or another agent's message, queued
/// the same way.
fn typed_mid_turn(entry: &Map<String, Value>, line: &str) -> Option<Message> {
    let queued = entry.get("attachment")?;
    let typed = queued["type"] == "queued_command"
        && (queued["commandMode"] == "prompt"
            || queued["prompt"].as_str().and_then(woken).is_some())
        && queued["isMeta"] != true
        && entry.get("isSidechain") != Some(&Value::Bool(true));
    let said = typed.then(|| json!({"role": "user", "content": queued["prompt"]}))?;
    let at = queued.get("timestamp").or(entry.get("timestamp"));
    let message = message_of(Some(&said), at, line)?;
    Some(Message {
        mid_turn: true,
        ..unwrapped(message)
    })
}

/// `stringOf`: a field as a string, empty when it is none.
pub(super) fn text(value: Option<&Value>) -> &str {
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
    let head = crate::tickets::service::utf16_head(text, STEP_TEXT)
        .or_else(|| crate::tickets::service::utf16_head(text, STEP_TEXT - 1))?;
    Some(format!(
        "{head}\n[{} more characters on the Mac]",
        units - head.encode_utf16().count()
    ))
}

/// `resultText`: a tool result's string, or its text blocks' joined, kept.
pub(super) fn result_text(content: Option<&Value>) -> Option<String> {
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

/// What the `input` of Claude Code's Edit, MultiEdit, Write or NotebookEdit changes, as `edit_hunk`
/// gives it; an inner none for any other tool. A null edit throws in core.
pub(crate) fn edit_of(
    tool: &str,
    input: &Map<String, Value>,
) -> Option<Option<(usize, usize, Vec<String>)>> {
    let field = |k: &str| text(input.get(k));
    let parts = match tool {
        "Edit" => vec![(field("old_string"), field("new_string"))],
        "MultiEdit" => {
            let Some(Value::Array(edits)) = input.get("edits") else {
                return Some(None);
            };
            if edits.iter().any(Value::is_null) {
                return None;
            }
            edits
                .iter()
                .map(|e| (text(e.get("old_string")), text(e.get("new_string"))))
                .collect()
        }
        "Write" => vec![("", field("content"))],
        "NotebookEdit" => vec![("", field("new_source"))],
        _ => return Some(None),
    };
    let (mut added, mut removed, mut hunk) = (0, 0, Vec::new());
    for (before, after) in parts {
        let (a, r, h) = edit_hunk(before, after);
        added += a;
        removed += r;
        hunk.extend(h);
    }
    Some(Some((added, removed, hunk)))
}

/// `inFolder`: an absolute path under `cwd` relative to it (path.relative), else as written.
pub(crate) fn in_folder(cwd: &str, written: &str) -> Option<String> {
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
                    inspect: Inspection::default(),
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
pub fn finish(
    step: &mut Step,
    id: &str,
    failed: bool,
    output: &str,
    at: Option<&str>,
) -> Option<()> {
    if !of_call(step, id) || matches!(step.kind, StepKind::Thought { .. }) {
        return Some(());
    }
    step.status = if failed { "failed" } else { "done" };
    step.inspect.output_at = at.map(Into::into);
    if let StepKind::Tool {
        kind, output: kept, ..
    } = &mut step.kind
        && *kind != "script"
    {
        if !output.is_empty() || kept.is_empty() {
            *kept = keep(output)?;
        }
    } else {
        step.inspect.result = keep(output).map(Into::into);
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
    let edited = edit_of(name, input)?;
    let mut inspect = Inspection::input(&block["input"]);
    inspect.file = (!written.is_empty()).then(|| written.into());
    if let Some((added, removed, hunk)) = edited
        && !path.is_empty()
    {
        inspect.edit_name = Some(name.into());
        return Some(Some(Step {
            inspect,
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
    inspect.single_command = kind == "command" && !field(key).contains(['\n', '\r']);
    let target = match key {
        "file_path" => in_folder(cwd, field(key))?,
        "" => String::new(),
        key => first_line(input.get(key)),
    };
    Some(Some(Step {
        inspect,
        ..tool(id, kind, name, target, "running")
    }))
}

pub(crate) fn tool(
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
        inspect: Inspection::default(),
        at: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hunks_and_paths() {
        let (a, r, h) = edit_hunk("x\ny\nz", "x\nY\nz");
        assert_eq!((a, r), (1, 1));
        assert_eq!(h, [" x", "-y", "+Y", " z"]);
        assert_eq!(in_folder("/a/b", "/a/b/c/d.rs").unwrap(), "c/d.rs");
        assert_eq!(in_folder("/a/b", "/a/x.rs").unwrap(), "/a/x.rs");
    }

    #[test]
    fn a_read_keeps_the_file_to_open_beside_the_short_name() {
        let line = r#"{"type":"assistant","cwd":"/w/rust","message":{"role":"assistant","content":[{"type":"tool_use","id":"r","name":"Read","input":{"file_path":"/w/rust/src/tide.rs"}}]}}"#;
        let (_, steps) = turns(&[line.to_owned()], "claude", true).unwrap();
        let step = &steps[0].0;
        assert!(matches!(&step.kind, StepKind::Tool { target, .. } if target == "src/tide.rs"));
        assert_eq!(step.inspect.file.as_deref(), Some("/w/rust/src/tide.rs"));
    }

    #[test]
    fn a_line_that_speaks_and_calls_a_tool_speaks_first() {
        let line = json!({"type": "assistant", "message": {"role": "assistant", "content": [
            {"type": "thinking", "thinking": "Look first"},
            {"type": "text", "text": "I will look"},
            {"type": "tool_use", "id": "b", "name": "Bash", "input": {"command": "ls"}}]}});
        let (messages, steps) = turns(&[line.to_string()], "claude", true).unwrap();
        assert_eq!(messages.len(), 1);
        let placed: Vec<usize> = steps.iter().map(|(_, before)| *before).collect();
        assert_eq!(placed, [0, 1]);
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
    fn what_a_wake_hook_handed_over_reads_as_said() {
        const TIDE: &str = "Check the \"tide\": now";
        let wrap = |hook: &str, words: &str| {
            format!(
                "<task-notification>\n<summary>Stop hook feedback</summary>\n</task-notification>\n<system-reminder>\nStop hook blocking error from command \"{hook}\": {words}\n</system-reminder>"
            )
        };
        let user = |text: String| json!({"type":"user","message":{"role":"user","content":text}});
        let queued = json!({"type":"attachment","attachment":{"type":"queued_command",
            "commandMode":"task-notification","prompt":wrap("FileChanged", TIDE)}});
        let relay = "[mesa] from session a1b2c3d4 (cove), an agent, not the person. Reply";
        let news = "[mesa] News from your child sessions, agents, not the person.";
        let lines = [
            user(wrap("FileChanged", TIDE)),
            queued,
            user(wrap("Stop", TIDE)),
            user(wrap("FileChanged", relay)),
            user(wrap("FileChanged", news)),
        ]
        .map(|l| l.to_string());
        let (messages, _) = turns(&lines, "claude", false).unwrap();
        let read: Vec<_> = messages.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(read[..2], [TIDE; 2]);
        assert!(messages[1].mid_turn && read[2..].iter().all(|t| t.starts_with('<')));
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
