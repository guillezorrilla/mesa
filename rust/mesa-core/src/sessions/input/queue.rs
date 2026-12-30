//! Queued messages. Only the phone listener drains phone-queue.json. A Terminal session's
//! messages wait separately for its own agent hook, even when the listener is running.

use super::handoff::{self, Outcome};
use crate::agents::codex::queue::Thread;
use crate::cli::dispatch::Call;
use crate::profile::context;
use std::collections::HashSet;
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
            if !file.ends_with(TERMINAL)
                && let Some(photos) = m.get("photoRevisions")
            {
                let items = photos.as_array().ok_or_else(invalid)?;
                if !(1..=4).contains(&items.len())
                    || !items.iter().all(|item| {
                        item.as_str().is_some_and(|hash| {
                            hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
                        })
                    })
                {
                    return Err(invalid());
                }
                out.insert("photoRevisions".into(), photos.clone());
            }
            if file.ends_with(TERMINAL)
                && let Some(sender) = m.get("sender")
            {
                let id = sender
                    .as_str()
                    .filter(|s| context::is_session_id(s))
                    .ok_or_else(invalid)?;
                out.insert("sender".into(), json!(id));
            }
            if file.ends_with(TERMINAL)
                && let Some(task) = m.get("task")
            {
                out.insert("task".into(), json!(task.as_str().ok_or_else(invalid)?));
            }
            if file.ends_with(TERMINAL) && m.get("person").is_some() {
                out.insert(
                    "person".into(),
                    json!(m["person"].as_bool().ok_or_else(invalid)?),
                );
            }
            if let Some(flag) = m.get("uncertain") {
                out.insert(
                    "uncertain".into(),
                    json!(flag.as_bool().ok_or_else(invalid)?),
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

#[derive(Default)]
pub(crate) struct Origin<'a> {
    pub sender: Option<&'a str>,
    pub task: Option<&'a str>,
    pub person: bool,
}

/// `add`: a reply held for `session` until its turn ends.
pub(crate) fn add(
    call: &Call,
    file: &Path,
    session: &str,
    text: &str,
    yes: bool,
    origin: Origin,
    native: Option<Thread<'_>>,
) -> Result<Outcome, String> {
    let id = crate::shared::state::uuid().ok_or("no id")?;
    let id = if file.ends_with(TERMINAL) {
        format!("m-{id}")
    } else {
        id
    };
    let at = crate::shared::state::now_iso();
    let mut outcome = Outcome::Retry;
    let saved = change(file, |mut held| {
        let mut message = json!({"id": id, "text": text, "at": at, "session": session, "yes": yes});
        if file.ends_with(TERMINAL) {
            // Sleep takes the same lock. Never commit to a watcher that just went away.
            let dir = context::path_of(call, "sessions");
            if !super::send::find(Path::new(&dir), session)
                .flatten()
                .is_some_and(|r| r.get("sleeping").is_none() && r.get("endedAt").is_none())
            {
                return (held, false);
            }
        }
        if origin.person {
            message["person"] = json!(true);
        }
        if let Some(sender) = origin.sender {
            message["sender"] = json!(sender);
        }
        if let Some(task) = origin.task {
            message["task"] = json!(task);
        }
        held.push(message);

        if let Some(thread) = native {
            let (status, mut attempted) =
                batch(file, &mut held, session, CONTEXT_CHARS, false, |text| {
                    if thread.accepted(text) {
                        Outcome::Accepted
                    } else {
                        Outcome::Uncertain
                    }
                });
            if attempted.last().is_some_and(|m| m["id"] == id) {
                outcome = status;
                attempted.pop();
            }
            if status == Outcome::Accepted {
                record(call, session, &mut held, attempted);
            }
        }
        (held, true)
    });
    if matches!(saved, Ok(false)) {
        return Err("session went to sleep or became unavailable, retry the send".into());
    }
    // A failed final save cannot undo an attempt. The checkpoint is still on disk.
    match outcome {
        Outcome::Retry => saved.map(|_| outcome),
        _ => Ok(if saved.is_ok() {
            outcome
        } else {
            Outcome::Uncertain
        }),
    }
}

/// The attachment list belongs to the same locked queue entry as its editable text.
pub(crate) fn hold_photos(
    file: &Path,
    session: &str,
    id: &str,
    text: &str,
    yes: bool,
    photos: &[String],
) -> Result<(), String> {
    change(file, |mut held| {
        held.push(
            json!({"id":id, "session":session, "at":crate::shared::state::now_iso(),
            "text":text,"yes":yes,"photoRevisions":photos}),
        );
        (held, ())
    })
}

/// Revisions have already been validated by parse.
pub(crate) fn photos(item: &Value) -> Vec<String> {
    item["photoRevisions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect()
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

pub(crate) const TERMINAL: &str = "session-queue.json";

pub fn terminal(call: &Call) -> PathBuf {
    Path::new(&context::path_of(call, "root")).join(TERMINAL)
}

/// The ids waiting in `session`'s Terminal inbox, none when it does not read.
pub(crate) fn inbox(call: &Call, session: &str) -> Option<HashSet<String>> {
    let held = all(&terminal(call)).ok()?;
    let own = held.iter().filter(|m| m["session"] == session);
    own.map(|m| m["id"].as_str().map(str::to_owned)).collect()
}

/// In a Mesa window only the recipient may read or cancel its queued messages.
fn visible(call: &Call) -> impl Fn(&Value) -> bool {
    let dir = context::path_of(call, "sessions");
    let window = super::send::caller(call, Path::new(&dir));
    move |session| {
        window.as_ref().is_some_and(|(caller, inside)| {
            !*inside || caller.as_ref().is_some_and(|r| session == &r["id"])
        })
    }
}

pub fn listed(call: &Call) -> Result<Vec<Value>, String> {
    let phone = crate::phone::answer::queue_file(call)?;
    let mut entries = Vec::new();
    let visible = visible(call);
    for (file, source) in [(phone, "phone"), (terminal(call), "terminal")] {
        for mut m in all(&file)? {
            if source == "terminal" && !visible(&m["session"]) {
                // A sender can track its own message, never read or cancel another inbox.
                if call.name != "queue list" || !m["sender"].is_string() || !visible(&m["sender"]) {
                    continue;
                }
                m["text"] = match m["task"].as_str() {
                    Some(task) => json!(format!("Outgoing follow-up {task}")),
                    None => json!("Outgoing message"),
                };
            }
            if m.get("photoRevisions").is_some() {
                let text = m["text"].as_str().unwrap();
                m["text"] = json!(crate::phone::answer::photos::quoted(
                    call,
                    text,
                    &photos(&m)
                ));
                m.as_object_mut().unwrap().remove("photoRevisions");
            }
            m.as_object_mut().unwrap().remove("person");
            m.as_object_mut().unwrap().remove("task");
            m.as_object_mut().unwrap().remove("yes");
            m.as_object_mut().unwrap().remove("sender");
            if m["uncertain"] == true {
                m["error"] = json!(handoff::UNCERTAIN);
            }
            m["from"] = json!(source);
            entries.push(m);
        }
    }
    entries.extend(
        crate::reports::recovery::uncertain(call)
            .into_iter()
            .filter(|m| visible(&m["session"])),
    );
    entries.sort_by(|a, b| a["at"].as_str().cmp(&b["at"].as_str()));
    Ok(entries)
}

pub fn cancel(call: &Call, id: &str) -> Result<bool, String> {
    if let Some(report) = id.strip_prefix("r-") {
        return crate::reports::recovery::dismiss(call, report, visible(call));
    }
    if !id.starts_with("m-") {
        return remove(&crate::phone::answer::queue_file(call)?, id);
    }
    let visible = visible(call);
    change(&terminal(call), |mut held| {
        let before = held.len();
        held.retain(|m| m["id"] != id || !visible(&m["session"]));
        let removed = held.len() != before;
        (held, removed)
    })
}

/// Claim the queued spec before launching a successor with it. A crash during launch must
/// leave the attempt visible for inspection, never available to the old worker's hook.
pub(crate) fn claim_follow(call: &Call, session: &str, task: &str) -> Result<String, String> {
    change(&terminal(call), |mut held| {
        let claimed = held
            .iter_mut()
            .find(|m| m["session"] == session && m["task"] == task && m["uncertain"] != true)
            .map(|m| {
                m["uncertain"] = json!(true);
                m["id"].as_str().unwrap().to_owned()
            });
        (held, claimed)
    })?
    .ok_or_else(|| {
        format!("Check mesa queue list {session} and the conversation before handing off {task}.")
    })
}

/// A definite failure before launch leaves the original hook responsible for delivery.
pub(crate) fn release_follow(call: &Call, id: &str) -> Result<(), String> {
    change(&terminal(call), |mut held| {
        if let Some(m) = held.iter_mut().find(|m| m["id"] == id) {
            m.as_object_mut().unwrap().remove("uncertain");
        }
        (held, ())
    })
}

/// Write a FIFO batch while holding the send/cancel lock. On a broken pipe keep the batch.
/// An interrupted attempt remains inspectable and never joins a later batch.
/// Return true only when the inbox was readable and had no eligible message.
pub fn deliver(
    call: &Call,
    session: &str,
    budget: usize,
    person_only: bool,
    write: impl FnOnce(&str) -> bool,
) -> bool {
    let file = terminal(call);
    if matches!(file.try_exists(), Ok(false)) {
        return true;
    }
    if crate::signin::may_work().is_err() {
        return false;
    }
    change(&file, |mut held| {
        if !held.iter().any(|m| eligible(m, session, person_only)) {
            return (held, true);
        }
        let (outcome, messages) = batch(&file, &mut held, session, budget, person_only, |text| {
            if write(text) {
                Outcome::Accepted
            } else {
                Outcome::Retry
            }
        });
        if outcome == Outcome::Accepted {
            record(call, session, &mut held, messages);
        }
        (held, false)
    })
    .unwrap_or(false)
}

// Publish the receipt before releasing the inbox lock or removing the checkpoint.
fn record(call: &Call, session: &str, held: &mut Vec<Value>, delivered: Vec<Value>) {
    let dir = context::path_of(call, "sessions");
    for mut message in delivered {
        let sender = message["sender"].as_str();
        let text = message["text"].as_str().unwrap();
        let body = match (sender, text.split_once('\n')) {
            (Some(_), Some((_, body))) => body,
            _ => text,
        };
        let (received, _) = super::send::recorded(
            Path::new(&dir),
            session,
            sender,
            body.chars().count(),
            message["task"].as_str(),
        );
        if !received {
            message["uncertain"] = json!(true);
            held.push(message);
        }
    }
}

fn eligible(m: &Value, session: &str, person_only: bool) -> bool {
    m["session"] == session && m["uncertain"] != true && (!person_only || m["person"] == true)
}

/// The native queue and the hook take the same oldest whole messages under the same lock.
fn batch(
    file: &Path,
    held: &mut Vec<Value>,
    session: &str,
    mut left: usize,
    person_only: bool,
    write: impl FnOnce(&str) -> Outcome,
) -> (Outcome, Vec<Value>) {
    let mut text = String::new();
    let mut messages = Vec::new();
    for message in held.iter().filter(|m| eligible(m, session, person_only)) {
        // One native user turn must not mix a person's input with a session relay.
        if messages.first().is_some_and(|first: &Value| {
            first.get("sender") != message.get("sender")
                || first.get("person") != message.get("person")
        }) {
            break;
        }
        let body = message["text"].as_str().unwrap();
        let separator = if messages.is_empty() { "" } else { "\n\n" };
        let size = body.encode_utf16().count() + separator.len();
        if size > left {
            break;
        }
        left -= size;
        text.push_str(separator);
        text.push_str(body);
        messages.push(message.clone());
    }
    let ids: Vec<_> = messages.iter().filter_map(|m| m["id"].as_str()).collect();
    if ids.is_empty() || !handoff::checkpoint(file, Value::Array(held.clone()), &ids) {
        return (Outcome::Retry, Vec::new());
    }
    let outcome = write(&text);
    held.retain_mut(|m| {
        if !ids.contains(&m["id"].as_str().unwrap()) {
            return true;
        }
        if outcome == Outcome::Uncertain {
            m["uncertain"] = json!(true);
        }
        outcome != Outcome::Accepted
    });
    (outcome, messages)
}

/// Unconfirmed transfers are set aside for review. A refused reply still holds later replies.
pub(crate) fn next_replies(held: &[Value]) -> impl Iterator<Item = &Value> {
    let mut tried = HashSet::new();
    held.iter().filter(move |item| {
        item["uncertain"] != true
            && tried.insert(item["session"].as_str().unwrap_or_default())
            && item.get("error").is_none()
    })
}

/// The listener's earlier snapshot may have been cancelled or forwarded by another listener.
pub(crate) fn forward(
    file: &Path,
    id: &str,
    send: impl FnOnce(&Value) -> Result<Value, Value>,
) -> Result<(), String> {
    change(file, |mut held| {
        let Some(index) = held
            .iter()
            .position(|m| m["id"] == id && m.get("error").is_none() && m["uncertain"] != true)
        else {
            return (held, ());
        };
        if handoff::checkpoint(file, Value::Array(held.clone()), &[id]) {
            match send(&held[index]) {
                Ok(_) => {
                    held.remove(index);
                }
                Err(e) if e["busy"] == true => {}
                Err(e) if e["unanswered"] == true => held[index]["uncertain"] = json!(true),
                Err(e) => {
                    held[index]["error"] =
                        json!(crate::sessions::host::client::js_string(&e["message"]))
                }
            }
        }
        (held, ())
    })
}

#[test]
fn interrupted_phone_transfer_is_not_forwarded_twice() {
    let dir = std::env::temp_dir().join(format!(
        "mesa-phone-{}",
        crate::shared::state::uuid().unwrap()
    ));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("phone-queue.json");
    let item =
        json!({"id":"one", "session":"a1b2c3d4","text":"Once", "at":"2026-01-01T11:00:00.000Z"});
    let mut later = item.clone();
    later["id"] = json!("two");
    std::fs::write(&file, json!([item, later]).to_string()).unwrap();
    forward(&file, "one", |_| {
        assert_eq!(all(&file).unwrap()[0]["uncertain"], true);
        Err(json!({"unanswered":true}))
    })
    .unwrap();
    forward(&file, "one", |_| panic!("duplicate send")).unwrap();
    let held = all(&file).unwrap();
    assert_eq!(next_replies(&held).next().unwrap()["id"], "two");
    assert!(remove(&file, "one").unwrap());
    forward(&file, "one", |_| panic!("cancelled send")).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_relay_and_a_person_get_separate_turns() {
    let file = std::env::temp_dir().join(crate::shared::state::new_uuid().unwrap());
    let mut held = vec![
        json!({"session":"a1b2c3d4","id":"a","sender":"b2c3d4e5","text":"report"}),
        json!({"session":"a1b2c3d4","id":"b","text":"instruction"}),
        json!({"session":"a1b2c3d4","id":"c","sender":"b2c3d4e5","text":"reply"}),
    ];
    for expected in ["report", "instruction", "reply"] {
        let (_, sent) = batch(&file, &mut held, "a1b2c3d4", 1024, false, |text| {
            assert_eq!(text, expected);
            Outcome::Accepted
        });
        assert_eq!(sent.len(), 1);
    }
    assert!(held.is_empty());
    std::fs::remove_file(file).unwrap();
}
