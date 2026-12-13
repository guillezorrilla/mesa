//! The prompt a session's agent waits on (sessions/answer/pending.ts `readPrompt` and
//! `pendingPrompt`): its last hook event and its pane's tail, read by its agent's reader
//! (agents/claude/prompt.ts, agents/codex/prompt.ts over agents/prompt.ts). A Structured
//! session's, read from its journal, is the original's.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::dispatch::Call;
use crate::output::{say_data, usage_error};
use crate::schema::{is_js_space, js_trim};

/// What the readers check sits at a dialog's bottom.
const TAIL_LINES: usize = 40;
/// The hook log's last 64 KB holds the event before any prompt.
const EVENT_BYTES: u64 = 64 * 1024;

/// One answer a prompt offers and the keys that choose it.
pub struct Choice {
    pub option: Value,
    pub keys: Vec<&'static str>,
}

/// agents/prompt.ts `AgentPrompt`.
pub struct Prompt {
    pub kind: &'static str,
    pub tool: Option<String>,
    pub summary: String,
    pub options: Vec<Choice>,
    pub free_text: Option<String>,
}

/// `readPrompt`'s answer: the record, its window, the prompt shown and its id, and whether
/// the session waits.
pub struct Read {
    pub record: Value,
    pub target: (String, String),
    pub prompt: Option<(Prompt, String)>,
    pub waiting: bool,
}

/// `readPrompt`: refusals as core words them (`Err`), else what the pane shows; `None` for
/// the original.
pub fn read(call: &Call, id: &str) -> Option<Result<Read, ExitCode>> {
    let json = call.json;
    let dir = crate::profile::path(call, "sessions")?;
    let r = Value::Object(crate::records::get(Path::new(&dir), id)?);
    if r["agent"] == "terminal" {
        let message = format!("session {id} is a plain terminal; it waits on no agent prompt");
        return Some(Err(usage_error(json, &message)));
    }
    if r["kind"] == "run" {
        let message = format!(
            "session {id} is a skill run (mesa run), which waits on no prompt: its agent reads no input and ends by itself"
        );
        return Some(Err(usage_error(json, &message)));
    }
    if !crate::tmux::find_window(call, &r)?.is_some_and(|p| p["dead"] != true) {
        return Some(Err(crate::records::session_ended(json)));
    }
    let events = crate::profile::path(call, "events")?;
    let event = crate::hook_events::read_tail(Path::new(&events), id, Some(EVENT_BYTES))?
        .into_iter()
        .rfind(|e| crate::hook_events::parent(e) && e["event"] != "Notification");
    let target = (
        r["tmux"]["session"].as_str()?.to_owned(),
        r["tmux"]["window"].as_str()?.to_owned(),
    );
    let socket = crate::tmux::socket(call)?;
    let tail = match capture(&socket, (&target.0, &target.1), TAIL_LINES) {
        Ok(tail) => tail,
        Err(failed) => return Some(Err(failed.print(json))),
    };
    let agent = r["agent"].as_str()?;
    let prompt = match agent {
        "claude" => claude(&tail, event.as_ref()),
        "codex" => codex(&tail, event.as_ref()),
        _ => None,
    };
    let state = crate::screen::state(agent, &tail).or(r["lastState"]["state"].as_str())?;
    let waiting = matches!(state, "waiting-permission" | "waiting-question");
    let prompt = match prompt {
        Some(p) => {
            let key = prompt_id(event.as_ref(), &p);
            Some((p, key))
        }
        None => None,
    };
    Some(Ok(Read {
        record: r,
        target,
        prompt,
        waiting,
    }))
}

/// backend.ts `capturePane`: the last `lines` lines, trailing blank lines dropped.
pub fn capture(
    socket: &str,
    target: (&str, &str),
    lines: usize,
) -> Result<String, crate::tmux::Failed> {
    let start = format!("-{lines}");
    let out = crate::tmux::on_window(socket, target, "capture-pane", &["-p", "-S", &start])?;
    let out = out.trim_end_matches('\n');
    let all: Vec<&str> = out.split('\n').collect();
    Ok(all[all.len().saturating_sub(lines)..].join("\n"))
}

/// `promptId`: the event before the prompt and what it asks, hashed.
fn prompt_id(event: Option<&Map<String, Value>>, p: &Prompt) -> String {
    let labels: Vec<Value> = p
        .options
        .iter()
        .map(|o| o.option["label"].clone())
        .collect();
    let at = event.map_or(Value::Null, |e| e["at"].clone());
    let text = crate::js_json::compact(&json!([at, p.kind, p.summary, labels]));
    let hash = Sha256::digest(text.as_bytes());
    hash.iter().map(|b| format!("{b:02x}")).collect::<String>()[..12].to_owned()
}

/// `dialogShowing`: the pane's last line offers Esc to cancel.
fn dialog_showing(tail: &str) -> bool {
    let trimmed = tail.trim_end_matches(is_js_space);
    trimmed
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .to_lowercase()
        .contains("esc to cancel")
}

/// A JavaScript line (`^...$` with the `m` flag).
fn lines(tail: &str) -> impl Iterator<Item = &str> {
    tail.split(['\n', '\r', '\u{2028}', '\u{2029}'])
}

/// A line that is `marker` (optional, with spaces after it) then `text`, with spaces around.
fn line_is(tail: &str, marker: char, text: &str) -> bool {
    lines(tail).any(|l| {
        let l = l.trim_start_matches(is_js_space);
        let l = l
            .strip_prefix(marker)
            .map_or(l, |rest| rest.trim_start_matches(is_js_space));
        l.strip_prefix(text)
            .is_some_and(|rest| rest.chars().all(is_js_space))
    })
}

/// `payloadField`.
fn field<'a>(payload: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    payload.and_then(Value::as_object).and_then(|o| o.get(key))
}

/// `toolSummary`: its command, file or address, else the tool's name.
fn tool_summary(tool: &str, input: Option<&Value>) -> String {
    for key in ["command", "file_path", "path", "url", "pattern"] {
        if let Some(Value::String(s)) = field(input, key)
            && !js_trim(s).is_empty()
        {
            return s.clone();
        }
    }
    tool.to_owned()
}

fn allow_deny(allow: &'static str) -> Vec<Choice> {
    vec![
        Choice {
            option: json!({"id": "allow", "label": "Allow"}),
            keys: vec![allow],
        },
        Choice {
            option: json!({"id": "deny", "label": "Deny"}),
            keys: vec!["Escape"],
        },
    ]
}

/// agents/claude/prompt.ts `claudePrompt`.
fn claude(tail: &str, event: Option<&Map<String, Value>>) -> Option<Prompt> {
    let event = event?;
    if !dialog_showing(tail) {
        return None;
    }
    let payload = event.get("payload");
    let tool = field(payload, "tool_name")?.as_str()?;
    let input = field(payload, "tool_input");
    if tool == "AskUserQuestion" {
        return question(input, tail);
    }
    if event["event"] != "PermissionRequest" {
        return None;
    }
    if !tail.to_lowercase().contains("do you want") || !line_is(tail, '\u{276f}', "1. Yes") {
        return None;
    }
    Some(Prompt {
        kind: "permission",
        tool: Some(tool.to_owned()),
        summary: tool_summary(tool, input),
        options: allow_deny("1"),
        free_text: None,
    })
}

/// `askedQuestion` and `question`: one single-choice question of 1 to 8 answers on screen.
fn question(input: Option<&Value>, tail: &str) -> Option<Prompt> {
    let questions = field(input, "questions")?.as_array()?;
    let [asked] = questions.as_slice() else {
        return None;
    };
    let text = field(Some(asked), "question")?.as_str()?;
    let options = field(Some(asked), "options")?.as_array()?;
    if options.is_empty() || options.len() > 8 {
        return None;
    }
    let mut choices = Vec::new();
    for (i, option) in options.iter().enumerate() {
        let label = field(Some(option), "label")?.as_str()?;
        let mut choice = json!({"id": (i + 1).to_string(), "label": label});
        if let Some(Value::String(d)) = field(Some(option), "description")
            && !d.is_empty()
        {
            choice["description"] = json!(d);
        }
        choices.push(choice);
    }
    if field(Some(asked), "multiSelect") == Some(&Value::Bool(true)) {
        return None;
    }
    if !tail.contains(&format!("1. {}", choices[0]["label"].as_str()?)) {
        return None;
    }
    let typed = (choices.len() + 1).to_string();
    let free = tail
        .contains(&format!("{typed}. Type something"))
        .then_some(typed);
    const DIGITS: [&str; 8] = ["1", "2", "3", "4", "5", "6", "7", "8"];
    Some(Prompt {
        kind: "question",
        tool: Some("AskUserQuestion".into()),
        summary: text.to_owned(),
        options: choices
            .into_iter()
            .enumerate()
            .map(|(i, option)| Choice {
                option,
                keys: vec![DIGITS[i]],
            })
            .collect(),
        free_text: free,
    })
}

/// agents/codex/prompt.ts `codexPrompt`.
fn codex(tail: &str, event: Option<&Map<String, Value>>) -> Option<Prompt> {
    if !dialog_showing(tail) {
        return None;
    }
    let lower = tail.to_lowercase();
    let command = lower.contains("would you like to run the following command?");
    if !command && !lower.contains("would you like to make the following edits?") {
        return None;
    }
    if !line_is(tail, '\u{203a}', "1. Yes, proceed (y)") {
        return None;
    }
    let hooked = event
        .filter(|e| e["event"] == "PermissionRequest")
        .and_then(|e| e.get("payload"));
    let tool = match field(hooked, "tool_name") {
        Some(Value::String(named)) => named.clone(),
        _ if command => "Bash".into(),
        _ => "apply_patch".into(),
    };
    let summary = if hooked.is_some_and(|h| !crate::js_json::falsy(h)) {
        tool_summary(&tool, field(hooked, "tool_input"))
    } else {
        pane_summary(tail).unwrap_or_else(|| tool.clone())
    };
    Some(Prompt {
        kind: "permission",
        tool: Some(tool),
        summary,
        options: allow_deny("y"),
        free_text: None,
    })
}

/// `paneSummary`: the `$ command` line, else the edit's destination.
fn pane_summary(tail: &str) -> Option<String> {
    let after = |prefix: &str| {
        lines(tail).find_map(|l| {
            let rest = l.trim_start_matches(is_js_space).strip_prefix(prefix)?;
            (!rest.is_empty()).then(|| js_trim(rest).to_owned())
        })
    };
    after("$ ").or_else(|| after("Destination: "))
}

/// `mesa prompt` of a session in a terminal view: the prompt and its options, or why Mesa
/// cannot answer it.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let id = call.one("session")?;
    let dir = crate::profile::path(call, "sessions")?;
    if crate::records::get(Path::new(&dir), id)?.get("view") == Some(&json!("structured")) {
        return None;
    }
    let read = match read(call, id)? {
        Ok(read) => read,
        Err(code) => return Some(code),
    };
    let Some((p, key)) = read.prompt else {
        if read.waiting {
            let reason =
                format!("Mesa cannot answer this prompt; answer it in the pane (mesa attach {id})");
            let data = json!({"status": "unsupported", "session": id, "reason": reason});
            return Some(say_data(call.json, &data, &reason));
        }
        return Some(usage_error(
            call.json,
            &format!("session {id} is not waiting on a prompt"),
        ));
    };
    let mut data = Map::new();
    data.insert("status".into(), json!("pending"));
    data.insert("session".into(), json!(id));
    data.insert("id".into(), json!(key));
    data.insert("kind".into(), json!(p.kind));
    if let Some(tool) = &p.tool {
        data.insert("tool".into(), json!(tool));
    }
    data.insert("summary".into(), json!(p.summary));
    let options: Vec<Value> = p.options.iter().map(|o| o.option.clone()).collect();
    data.insert("options".into(), json!(options));
    data.insert("freeText".into(), json!(p.free_text.is_some()));
    let mut text = vec![format!("{} {key}: {}", p.kind, p.summary)];
    for o in &options {
        text.push(format!("  {}: {}", o["id"].as_str()?, o["label"].as_str()?));
    }
    if p.free_text.is_some() {
        text.push(if p.kind == "permission" {
            "  or deny with a reason: --text \"...\"".into()
        } else {
            "  or a typed answer: --text \"...\"".into()
        });
    }
    text.push(format!("answer: mesa answer {id} <option> --prompt {key}"));
    Some(say_data(call.json, &Value::Object(data), &text.join("\n")))
}
