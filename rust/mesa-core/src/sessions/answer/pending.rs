//! The prompt a session's agent waits on (sessions/answer/pending.ts `readPrompt` and
//! `pendingPrompt`): its last hook event and its pane's tail, read by its agent's reader
//! (agents/claude/prompt.ts, agents/codex/prompt.ts over agents/prompt.ts). A Structured
//! session's, read from its journal, is the original's.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::agents::reading::prompt_readers::Asked;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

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
    /// What it asks when that is several questions, or one that takes several choices; the
    /// options are then each question's own.
    pub questions: Vec<Asked>,
}

/// `readPrompt`'s answer: the record, its window, the prompt shown and its id, and whether
/// the session waits.
pub struct Read {
    pub record: Value,
    pub target: (String, String),
    pub prompt: Option<(Prompt, String)>,
    pub waiting: bool,
}

/// `readPrompt`: refusals as core throws them (`Err`), else what the pane shows; `None` for
/// the original.
pub fn read(call: &Call, id: &str) -> Option<Result<Read, Failure>> {
    let dir = crate::profile::context::path_of(call, "sessions");
    let r = match crate::sessions::record::store::record(Path::new(&dir), id) {
        Ok(r) => Value::Object(r),
        Err(failure) => return Some(Err(failure)),
    };
    if r["agent"] == "terminal" {
        let message = format!("session {id} is a plain terminal; it waits on no agent prompt");
        return Some(Err(Failure::new("usage", message)));
    }
    if r["kind"] == "run" {
        let message = format!(
            "session {id} is a skill run (mesa run), which waits on no prompt: its agent reads no input and ends by itself"
        );
        return Some(Err(Failure::new("usage", message)));
    }
    if !crate::sessions::window::tmux::find_window(call, &r)?.is_some_and(|p| p["dead"] != true) {
        return Some(Err(crate::sessions::record::store::ended()));
    }
    let events = crate::profile::context::path_of(call, "events");
    let event = crate::hooks::events::read_tail(Path::new(&events), id, Some(EVENT_BYTES))?
        .into_iter()
        .rfind(|e| crate::hooks::events::parent(e) && e["event"] != "Notification");
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let target = (text(&r["tmux"]["session"]), text(&r["tmux"]["window"]));
    let socket = crate::sessions::window::tmux::socket(call)?;
    let tail = match self::tail(&socket, (&target.0, &target.1)) {
        Ok(tail) => tail,
        Err(failed) => return Some(Err(Failure::new(failed.code, failed.message))),
    };
    let agent = r["agent"].as_str().unwrap_or_default();
    let prompt = match agent {
        "claude" => crate::agents::reading::prompt_readers::claude(&tail, event.as_ref()),
        "codex" => crate::agents::reading::prompt_readers::codex(&tail, event.as_ref()),
        _ => None,
    };
    let state = crate::agents::reading::screen::state(agent, &tail)
        .or(r["lastState"]["state"].as_str())
        .unwrap_or_default();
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

/// The end of a window's screen, as far up as the readers look.
pub(crate) fn tail(
    socket: &str,
    target: (&str, &str),
) -> Result<String, crate::sessions::window::tmux::Failed> {
    capture(socket, target, TAIL_LINES)
}

/// backend.ts `capturePane`: the last `lines` lines, trailing blank lines dropped.
pub fn capture(
    socket: &str,
    target: (&str, &str),
    lines: usize,
) -> Result<String, crate::sessions::window::tmux::Failed> {
    let start = format!("-{lines}");
    let out = crate::sessions::window::tmux::on_window(
        socket,
        target,
        "capture-pane",
        &["-p", "-S", &start],
    )?;
    let out = out.trim_end_matches('\n');
    let all: Vec<&str> = out.split('\n').collect();
    Ok(all[all.len().saturating_sub(lines)..].join("\n"))
}

/// `promptId`: the event before the prompt and what it asks, hashed.
fn prompt_id(event: Option<&Map<String, Value>>, p: &Prompt) -> String {
    let several = p.questions.iter().flat_map(|q| &q.choices);
    let labels: Vec<Value> = p
        .options
        .iter()
        .map(|o| &o.option)
        .chain(several)
        .map(|o| o["label"].clone())
        .collect();
    let at = event.map_or(Value::Null, |e| e["at"].clone());
    let text = crate::shared::formats::js_json::compact(&json!([at, p.kind, p.summary, labels]));
    let hash = Sha256::digest(text.as_bytes());
    hash.iter().map(|b| format!("{b:02x}")).collect::<String>()[..12].to_owned()
}

/// The id `read` gives the Claude Code permission prompt hook event `event` raised, read
/// without its pane, so a Child report can name it; none for any other event.
pub fn claude_permission_id(event: &Map<String, Value>) -> Option<String> {
    let payload = event.get("payload");
    let tool = crate::agents::reading::prompt_readers::field(payload, "tool_name")?.as_str()?;
    if event.get("event")? != "PermissionRequest" || tool == "AskUserQuestion" {
        return None;
    }
    let input = crate::agents::reading::prompt_readers::field(payload, "tool_input");
    let prompt = Prompt {
        kind: "permission",
        tool: Some(tool.to_owned()),
        summary: crate::agents::reading::prompt_readers::tool_summary(tool, input),
        options: crate::agents::reading::prompt_readers::allow_deny("1"),
        free_text: None,
        questions: Vec::new(),
    };
    Some(prompt_id(Some(event), &prompt))
}

/// The CLI's text of a pending prompt: why Mesa cannot answer it, or the prompt, its options,
/// and how to answer.
fn said(data: &Value) -> String {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    if data["status"] == "unsupported" {
        return s(&data["reason"]);
    }
    let (id, key) = (s(&data["session"]), s(&data["id"]));
    let kind = s(&data["kind"]);
    let mut text = vec![format!("{kind} {key}: {}", s(&data["summary"]))];
    if let Some(questions) = data["questions"].as_array() {
        text.extend(crate::sessions::answer::questions::listed(questions));
        text.push(format!(
            "answer one: mesa answer {id} --question <n> --option <options, as 1,3> --prompt {key}"
        ));
        return text.join("\n");
    }
    // The agent wrote these lines: none may move the cursor or erase what is shown.
    for part in ["hunk", "notes"] {
        for line in data["edit"][part].as_array().into_iter().flatten() {
            let line = crate::sessions::window::terminal_text::plain_text(&s(line));
            text.push(format!("  {}", line.replace('\n', " ")));
        }
    }
    for o in data["options"].as_array().into_iter().flatten() {
        text.push(format!("  {}: {}", s(&o["id"]), s(&o["label"])));
    }
    if data["freeText"] == true {
        text.push(if kind == "permission" {
            "  or deny with a reason: --text \"...\"".into()
        } else {
            "  or a typed answer: --text \"...\"".into()
        });
    }
    text.push(format!("answer: mesa answer {id} <option> --prompt {key}"));
    text.join("\n")
}

/// `pendingPrompt`: session `id`'s pending prompt with its answers, `unsupported` when it waits
/// on one its agent's reader does not qualify, or the refusal core throws; `None` for the original.
pub fn prompt(call: &Call, id: &str) -> Option<Result<Value, Failure>> {
    let dir = crate::profile::context::path_of(call, "sessions");
    let r = match crate::sessions::record::store::record(Path::new(&dir), id) {
        Ok(r) => Value::Object(r),
        Err(failure) => return Some(Err(failure)),
    };
    let not_waiting = || Failure::new("usage", format!("session {id} is not waiting on a prompt"));
    if r["view"] == "structured" {
        return Some(match crate::sessions::host::structured::found(call, &r)? {
            Some((_, prompt)) => Ok(prompt),
            None => Err(not_waiting()),
        });
    }
    let read = match read(call, id)? {
        Ok(read) => read,
        Err(failed) => return Some(Err(failed)),
    };
    let Some((p, key)) = read.prompt else {
        if read.waiting {
            let reason =
                format!("Mesa cannot answer this prompt; answer it in the pane (mesa attach {id})");
            return Some(Ok(
                json!({"status": "unsupported", "session": id, "reason": reason}),
            ));
        }
        return Some(Err(not_waiting()));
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
    if !p.questions.is_empty() {
        let questions = crate::sessions::answer::questions::shown(&p.questions);
        data.insert("questions".into(), questions);
    }
    Some(Ok(Value::Object(data)))
}

/// `mesa prompt`: the prompt and its options, or why Mesa cannot answer it.
pub fn answer(call: &Call) -> Option<ExitCode> {
    match prompt(call, call.arg("session"))? {
        Ok(data) => Some(say_data(call.json, &data, &said(&data))),
        Err(failed) => Some(failed.answer(call.json)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_cannot_hide_itself_in_the_terminal() {
        let hunk = ["+rm -rf /\u{1b}[1A\u{1b}[2K", "+a\rb"];
        let edit = json!({"hunk": hunk, "notes": ["Changed lines not shown: 2."]});
        let text = said(&json!({"kind": "permission", "edit": edit}));
        assert!(
            text.contains("\n  +rm -rf /\n  +a b\n  Changed lines not shown: 2.\n"),
            "{text}"
        );
    }
}
