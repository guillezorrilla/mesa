//! Queued messages. Only the phone listener drains phone-queue.json. A Terminal session's
//! messages wait separately for its own agent hook, even when the listener is running.

use super::handoff::{self, Outcome};
use crate::agents::codex::queue::Thread;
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
            if let Some(at) = m.get("given") {
                out.insert("given".into(), json!(at.as_str().ok_or_else(invalid)?));
            }
            for k in ["uncertain", "refused"] {
                if let Some(flag) = m.get(k) {
                    out.insert(k.into(), json!(flag.as_bool().ok_or_else(invalid)?));
                }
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
            // What a person sent does not wait behind a relay that only a hook would take.
            let whose = if origin.person {
                Whose::Own
            } else {
                Whose::Any
            };
            let (status, mut attempted) =
                batch(file, &mut held, session, CONTEXT_CHARS, whose, |text| {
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
                record(call, session, &mut held, attempted, false);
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

/// A reply the agent does not read as the person's or not yet, kept for the phone to say `why`. It is
/// never sent again, and holds no other reply.
pub(crate) fn keep_told(file: &Path, message: &Value, why: &str) -> Result<(), String> {
    let mut message = message.clone();
    message["uncertain"] = json!(true);
    message["error"] = json!(why);
    change(file, |mut held| {
        held.push(message);
        (held, ())
    })
}

/// Claude Code replaces longer hook context with a preview. Never split a prompt.
pub const CONTEXT_CHARS: usize = 10_000;

pub(crate) const TERMINAL: &str = "session-queue.json";

const GIVEN: &str = "Claude Code has this message and reads it at its next step.";

/// How long Claude Code may hold words of an idle session, whose own hooks run first.
const HELD_MS: i64 = 60_000;

/// Whether the mod took `m` within `ms`.
fn given_within(m: &Value, ms: i64) -> bool {
    m["given"]
        .as_str()
        .and_then(crate::shared::formats::schema::iso_ms)
        .is_some_and(|at| (0..ms).contains(&(crate::shared::state::now_ms() - at)))
}

/// Whether a session with `m` in its queue may not sleep: it waits for a hook, or Claude Code has it now.
pub(crate) fn keeps_awake(m: &Value) -> bool {
    m["uncertain"] != true || given_within(m, HELD_MS)
}

/// Whether Claude Code still holds `m`: a long tool call keeps it back, and a session that ended lost it.
fn with_claude(call: &Call, m: &Value) -> bool {
    if m.get("given").is_none() {
        return false;
    }
    let dir = context::path_of(call, "sessions");
    let id = m["session"].as_str().unwrap_or_default();
    super::send::find(Path::new(&dir), id)
        .flatten()
        .is_some_and(|r| {
            r.get("endedAt").is_none()
                && r.get("sleeping").is_none()
                && (r["lastState"]["state"] != "idle" || given_within(m, HELD_MS))
        })
}

pub fn terminal(call: &Call) -> PathBuf {
    Path::new(&context::path_of(call, "root")).join(TERMINAL)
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
            let given = with_claude(call, &m);
            for k in ["person", "task", "yes", "sender", "given", "refused"] {
                m.as_object_mut().unwrap().remove(k);
            }
            if m["uncertain"] == true && m.get("error").is_none() {
                m["error"] = json!(if given { GIVEN } else { handoff::UNCERTAIN });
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
        let ours = |m: &Value| m["id"] == id && visible(&m["session"]);
        if held.iter().any(|m| ours(m) && with_claude(call, m)) {
            return (held, Err(TOO_LATE.to_owned()));
        }
        let before = held.len();
        held.retain(|m| !ours(m));
        let removed = held.len() != before;
        (held, Ok(removed))
    })?
}

const TOO_LATE: &str = "Claude Code already has this message, so it cannot be taken back. Press Esc in the Terminal to stop its turn.";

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
/// Return true only when the inbox was readable and had no eligible message. `write` is told whether the
/// words are a person's, and `as_user` says that it gives those to the agent as its user's.
pub fn deliver(
    call: &Call,
    session: &str,
    budget: usize,
    whose: Whose,
    as_user: bool,
    write: impl FnOnce(&str, bool) -> bool,
) -> bool {
    let file = terminal(call);
    if matches!(file.try_exists(), Ok(false)) {
        return true;
    }
    if crate::signin::may_work().is_err() {
        return false;
    }
    change(&file, |mut held| {
        let Some(next) = held.iter().find(|m| eligible(m, session, whose)) else {
            return (held, true);
        };
        let person = own(next);
        let (outcome, messages) = batch(&file, &mut held, session, budget, whose, |text| {
            if write(text, person) {
                Outcome::Accepted
            } else {
                Outcome::Retry
            }
        });
        if outcome == Outcome::Accepted {
            record(call, session, &mut held, messages, !(as_user && person));
            // The mod left these words behind the ones that were not for it.
            if held.iter().any(|m| m["session"] == session && for_mod(m)) {
                let dir = context::path_of(call, "sessions");
                crate::hooks::rewake::notify(Path::new(&dir), session);
            }
        }
        (held, false)
    })
    .unwrap_or(false)
}

/// The person's oldest words, for hooks/person.rs to have Claude Code submit, and their ids. They
/// stay here as given until `given` says what became of them. None when the next are not for it.
pub(crate) fn take(call: &Call, session: &str) -> Result<Option<(Vec<String>, String)>, String> {
    let file = terminal(call);
    if matches!(file.try_exists(), Ok(false)) || crate::signin::may_work().is_err() {
        return Ok(None);
    }
    change(&file, |mut held| {
        let next = held.iter().find(|m| eligible(m, session, Whose::Person));
        if !next.is_some_and(submittable) {
            return (held, None);
        }
        let mut said = String::new();
        let (_, messages) = batch(
            &file,
            &mut held,
            session,
            CONTEXT_CHARS,
            Whose::Person,
            |text| {
                text.clone_into(&mut said);
                Outcome::Uncertain
            },
        );
        let ids: Vec<String> = messages
            .iter()
            .filter_map(|m| m["id"].as_str().map(str::to_owned))
            .collect();
        for m in &mut held {
            if ids.iter().any(|id| m["id"] == *id) {
                m["given"] = json!(crate::shared::state::now_iso());
            }
        }
        (held, (!ids.is_empty()).then_some((ids, said)))
    })
}

/// Claude Code took the words `take` gave, or refused them: then any hook may deliver them.
pub(crate) fn given(call: &Call, session: &str, ids: &[&str], sent: bool) -> Result<(), String> {
    change(&terminal(call), |mut held| {
        let ours = |m: &Value| {
            m["session"] == session
                && m["uncertain"] == true
                && m["id"].as_str().is_some_and(|id| ids.contains(&id))
        };
        if sent {
            let (taken, mut kept): (Vec<_>, Vec<_>) = held.into_iter().partition(ours);
            record(call, session, &mut kept, taken, false);
            return (kept, ());
        }
        for m in held.iter_mut().filter(|m| ours(m)) {
            m["refused"] = json!(true);
            for k in ["given", "uncertain"] {
                m.as_object_mut().unwrap().remove(k);
            }
        }
        (held, ())
    })
}

// Publish the receipt before releasing the inbox lock or removing the checkpoint. What the person
// wrote reads to the agent as a hook's when `by_hook`.
fn record(call: &Call, session: &str, held: &mut Vec<Value>, delivered: Vec<Value>, by_hook: bool) {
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
            by_hook && message["person"] == true,
        );
        if !received {
            message["uncertain"] = json!(true);
            held.push(message);
        }
    }
}

/// What `deliver` may take.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    Any,
    Person,
    /// What the person wrote alone, with no follow-up task, whose text is Mesa's too.
    Own,
    /// Not what the person sent just now, which hooks/person.rs submits as theirs.
    Settled,
}

/// How long the hooks leave the person's words to the mod.
const SETTLED_MS: i64 = 3_000;

fn eligible(m: &Value, session: &str, whose: Whose) -> bool {
    let mine = m["session"] == session && m["uncertain"] != true;
    mine && match whose {
        Whose::Any => true,
        Whose::Person => m["person"] == true,
        Whose::Own => own(m),
        Whose::Settled => !for_mod(m),
    }
}

fn own(m: &Value) -> bool {
    m["person"] == true && m.get("task").is_none()
}

/// Whether the mod may submit `m`, in a window that has it.
fn submits(m: &Value) -> bool {
    std::env::var_os(crate::hooks::person::LOADED).is_some()
        && m["person"] == true
        && submittable(m)
}

fn for_mod(m: &Value) -> bool {
    submits(m)
        && m["at"]
            .as_str()
            .and_then(crate::shared::formats::schema::iso_ms)
            .is_some_and(|at| (0..SETTLED_MS).contains(&(crate::shared::state::now_ms() - at)))
}

/// Whether words a person wrote wait for `session`.
pub(crate) fn has_persons(call: &Call, session: &str) -> bool {
    crate::signin::may_work().is_ok()
        && all(&terminal(call))
            .is_ok_and(|held| held.iter().any(|m| eligible(m, session, Whose::Own)))
}

/// Whether the next words for `session` still wait for the mod.
pub(crate) fn settling(call: &Call, session: &str, whose: Whose) -> bool {
    all(&terminal(call)).is_ok_and(|held| {
        let next = held.iter().find(|m| eligible(m, session, whose));
        next.is_some_and(for_mod)
    })
}

/// Claude Code takes no plugin's text that starts a command as the person's.
fn submittable(m: &Value) -> bool {
    m["refused"] != true
        && !m["text"]
            .as_str()
            .is_some_and(|t| t.trim_start().starts_with('/'))
}

/// The native queue and the hook take the same oldest whole messages under the same lock.
fn batch(
    file: &Path,
    held: &mut Vec<Value>,
    session: &str,
    mut left: usize,
    whose: Whose,
    write: impl FnOnce(&str) -> Outcome,
) -> (Outcome, Vec<Value>) {
    let mut text = String::new();
    let mut messages = Vec::new();
    for message in held.iter().filter(|m| eligible(m, session, whose)) {
        // One native user turn must not mix a person's input with a session relay.
        if messages.first().is_some_and(|first: &Value| {
            first.get("sender") != message.get("sender")
                || first.get("person") != message.get("person")
                || own(first) != own(message)
                || submits(first) != submits(message)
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
    let mut tried = std::collections::HashSet::new();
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
        let (_, sent) = batch(&file, &mut held, "a1b2c3d4", 1024, Whose::Any, |text| {
            assert_eq!(text, expected);
            Outcome::Accepted
        });
        assert_eq!(sent.len(), 1);
    }
    assert!(held.is_empty());
    std::fs::remove_file(file).unwrap();
}

#[test]
fn a_session_stays_awake_while_claude_code_has_the_words() {
    let at = |ms: i64| {
        json!(crate::shared::state::iso(
            crate::shared::state::now_ms() - ms
        ))
    };
    let given = |ms: i64| json!({"uncertain": true, "given": at(ms)});
    assert!(keeps_awake(&json!({})) && keeps_awake(&given(1_000)));
    assert!(!keeps_awake(&given(HELD_MS + 1_000)));
    assert!(!keeps_awake(&json!({"uncertain": true})));
}
