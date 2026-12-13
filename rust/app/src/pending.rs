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
        "claude" => crate::prompt_readers::claude(&tail, event.as_ref()),
        "codex" => crate::prompt_readers::codex(&tail, event.as_ref()),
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

/// The CLI's text of a pending prompt: why Mesa cannot answer it, or the prompt, its options,
/// and how to answer.
fn said(data: &Value) -> Option<String> {
    if data["status"] == "unsupported" {
        return Some(data["reason"].as_str()?.to_owned());
    }
    let (id, key) = (data["session"].as_str()?, data["id"].as_str()?);
    let (kind, summary) = (data["kind"].as_str()?, data["summary"].as_str()?);
    let mut text = vec![format!("{kind} {key}: {summary}")];
    for o in data["options"].as_array()? {
        text.push(format!("  {}: {}", o["id"].as_str()?, o["label"].as_str()?));
    }
    if data["freeText"] == true {
        text.push(if kind == "permission" {
            "  or deny with a reason: --text \"...\"".into()
        } else {
            "  or a typed answer: --text \"...\"".into()
        });
    }
    text.push(format!("answer: mesa answer {id} <option> --prompt {key}"));
    Some(text.join("\n"))
}

/// `mesa prompt` of a session in a terminal view: the prompt and its options, or why Mesa
/// cannot answer it.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let id = call.one("session")?;
    let dir = crate::profile::path(call, "sessions")?;
    let r = Value::Object(crate::records::get(Path::new(&dir), id)?);
    if r["view"] == "structured" {
        let Some((_, prompt)) = crate::structured::found(call, &r)? else {
            let message = format!("session {id} is not waiting on a prompt");
            return Some(usage_error(call.json, &message));
        };
        return Some(say_data(call.json, &prompt, &said(&prompt)?));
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
    let data = Value::Object(data);
    Some(say_data(call.json, &data, &said(&data)?))
}
