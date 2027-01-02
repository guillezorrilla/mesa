//! The person's unsent Chat messages. Only explicit submissions enter this file. A bot's
//! activity, its held messages and the host's journal are never a source of editable work.
mod assist;
pub(crate) mod attachments;
mod servers;

use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::send;
use crate::cli::{
    dispatch::Call,
    output::{Failure, say_data},
};
use crate::sessions::host::session::journal_file;
use crate::shared::state;

#[derive(Default, Deserialize, Serialize)]
struct Entry {
    id: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    files: Vec<attachments::File>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    editing: bool,
}

pub fn path(call: &Call, id: &str) -> PathBuf {
    journal_file(call, id).with_extension("queue.json")
}

/// Makes the folder `file` goes in, this user's alone.
fn folder(file: &Path) -> Result<(), Failure> {
    std::fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(file.parent().unwrap())
        .map_err(|e| Failure::internal(e.to_string()))
}

fn read(file: &Path) -> Result<Vec<Entry>, Failure> {
    match std::fs::read(file) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).map_err(|_| Failure::internal("Unreadable Chat queue"))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(Failure::internal(e.to_string())),
    }
}

pub fn queue(file: &Path) -> Result<Value, Failure> {
    read(file).map(|entries| json!(entries))
}

fn save(file: &Path, entries: &[Entry]) -> Result<(), Failure> {
    state::written(file, json!(entries).to_string().as_bytes(), 0o600)
}

pub fn answer(call: &Call) -> ExitCode {
    action(call).unwrap_or_else(|e| e.answer(call.json))
}

fn action(call: &Call) -> Result<ExitCode, Failure> {
    let id = call.arg("session");
    let input: Value = serde_json::from_str(&crate::cli::piped::own_stdin())
        .map_err(|_| Failure::usage("Expected a Chat action as JSON on stdin"))?;
    let action = input["action"].as_str().unwrap_or_default();
    if action == "fork" {
        let read = match crate::sessions::native::chat::read(call)
            .ok_or_else(|| Failure::internal("Cannot read chat"))?
        {
            Ok(read) => read,
            Err(code) => return Ok(code),
        };
        let items = read.data["messages"].as_array().unwrap();
        let message = items
            .iter()
            .find(|m| m["id"] == input["id"] && m["from"] == "agent")
            .ok_or_else(|| Failure::usage("No such reply in this chat"))?;
        let point = message["forkPoint"]
            .as_str()
            .ok_or_else(|| Failure::usage("No native fork point for this reply"))?;
        let at = message["at"]
            .as_str()
            .and_then(crate::shared::formats::schema::iso_ms)
            .ok_or_else(|| Failure::usage("No time for this reply"))?;
        let native = read
            .record
            .get("agentSessionId")
            .and_then(Value::as_str)
            .ok_or_else(|| Failure::usage("No conversation to fork"))?;
        let config = crate::profile::config::opened(call)?;
        return crate::sessions::start::fork::forked(
            call,
            config,
            id,
            Some((point, &state::iso(at + 1), native)),
        );
    }
    if matches!(action, "rewrite" | "summary" | "aside" | "mcp") {
        let sessions = crate::profile::context::path_of(call, "sessions");
        let record = crate::sessions::record::store::record(Path::new(&sessions), id)?;
        let data = assist::run(call, &record, action, &input)?;
        return Ok(say_data(call.json, &data, &data.to_string()));
    }
    let file = path(call, id);
    folder(&file)?;
    let data = if action == "attach" {
        attachments::stage(call, id, &input)?
    } else {
        let mut entry: Entry = serde_json::from_value(input.clone())
            .map_err(|_| Failure::usage("Expected a message id and valid attachments"))?;
        if entry.id.is_empty()
            || entry.id.len() > 80
            || !entry
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(Failure::usage("Invalid Chat send id"));
        }
        entry.error = None;
        change(call, id, action, entry, input["yes"] == true)?
    };
    Ok(say_data(call.json, &data, &data.to_string()))
}

// Serialize claims with edits and cancellation. Never retry an uncertain delivery automatically.
fn change(call: &Call, id: &str, action: &str, entry: Entry, yes: bool) -> Result<Value, Failure> {
    let file = path(call, id);
    state::locked(&file, || {
        let sessions = crate::profile::context::path_of(call, "sessions");
        let r = crate::sessions::record::store::record(Path::new(&sessions), id)?;
        let agent = r["agent"].as_str().unwrap_or_default();
        let mut entries = read(&file)?;
        if action == "remind"
            && (!entries.is_empty()
                || r.get("lastState").is_none_or(|s| s["state"] != "idle")
                || r.contains_key("limited")
                || yes
                || {
                    let typed = crate::shared::text::untrusted::typeable(&entry.text);
                    let text = crate::shared::formats::schema::js_trim(&typed);
                    text.is_empty() || text.starts_with('/')
                }
                || !entry.files.is_empty())
        {
            return Err(Failure::usage(
                "Goal paused. Check the session and its queue before resuming.",
            ));
        }
        let index = entries.iter().position(|m| m.id == entry.id);
        let missing = || Failure::usage("That message is no longer queued");
        if action == "cancel" {
            entries.remove(index.ok_or_else(missing)?);
            save(&file, &entries)?;
            return Ok(json!({"id":entry.id,"queue":entries}));
        }
        if r.get("view") != Some(&json!("structured"))
            || r["kind"] != "interactive"
            || r.contains_key("endedAt")
        {
            return Err(Failure::usage(
                "Delivery requires a live Structured session",
            ));
        }
        if matches!(action, "steer" | "convert") && agent == "antigravity" {
            return Err(Failure::usage("Antigravity only accepts the next turn"));
        }
        if action == "next"
            && (entries.is_empty()
                || entries[0].error.is_some()
                || entries[0].editing
                || r.contains_key("limited"))
        {
            return Ok(json!({"queue":entries}));
        }
        let index = if action == "next" { Some(0) } else { index };
        let target = match action {
            "next" | "deliver" | "convert" => &entries[index.ok_or_else(missing)?],
            "edit" | "queue" | "send" | "steer" | "remind" => &entry,
            _ => return Err(Failure::usage("Unknown Chat action")),
        };
        if yes && (entry.text != target.text || entry.files != target.files) {
            return Err(Failure::usage(
                "The queued message changed. Review it again.",
            ));
        }
        let send_id = target.id.clone();
        let journal = crate::sessions::host::session::read_journal(&journal_file(call, id))
            .ok_or_else(|| Failure::internal("Cannot check delivery"))?;
        let delivered = journal
            .lines()
            .rev()
            .filter(|l| l.contains("sendId"))
            .any(|line| {
                serde_json::from_str::<Value>(line).is_ok_and(|v| v["sent"]["sendId"] == send_id)
            });
        if delivered {
            if let Some(i) = index {
                entries.remove(i);
                save(&file, &entries)?;
            }
            return Ok(json!({"id":send_id,"queue":entries,"sent":true}));
        }
        let (text, images) = attachments::prepare(call, id, agent, target)?;
        if text.trim().is_empty() {
            return Err(Failure::usage("Nothing to send"));
        }
        if action == "queue" || action == "edit" {
            if action == "edit" {
                entries[index.ok_or_else(missing)?] = entry;
            } else if index.is_none() {
                entries.push(entry);
            }
            save(&file, &entries)?;
            return Ok(json!({"id":send_id,"queue":entries}));
        }
        if matches!(action, "send" | "steer") && index.is_some() {
            return Err(Failure::usage("Already queued"));
        }
        let flags = send::Flags {
            no_from: true,
            yes,
            images: &images,
            send_id: Some(&send_id),
            delivery: Some(match action {
                "deliver" | "remind" => "next",
                "convert" => "steer",
                _ => action,
            }),
            ..Default::default()
        };
        // Automatic reminders must be refused, never held for a paused bot.
        let result = if index.is_some() || action == "remind" {
            send::sent_with(call, id, &text, None, flags)
        } else {
            send::sent_as(call, id, &text, None, flags)
        };
        let mut done = match result {
            Some(Ok(done)) => done,
            refused => {
                let error = match refused {
                    Some(Err(send::Refused::Failed(e))) => e,
                    _ => Failure::internal("Could not confirm delivery"),
                };
                if let Some(i) = index {
                    entries[i].error = Some(error.message.clone());
                    save(&file, &entries)?;
                }
                return Err(error);
            }
        };
        if let Some(i) = index {
            entries.remove(i);
            save(&file, &entries)?;
        }
        done.result.insert("id".into(), json!(send_id));
        done.result.insert("queue".into(), json!(entries));
        done.result.insert("receipt".into(), done.receipt);
        if let Some(warning) = done.warning {
            done.result.insert("warning".into(), json!(warning));
        }
        Ok(Value::Object(done.result))
    })
    .ok_or_else(|| Failure::new("locked", "Chat queue is busy"))?
}

/// Host turn completion, including when the person has already opened a different chat.
pub fn advance(call: &Call, id: &str) {
    if path(call, id).is_file() {
        let (call, id) = (call.clone(), id.to_owned());
        std::thread::spawn(move || {
            let _ = change(&call, &id, "next", Entry::default(), false);
        });
    }
}
