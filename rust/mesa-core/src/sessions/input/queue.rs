//! Queued messages. Only the phone listener drains phone-queue.json. A Terminal session's
//! messages wait separately for its own agent hook, even when the listener is running.

use crate::cli::dispatch::Call;
use crate::profile::context;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

/// `all`: every held message, oldest first, as QueueSchema reads it (unknown keys stripped,
/// `yes` false when absent); none without a file.
/// shortcut: a file that does not read gives one message, not zod's issue list; write it out
/// as shared/formats/schema.rs does if a broken queue file shows up.
pub fn all(file: &Path) -> Result<Vec<Value>, String> {
    parse(file, crate::shared::state::read_json(file))
}

fn parse(file: &Path, read: Option<Option<Value>>) -> Result<Vec<Value>, String> {
    let invalid = || format!("{}: message queue is invalid", file.display());
    let Some(read) = read else {
        return Err(format!(
            "{}: message queue is not valid JSON",
            file.display()
        ));
    };
    let Some(read) = read else {
        return Ok(Vec::new());
    };
    let held = read.as_array().ok_or_else(invalid)?;
    held.iter()
        .map(|m| {
            let mut out = Map::new();
            for k in ["id", "text", "at"] {
                out.insert(
                    k.into(),
                    Value::String(m[k].as_str().ok_or_else(invalid)?.into()),
                );
            }
            match &m["error"] {
                Value::Null if m.get("error").is_none() => {}
                Value::String(e) => {
                    out.insert("error".into(), Value::String(e.clone()));
                }
                _ => return Err(invalid()),
            }
            out.insert(
                "session".into(),
                Value::String(m["session"].as_str().ok_or_else(invalid)?.into()),
            );
            let yes = match m.get("yes") {
                None => false,
                Some(v) => v.as_bool().ok_or_else(invalid)?,
            };
            out.insert("yes".into(), Value::Bool(yes));
            Ok(Value::Object(out))
        })
        .collect()
}

/// `change`: the held messages changed under the file's lock; an empty queue removes its file.
fn change<R>(file: &Path, next: impl FnOnce(Vec<Value>) -> (Vec<Value>, R)) -> Result<R, String> {
    let changed = crate::shared::state::change_json::<R, String>(file, |current| {
        let held = match parse(file, Some(current.cloned())) {
            Ok(held) => held,
            Err(e) => return crate::shared::state::Change::Fail(e),
        };
        let (kept, result) = next(held);
        if kept.is_empty() {
            return crate::shared::state::Change::Remove(result);
        }
        // parseWith: what is written is the schema's reading, its keys in its order.
        match parse(file, Some(Some(Value::Array(kept)))) {
            Ok(valid) => crate::shared::state::Change::Next(Value::Array(valid), result),
            Err(e) => crate::shared::state::Change::Fail(e),
        }
    });
    changed.unwrap_or_else(|| Err(format!("{}: message queue is locked", file.display())))
}

/// `add`: a reply held for `session` until its turn ends.
pub fn add(file: &Path, session: &str, text: &str, yes: bool) -> Result<(), String> {
    let id = crate::shared::state::uuid().ok_or("no id")?;
    let id = if file.ends_with(TERMINAL) {
        format!("m-{id}")
    } else {
        id
    };
    let at = crate::shared::state::now_iso();
    change(file, |mut held| {
        held.push(json!({"id": id, "text": text, "at": at, "session": session, "yes": yes}));
        (held, ())
    })
}

/// `remove`: message `id` taken out; false when it was no longer queued.
pub fn remove(file: &Path, id: &str) -> Result<bool, String> {
    change(file, |held| {
        let found = held.iter().any(|m| m["id"] == id);
        (held.into_iter().filter(|m| m["id"] != id).collect(), found)
    })
}

/// `fail`: the message kept with why it could not be typed.
pub fn fail(file: &Path, id: &str, error: &str) -> Result<(), String> {
    change(file, |held| {
        let held = held
            .into_iter()
            .map(|mut m| {
                if m["id"] == id
                    && let Some(map) = m.as_object_mut()
                {
                    map.insert("error".into(), json!(error));
                }
                m
            })
            .collect();
        (held, ())
    })
}

/// Claude Code replaces longer hook context with a preview. Never split a prompt.
pub const CONTEXT_CHARS: usize = 10_000;

const TERMINAL: &str = "session-queue.json";

pub fn terminal(call: &Call) -> PathBuf {
    Path::new(&context::path_of(call, "root")).join(TERMINAL)
}

/// In a Mesa window only the recipient may read or cancel its queued messages.
fn visible(call: &Call, message: &Value) -> bool {
    let dir = context::path_of(call, "sessions");
    super::send::caller(call, Path::new(&dir)).is_some_and(|(caller, inside)| {
        !inside || caller.is_some_and(|r| message["session"] == r["id"])
    })
}

pub fn listed(call: &Call) -> Result<Vec<Value>, String> {
    let phone = crate::phone::answer::queue_file(call)?;
    let mut entries = Vec::new();
    for (file, source) in [(phone, "phone"), (terminal(call), "terminal")] {
        for mut m in all(&file)? {
            if source == "terminal" && !visible(call, &m) {
                continue;
            }
            m.as_object_mut().unwrap().remove("yes");
            m["from"] = json!(source);
            entries.push(m);
        }
    }
    Ok(entries)
}

pub fn cancel(call: &Call, id: &str) -> Result<bool, String> {
    if !id.starts_with("m-") {
        return remove(&crate::phone::answer::queue_file(call)?, id);
    }
    change(&terminal(call), |mut held| {
        let before = held.len();
        held.retain(|m| m["id"] != id || !visible(call, m));
        let removed = held.len() != before;
        (held, removed)
    })
}

/// Claim a FIFO batch under the same lock as send and cancel. The rest wait for another hook.
pub fn claim(call: &Call, session: &str, budget: usize) -> Option<String> {
    let file = terminal(call);
    if !file.exists() || crate::signin::may_work().is_err() {
        return None;
    }
    change(&file, |mut held| {
        let mut left = budget;
        let mut batch = Vec::new();
        held.retain(|m| {
            if m["session"] != session {
                return true;
            }
            let text = m["text"].as_str().unwrap();
            let size = text.encode_utf16().count() + if batch.is_empty() { 0 } else { 2 };
            if size > left {
                left = 0;
                return true;
            }
            left -= size;
            batch.push(text.to_owned());
            false
        });
        (held, (!batch.is_empty()).then(|| batch.join("\n\n")))
    })
    .ok()
    .flatten()
}
