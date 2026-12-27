//! sessions/native/responses.ts: a session's recent native replies with exact source and text
//! revisions (`sessionResponses`, what `mesa chat` reads too), `mesa review responses` listing
//! them, and `mesa review preview` checking a passage of one (`previewResponseReview`). `None`
//! is unsure: a line the readers leave to the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agents::reading::turns::{Step, StepKind};
use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};
use crate::shared::formats::schema::js_trim;

pub(crate) const MAX_TEXT: usize = 64 << 10;
const MAX_RESPONSES: usize = 30;
const MAX_PASSAGE: usize = 8 << 10;
const MAX_COMMENT: usize = 4 << 10;

/// A reply of the agent (NativeResponse).
pub struct Reply {
    pub footer: Value,
    pub source: String,
    pub revision: String,
    pub text: String,
    pub blocks: Vec<String>,
    pub at: Option<String>,
    pub truncated: bool,
}

/// A prompt or a slash command the person wrote among the replies, with how many are newer.
pub struct Said {
    pub source: String,
    pub revision: String,
    pub text: String,
    pub at: Option<String>,
    pub output: Option<String>,
    pub error: bool,
    pub command: bool,
    pub newer: usize,
}

/// sessionResponses: the replies newest first, what the person said among them, the steps
/// between (each with how many replies are newer), and why none can be read.
pub struct Responses {
    pub rows: Vec<Reply>,
    pub said: Vec<Said>,
    /// Each step, the newer replies, and the newer messages including prompts and commands.
    pub steps: Vec<(Step, usize, usize)>,
    pub current: Option<String>,
    pub truncated: bool,
    pub unavailable: Option<&'static str>,
    /// The agent and its conversation id, which every reply names.
    agent: &'static str,
    native: String,
}

fn sha(text: &str) -> String {
    crate::shared::hash::sha256(text.as_bytes())
}

/// `text.slice(0, MAX_TEXT)`.
/// shortcut: a cut through a surrogate pair drops its half, where JS keeps it.
fn capped(text: &str) -> String {
    let head = |n| crate::tickets::service::utf16_head(text, n);
    head(MAX_TEXT)
        .or_else(|| head(MAX_TEXT - 1))
        .unwrap_or_default()
        .to_owned()
}

/// promptOf: `text` trimmed, none when blank or injected.
fn prompt_of(text: &str) -> Option<&str> {
    const INJECTED: [&str; 4] = ["<", "Caveat:", "# AGENTS.md", "The following is the Codex"];
    let prompt = js_trim(text);
    (!prompt.is_empty() && !INJECTED.iter().any(|s| prompt.starts_with(s))).then_some(prompt)
}

/// transcript-commands.ts commandOf: the command a user message holds as typed, or what one
/// printed (`Err`, with whether to stderr).
fn command_of(text: &str) -> Option<Result<String, (String, bool)>> {
    if !text
        .trim_start_matches(crate::shared::formats::schema::is_js_space)
        .starts_with('<')
    {
        return None;
    }
    let tag = |name: &str| -> Option<&str> {
        let open = format!("<{name}>");
        let at = text.find(&open)? + open.len();
        let end = text[at..].find(&format!("</{name}>"))?;
        Some(&text[at..at + end])
    };
    if let Some(name) = tag("command-name").map(js_trim).filter(|n| !n.is_empty()) {
        let args = tag("command-args").map(js_trim).unwrap_or("");
        return Some(Ok(if args.is_empty() {
            name.to_owned()
        } else {
            format!("{name} {args}")
        }));
    }
    if let Some(out) = tag("local-command-stdout") {
        return Some(Err((js_trim(out).to_owned(), false)));
    }
    tag("local-command-stderr").map(|out| Err((js_trim(out).to_owned(), true)))
}

/// sessionResponses for record `r` of session `id`, the newest `limit`; `None` when unsure.
pub fn read(
    r: &Map<String, Value>,
    id: &str,
    limit: usize,
    json: bool,
) -> Option<Result<Responses, ExitCode>> {
    read_last(r, id, limit, json, crate::agents::reading::turns::TAIL)
}

/// `read` over the last `bytes` of the transcript.
pub fn read_last(
    r: &Map<String, Value>,
    id: &str,
    limit: usize,
    json: bool,
    bytes: u64,
) -> Option<Result<Responses, ExitCode>> {
    let agent = r.get("agent").and_then(Value::as_str);
    if r.get("kind") != Some(&json!("interactive")) || agent == Some("terminal") {
        let message = format!("session {id} has no interactive agent responses");
        return Some(Err(usage_error(json, &message)));
    }
    let none = |why| {
        Some(Ok(Responses {
            rows: Vec::new(),
            said: Vec::new(),
            steps: Vec::new(),
            current: None,
            truncated: false,
            unavailable: Some(why),
            agent: "",
            native: String::new(),
        }))
    };
    // The record schema keeps agentSessionId a string.
    let native = r
        .get("agentSessionId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if native.is_empty() {
        return none("Native conversation ID is not available yet");
    }
    let agent = match agent {
        Some("claude") => "claude",
        Some("codex") => "codex",
        Some("antigravity") => "antigravity",
        // An agent with no transcripts here has none to show.
        _ => return none("Native transcript is not available"),
    };
    let home = crate::profile::context::home();
    let Some(file) =
        crate::sessions::native::conversation_search::transcript(&home, agent, native)?
    else {
        return none("Native transcript is not available");
    };
    let turns = super::transcript::turns(&file, agent, bytes)?;
    let (messages, placed) = (&turns.messages, &turns.steps);
    let mut rows = Vec::new();
    let mut said = Vec::new();
    let mut steps = Vec::new();
    let mut next = placed.len();
    let mut i = messages.len();
    while i > 0 && rows.len() < limit {
        i -= 1;
        // The steps after message i, before the replies read so far.
        while next > 0 && placed[next - 1].1 > i {
            next -= 1;
            steps.push((placed[next].0.clone(), rows.len(), rows.len() + said.len()));
        }
        let message = &messages[i];
        let person = message.role == "user" && !message.tool;
        if person && let Some(prompt) = prompt_of(&message.text) {
            said.push(Said {
                source: sha(&message.line),
                revision: sha(prompt),
                text: capped(prompt),
                at: message.at.clone(),
                output: None,
                error: false,
                command: false,
                newer: rows.len(),
            });
        }
        if person && let Some(Ok(command)) = command_of(&message.text) {
            // What it printed is the next message, when it printed anything.
            let printed = messages
                .get(i + 1)
                .filter(|m| m.role == "user")
                .and_then(|m| command_of(&m.text));
            let (output, error) = match printed {
                Some(Err((output, error))) => (Some(capped(&output)), error),
                _ => (None, false),
            };
            said.push(Said {
                source: sha(&message.line),
                revision: sha(&message.line),
                text: command,
                at: message.at.clone(),
                output,
                error,
                command: true,
                newer: rows.len(),
            });
        }
        if message.role != "assistant" {
            continue;
        }
        let text = capped(&message.text);
        let cut = text.len() < message.text.len();
        rows.push(Reply {
            footer: message.footer.clone(),
            source: sha(&message.line),
            revision: sha(&message.text),
            blocks: reply_blocks(&text, cut),
            text,
            at: message.at.clone(),
            truncated: cut,
        });
    }
    // Every message read: the steps before the first are older than every reply.
    if rows.len() < limit {
        while next > 0 {
            next -= 1;
            steps.push((placed[next].0.clone(), rows.len(), rows.len() + said.len()));
        }
    }
    let truncated = turns.truncated || rows.len() == limit;
    // currentStep: the last step, when nothing was said after it and it still runs or is a thought.
    let current = placed
        .last()
        .filter(|(step, before)| {
            *before >= messages.len()
                && (matches!(step.kind, StepKind::Thought { .. }) || step.status == "running")
        })
        .map(|(step, _)| step.id.clone());
    Some(Ok(Responses {
        rows,
        said,
        steps,
        current,
        truncated,
        unavailable: None,
        agent,
        native: native.to_owned(),
    }))
}

/// lib/code-fence.ts opensFence: the marker (three or more ` or ~ after at most three spaces) and
/// the spaces before it.
pub(crate) fn opens_fence(line: &str) -> Option<(String, &str)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    let c = rest.chars().next().filter(|c| *c == '\x60' || *c == '~')?;
    let n = rest.chars().take_while(|x| *x == c).count();
    if n < 3 {
        return None;
    }
    // A backtick fence's info string has no backtick: ```a``` on one line is inline code.
    if c == '\x60' && rest[n..].contains('\x60') {
        return None;
    }
    Some((rest[..n].to_owned(), &line[..indent]))
}

/// closesFence: a fence of the same character, at least as long, with nothing after it.
pub(crate) fn closes_fence(line: &str, marker: &str) -> bool {
    match opens_fence_raw(line) {
        Some((found, after)) => {
            found.starts_with(&marker[..1])
                && found.len() >= marker.len()
                && js_trim(after).is_empty()
        }
        None => false,
    }
}

/// The FENCE match of `line`: its marker and what follows it.
fn opens_fence_raw(line: &str) -> Option<(&str, &str)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    let c = rest.chars().next().filter(|c| *c == '\x60' || *c == '~')?;
    let n = rest.chars().take_while(|x| *x == c).count();
    (n >= 3).then(|| (&rest[..n], &rest[n..]))
}

/// replyBlocks: each fenced block's contents, the opening fence's indentation left off; a blank
/// one left out, and an unclosed one too when the reply was cut.
fn reply_blocks(text: &str, cut: bool) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut open: Option<(String, String)> = None;
    let mut lines: Vec<&str> = Vec::new();
    for line in text.split('\n') {
        match &open {
            None => open = opens_fence(line).map(|(m, i)| (m, i.to_owned())),
            Some((marker, _)) if closes_fence(line, marker) => {
                blocks.push(lines.join("\n"));
                open = None;
                lines.clear();
            }
            Some((_, indent)) => {
                lines.push(line.strip_prefix(indent.as_str()).unwrap_or_else(|| {
                    line.trim_start_matches(crate::shared::formats::schema::is_js_space)
                }))
            }
        }
    }
    if open.is_some() && !cut {
        blocks.push(lines.join("\n"));
    }
    blocks.retain(|b| !js_trim(b).is_empty());
    blocks
}

/// A step as TranscriptStep's JSON, with how many replies are newer.
fn step_json(step: &Step, newer: usize, newer_messages: usize) -> Value {
    let mut v = match &step.kind {
        StepKind::Tool {
            kind,
            name,
            target,
            output,
        } => json!({"type": "tool", "id": step.id, "kind": kind, "name": name, "target": target,
            "status": step.status, "output": output}),
        StepKind::Edit {
            path,
            added,
            removed,
            hunk,
        } => json!({"type": "edit", "id": step.id, "path": path, "added": added,
            "removed": removed, "hunk": hunk, "status": step.status}),
        StepKind::Thought { text } => json!({"type": "thought", "id": step.id, "text": text}),
    };
    v["newer"] = json!(newer);
    v["newerMessages"] = json!(newer_messages);
    v
}

/// The record's review events, their keys in the schema's order as zod gives them back.
fn reviews(r: &Map<String, Value>) -> Vec<Value> {
    const KEYS: [&str; 17] = [
        "type", "at", "id", "source", "revision", "passage", "comment", "kind", "notes", "path",
        "baseKind", "base", "staged", "url", "selector", "status", "reason",
    ];
    r.get("events")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|e| e.get("type") == Some(&json!("review")))
        .map(|e| {
            KEYS.iter()
                .filter_map(|k| Some(((*k).to_owned(), e.get(*k)?.clone())))
                .collect::<Map<_, _>>()
                .into()
        })
        .collect()
}

/// The record of the session the call names, or core's error printed.
fn record(call: &Call) -> Result<Map<String, Value>, ExitCode> {
    let sessions = crate::profile::context::path_of(call, "sessions");
    crate::sessions::record::store::record(Path::new(&sessions), call.arg("session"))
        .map_err(|f| f.answer(call.json))
}

/// `mesa review responses <session>`.
pub fn list(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.arg("session");
    let r = match record(call) {
        Ok(r) => r,
        Err(code) => return Some(code),
    };
    let read = match read(&r, id, MAX_RESPONSES, json)? {
        Ok(read) => read,
        Err(code) => return Some(code),
    };
    let profile = crate::profile::context::current(call);
    let rows: Vec<Value> = read
        .rows
        .iter()
        .map(|row| {
            let mut v = json!({"profile": profile, "session": id, "agent": read.agent,
                "nativeSessionId": read.native, "source": row.source, "revision": row.revision,
                "text": row.text, "blocks": row.blocks});
            if let Some(at) = &row.at {
                v["at"] = json!(at);
            }
            v["truncated"] = json!(row.truncated);
            v
        })
        .collect();
    let said = |command: bool| -> Vec<Value> {
        read.said
            .iter()
            .enumerate()
            .filter(|(_, s)| s.command == command)
            .map(|(index, s)| {
                let mut v = json!({"revision": s.revision});
                v[if command { "command" } else { "text" }] = json!(s.text);
                if let Some(output) = &s.output {
                    v["output"] = json!(output);
                }
                if s.error {
                    v["error"] = json!(true);
                }
                if let Some(at) = &s.at {
                    v["at"] = json!(at);
                }
                v["newer"] = json!(s.newer);
                v["newerMessages"] = json!(s.newer + index);
                v
            })
            .collect()
    };
    let steps: Vec<Value> = read
        .steps
        .iter()
        .map(|(s, n, messages)| step_json(s, *n, *messages))
        .collect();
    let mut data = json!({"rows": rows, "prompts": said(false), "commands": said(true),
        "steps": steps});
    if let Some(current) = &read.current {
        data["current"] = json!(current);
    }
    data["reviews"] = json!(reviews(&r));
    data["truncated"] = json!(read.truncated);
    let text = match read.unavailable {
        Some(why) => {
            data["unavailable"] = json!(why);
            why.to_owned()
        }
        None if read.rows.is_empty() => "No responses yet".to_owned(),
        None => read
            .rows
            .iter()
            .map(|row| {
                format!(
                    "{} {}",
                    &row.source[..12],
                    row.text.split('\n').next().unwrap_or("")
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
    };
    Some(say_data(json, &data, &text))
}

/// `Number(flag)` when it is a whole number of at least 0.
fn number(call: &Call, flag: &str) -> Option<usize> {
    let value = call.flag(flag);
    if crate::shared::formats::schema::js_trim(value).is_empty() {
        return Some(0);
    }
    usize::try_from(crate::sessions::record::lookups::whole(value)?).ok()
}

/// `mesa review preview <session>` and `review send`, past the profile check (sessions/record/lookups.rs):
/// previewResponseReview, printed or sent (sessions/input/review_send.rs).
pub fn preview(call: &Call) -> Option<ExitCode> {
    let checked = match checked(call)? {
        Ok(checked) => checked,
        Err(code) => return Some(code),
    };
    if call.name == "review send" {
        let id = call.arg("session");
        return crate::sessions::input::review_send::send(
            call,
            id,
            "response",
            &checked,
            "response review",
        );
    }
    // INFALLIBLE: checked's prompt is a string it formats.
    let prompt = checked["prompt"].as_str().expect("prompt is a string");
    Some(say_data(call.json, &checked, prompt))
}

/// previewResponseReview's checked preview, or its refusal printed.
fn checked(call: &Call) -> Option<Result<Value, ExitCode>> {
    let json = call.json;
    let id = call.arg("session");
    let (start, end) = (number(call, "start"), number(call, "end"));
    let (source, revision) = (call.flag("source"), call.flag("revision"));
    let comment = call.flag("comment");
    let r = match record(call) {
        Ok(r) => r,
        Err(code) => return Some(Err(code)),
    };
    let read = match read(&r, id, MAX_RESPONSES, json)? {
        Ok(read) => read,
        Err(code) => return Some(Err(code)),
    };
    let Some(row) = read
        .rows
        .iter()
        .find(|row| row.source == source && row.revision == revision)
    else {
        let message = "the response changed or left the recent transcript; choose it again";
        return Some(Err(fail(json, "locked", message)));
    };
    let units: Vec<u16> = row.text.encode_utf16().collect();
    // Number(flag) that is no whole number is no passage.
    let (Some(start), Some(end)) = (start, end) else {
        return Some(Err(usage_error(
            json,
            "select a passage from this response",
        )));
    };
    if end <= start || end > units.len() {
        return Some(Err(usage_error(
            json,
            "select a passage from this response",
        )));
    }
    // A passage that cuts a surrogate pair keeps its half as U+FFFD, where JS keeps the half.
    let passage = String::from_utf16_lossy(&units[start..end]);
    if passage.len() > MAX_PASSAGE {
        return Some(Err(usage_error(json, "selected passage exceeds 8 KiB")));
    }
    if js_trim(comment).is_empty() || comment.contains('\0') || comment.len() > MAX_COMMENT {
        let message = "review comment must be 1-4096 bytes and contain no NUL";
        return Some(Err(usage_error(json, message)));
    }
    let quoted = crate::shared::formats::js_json::compact(&json!(passage));
    let prompt = format!(
        "Review your response in native conversation {} (source {}).\nQuoted passage: {quoted}\nComment: {comment}",
        read.native,
        &row.source[..12]
    );
    let key =
        crate::shared::formats::js_json::compact(&json!([source, revision, start, end, comment]));
    let data = json!({"id": sha(&key), "target": id, "source": row.source,
        "revision": row.revision, "passage": passage, "comment": comment, "prompt": prompt});
    Some(Ok(data))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_prompts_and_blocks() {
        assert_eq!(
            command_of("<command-name>/model</command-name><command-args> opus </command-args>"),
            Some(Ok("/model opus".to_owned()))
        );
        assert_eq!(
            command_of(" <local-command-stderr> no </local-command-stderr>"),
            Some(Err(("no".to_owned(), true)))
        );
        assert_eq!(prompt_of("  hi  "), Some("hi"));
        assert_eq!(prompt_of("Caveat: x"), None);
        assert_eq!(
            reply_blocks("a\n  \x60\x60\x60js\n  x\n y\n\x60\x60\x60\nb", false),
            ["x\ny"]
        );
        assert_eq!(reply_blocks("~~~\nopen", true), Vec::<String>::new());
        assert_eq!(
            reply_blocks("\x60\x60\x60a\x60\x60\x60\nz", false),
            Vec::<String>::new()
        );
    }
}
