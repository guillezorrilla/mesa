//! `note`: the one way an event gets into the Audit log (#1384). Whoever does something a company
//! asks about calls it with what was done to what and how it ended. It keeps the event in the
//! profile's audit/events.jsonl, whether or not anything is ever sent, and never fails its caller.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::audit::line::Entry;
use crate::cli::dispatch::Call;

/// Every action an event can have; docs/audit-log.md says what each means.
pub const ACTIONS: &[&str] = &[
    "log.started",
    "log.alive",
    "log.failing",
    "log.caught_up",
    "log.dropped",
    "log.unreadable",
    "log.test",
    "config.read",
    "config.changed",
    "config.invalid",
    "config.removed",
    "agent.refused",
    "action.refused",
    "library.joined",
    "library.left",
    "library.adoption_proposed",
    "library.moved",
    "library.access_given",
    "library.access_ended",
    "library.person_invited",
    "library.owner_changed",
    "library.role_given",
    "library.role_confirmed",
    "library.role_taken",
    "library.key_accepted",
    "library.proposed",
    "library.sent_back",
    "library.version_approved",
    "library.version_taken_back",
    "library.version_used",
    "library.version_refused",
    "library.bot_installed",
    "library.bot_improved",
    "share.made",
    "share.updated",
    "share.removed",
    "project.moved_in",
    "project.moved_out",
    "records.included",
    "machine.added",
    "machine.removed",
    "machine.created",
    "machine.deleted",
    "machine.vault_sent",
    "machine.moved_to",
    "machine.move_undone",
    "signin.in",
    "signin.out",
    "signin.refused",
    "signin.locked",
];

/// The most the file holds before its older half goes.
const MOST: u64 = 5 << 20;
/// How long the same refusal is said once.
const SAME_MS: i64 = 60 * 60 * 1000;

/// What happened. `target`, `reason` and the texts in `data` are ids, names and codes: never a
/// prompt, a reply, a file's content, a key or a link, nor a sentence someone wrote.
#[derive(Default)]
pub struct Event<'a> {
    /// One of `ACTIONS`.
    pub action: &'static str,
    /// What it was done to.
    pub target: Option<&'a str>,
    /// `ok` when empty; else `refused` or `failed`.
    pub result: &'static str,
    /// The managed key or the code of why.
    pub reason: Option<&'a str>,
    pub project: Option<&'a str>,
    /// An object; what else is worth knowing.
    pub data: Value,
}

fn file(call: &Call) -> PathBuf {
    folder(call).join("events.jsonl")
}

/// The profile's folder of everything the Audit log keeps on this Mac.
pub(super) fn folder(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("audit")
}

pub fn note(call: &Call, event: Event) {
    debug_assert!(
        ACTIONS.contains(&event.action),
        "{} is no action",
        event.action
    );
    let _ = keep(call, event);
}

fn keep(call: &Call, event: Event) -> Option<()> {
    // A profile that is not there gets no folder from this.
    let root = crate::profile::context::path_of(call, "root");
    if !Path::new(&root).is_dir() {
        return None;
    }
    private_folder(&folder(call))?;
    let file = file(call);
    let now = crate::shared::state::now_ms();
    let result = if event.result.is_empty() {
        "ok"
    } else {
        event.result
    };
    let mut kept = Map::new();
    kept.insert("id".into(), json!(crate::receipts::write::ulid(now)?));
    kept.insert("at".into(), json!(crate::shared::state::iso(now)));
    kept.insert("action".into(), json!(event.action));
    kept.insert("result".into(), json!(result));
    for (key, value) in [
        ("target", event.target),
        ("reason", event.reason),
        ("project", event.project),
    ] {
        if let Some(value) = value {
            kept.insert(key.into(), json!(value));
        }
    }
    crate::audit::who::now().stamp(&mut kept);
    if event.data.as_object().is_some_and(|d| !d.is_empty()) {
        kept.insert("data".into(), event.data);
    }
    crate::shared::state::locked(&file, || {
        if result == "refused" && said(&file, &kept, now) {
            return Some(());
        }
        if std::fs::metadata(&file).is_ok_and(|m| m.len() > MOST) {
            halve(&file, now)?;
        }
        append(&file, &Value::Object(kept))
    })?
}

pub(super) fn private_folder(dir: &Path) -> Option<()> {
    use std::os::unix::fs::DirBuilderExt;
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true).mode(0o700).create(dir).ok()
}

fn append(file: &Path, event: &Value) -> Option<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = std::fs::OpenOptions::new();
    let mut out = options
        .create(true)
        .append(true)
        .mode(0o600)
        .open(file)
        .ok()?;
    let line = format!("{}\n", crate::shared::formats::js_json::compact(event));
    out.write_all(line.as_bytes()).ok()
}

/// Whether the same refusal is among the last ones, less than an hour ago: the app asks for some of
/// what is refused again and again.
fn said(file: &Path, event: &Map<String, Value>, now: i64) -> bool {
    let same = |other: &Value| {
        let keys = [
            "action", "target", "reason", "project", "result", "data", "person",
        ];
        keys.iter().all(|key| other.get(*key) == event.get(*key))
            && other["at"]
                .as_str()
                .and_then(crate::shared::formats::schema::iso_ms)
                .is_some_and(|at| (0..SAME_MS).contains(&(now - at)))
    };
    let last = || {
        let mut found = std::fs::File::open(file).ok()?;
        let from = found.metadata().ok()?.len().saturating_sub(64 << 10);
        found.seek(SeekFrom::Start(from)).ok()?;
        let mut bytes = Vec::new();
        found.read_to_end(&mut bytes).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    };
    parsed(&last().unwrap_or_default()).any(|other| same(&other))
}

fn parsed(text: &str) -> impl Iterator<Item = Value> + '_ {
    text.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
}

/// The older half gone, and an event that says how many went.
fn halve(file: &Path, now: i64) -> Option<()> {
    let text = std::fs::read_to_string(file).ok()?;
    let lines: Vec<&str> = text.lines().collect();
    let (gone, kept) = lines.split_at(lines.len() / 2);
    let dropped = json!({"id": crate::receipts::write::ulid(now)?, "at": crate::shared::state::iso(now),
        "action": "log.dropped", "result": "failed", "reason": "too_many", "data": {"events": gone.len()}});
    let mut next = kept.join("\n");
    next.push_str(&format!(
        "\n{}\n",
        crate::shared::formats::js_json::compact(&dropped)
    ));
    crate::shared::state::write_atomic(file, next.as_bytes(), 0o600)
}

/// The events kept so far, as entries. One whose action no Mesa wrote is left out.
pub(super) fn entries(call: &Call) -> Vec<Entry> {
    let text = std::fs::read_to_string(file(call)).unwrap_or_default();
    parsed(&text).filter_map(|e| entry(&e)).collect()
}

pub(super) fn entry(event: &Value) -> Option<Entry> {
    let text = |key: &str| event[key].as_str().map(str::to_owned);
    let mut data = event["data"].as_object().cloned().unwrap_or_default();
    for key in ["org", "person"] {
        if let Some(value) = text(key) {
            data.insert(key.into(), json!(value));
        }
    }
    let result = ["ok", "refused", "failed"]
        .into_iter()
        .find(|r| event["result"] == *r)?;
    Some(Entry {
        id: text("id").filter(|id| crate::receipts::store::ulid(id))?,
        kind: "event",
        at: text("at").filter(|at| crate::shared::formats::schema::iso_ms(at).is_some())?,
        project: text("project"),
        action: text("action").filter(|a| ACTIONS.contains(&a.as_str()))?,
        target: text("target"),
        result,
        reason: text("reason"),
        data,
    })
}

/// An event the log writes of itself, as one is kept, without the file: its first line and its sign
/// of life.
pub(super) fn own(action: &'static str, reason: Option<&str>, data: Value) -> Option<Value> {
    let now = crate::shared::state::now_ms();
    Some(
        json!({"id": crate::receipts::write::ulid(now)?, "at": crate::shared::state::iso(now),
        "action": action, "result": "ok", "reason": reason, "data": data}),
    )
}

/// `own` with nothing more to say, as an entry.
pub(super) fn own_entry(action: &'static str, reason: Option<&str>) -> Option<Entry> {
    entry(&own(action, reason, json!({}))?)
}
