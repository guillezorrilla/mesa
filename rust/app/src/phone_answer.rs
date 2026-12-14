//! packages/core/src/phone/serve/answer.ts `answerCall`: one call from the phone answered through
//! the owners the CLI's commands use, or the message of the error the original throws.
//!
//! shortcut: only the calls below answer yet; the listener stays the original's (phone_pair.rs
//! `serve`) until every call does. The rest are listed in rust/MAP.md's Phone row.

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::phone_rows::Kept;

/// `answerCall(deps, call)` for a call phone_rpc.rs checked.
pub fn answer(call: &Call, kept: &Kept, asked: &Value) -> Result<Value, String> {
    let method = asked["method"].as_str().unwrap_or_default();
    let text = |k: &str| asked[k].as_str().unwrap_or_default();
    match method {
        "sessions" => Ok(json!({"rows": board_rows(call, kept)?})),
        "worktrees" => worktrees(call, text("project")),
        "inbox" => inbox(call),
        "prompt" => prompt(call, text("id")),
        "prompts" => prompts(call),
        "noticesRead" => command(call, &["notifications", "read", "--all"], &[]),
        // The command refuses an empty id as usage; markRead finds no such item.
        "noticeRead" if text("id").is_empty() => Err("no inbox item ".into()),
        "noticeRead" => command(call, &["notifications", "read"], &[text("id")]).map(|_| json!({})),
        "mark" => {
            let how = if asked["unread"] == true {
                "unread"
            } else {
                "read"
            };
            command(call, &[how], &[text("id")]).map(|_| json!({}))
        }
        _ => Err(format!(
            "mesa phone serve does not answer {method} in Rust yet"
        )),
    }
}

/// answer.ts `boardRows`: the phone's rows as the kept look has them, each waiting one with its
/// `ask`, each with how many replies it has queued.
pub fn board_rows(call: &Call, kept: &Kept) -> Result<Vec<Value>, String> {
    let rows = crate::phone_rows::phone_rows(&kept.board(call)?);
    let rows = kept.asked(call, rows);
    let root = crate::profile::path(call, "root").ok_or("no profile")?;
    let held = crate::phone_queue::all(&std::path::Path::new(&root).join("phone-queue.json"))?;
    Ok(crate::phone_rows::queued_rows(rows, &held))
}

/// store.ts `get`'s refusal of an id that names no readable record; `Err` when this port is
/// not sure of the record.
fn known(call: &Call, id: &str) -> Result<(), String> {
    let dir = crate::profile::path(call, "sessions").ok_or("no profile")?;
    let unsure = || format!("mesa phone serve does not read session {id} in Rust yet");
    if !crate::profile::is_session_id(id) {
        return Err(format!("no session {id}"));
    }
    match crate::records::find(std::path::Path::new(&dir), id) {
        Some(Ok(Some(_))) => Ok(()),
        Some(Ok(None)) => Err(format!("no session {id}")),
        _ => Err(unsure()),
    }
}

/// answer.ts `prompt`: session `id`'s pending prompt (pendingPrompt), without its session.
fn prompt(call: &Call, id: &str) -> Result<Value, String> {
    known(call, id)?;
    let read = crate::output::quietly(|| crate::pending::prompt(call, id));
    let mut prompt = read
        .ok_or_else(|| format!("mesa phone serve does not read session {id}'s prompt in Rust yet"))?
        .map_err(|failed| failed.message)?;
    if let Some(map) = prompt.as_object_mut() {
        map.remove("session");
    }
    Ok(prompt)
}

/// answer-steer.ts `prompts`: the saved prompts, each its name and text.
fn prompts(call: &Call) -> Result<Value, String> {
    let file = crate::profile::path(call, "prompts").ok_or("no profile")?;
    let list = crate::prompts::list(std::path::Path::new(&file))
        .ok_or("mesa phone serve does not read these saved prompts in Rust yet")?;
    Ok(json!({"prompts": list}))
}

/// A call answered by the `mesa` command over the same core function, run as its own process:
/// its data, or its error's message, which is the message the function throws. The front door
/// answers it, in Rust or through the original where Rust does not yet.
/// shortcut: a command's own argument checks come first; each call routed here is twin-tested
/// with empty and flag-like values (an empty notice id is the one that differs, answered above).
/// Call each owner as a function instead once it answers every input in Rust.
/// `words` name the command; the phone's `values` come after `--`, so none reads as a flag.
fn command(call: &Call, words: &[&str], values: &[&str]) -> Result<Value, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let profile = crate::profile::name(call).ok_or("no profile")?;
    let ran = std::process::Command::new(exe)
        .args(words)
        .args(["--profile", &profile, "--json", "--"])
        .args(values)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    let read = crate::js_json::parse(&String::from_utf8_lossy(&ran.stdout)).flatten();
    match read {
        Some(Value::Object(mut out)) if out.get("ok") == Some(&Value::Bool(true)) => {
            Ok(out.remove("data").unwrap_or(Value::Null))
        }
        Some(out) if out["error"]["message"].is_string() => {
            Err(crate::host::js_string(&out["error"]["message"]))
        }
        _ => Err(String::from_utf8_lossy(&ran.stderr).trim().to_owned()),
    }
}

/// start.ts `worktrees`: a project's linked worktrees on a branch (`mesa worktrees list`).
fn worktrees(call: &Call, project: &str) -> Result<Value, String> {
    let rows = command(call, &["worktrees", "list"], &[project])?;
    let linked: Vec<Value> = rows
        .as_array()
        .ok_or("worktrees list gave no rows")?
        .iter()
        .filter(|w| !crate::js_json::truthy(&w["main"]) && crate::js_json::truthy(&w["branch"]))
        .map(|w| json!({"path": w["path"], "branch": w["branch"]}))
        .collect();
    Ok(json!({"worktrees": linked}))
}

/// inbox.ts `inbox`: the newest 50 notices (`mesa notifications`), cut to what the phone shows.
fn inbox(call: &Call) -> Result<Value, String> {
    let items = command(call, &["notifications"], &[])?;
    let notices: Vec<Value> = items
        .as_array()
        .ok_or("notifications gave no items")?
        .iter()
        .take(50)
        .map(phone_notice)
        .collect();
    Ok(json!({"notices": notices}))
}

/// inbox.ts `toPhoneNotice`.
fn phone_notice(item: &Value) -> Value {
    let mut notice = json!({"id": item["id"], "kind": item["kind"], "at": item["at"],
        "title": item["title"]});
    if crate::js_json::truthy(&item["detail"]) {
        notice["detail"] = item["detail"].clone();
    }
    notice["read"] = item["read"].clone();
    let target = &item["target"];
    if target["kind"] == "session" {
        let title = match &item["sessionTitle"] {
            Value::Null => target["id"].clone(),
            title => title.clone(),
        };
        notice["session"] = json!({"id": target["id"], "title": title});
    }
    if crate::js_json::truthy(&item["gate"]) {
        notice["gate"] = item["gate"]["id"].clone();
    }
    notice
}
