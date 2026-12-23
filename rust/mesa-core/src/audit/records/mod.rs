//! The records of a profile as entries: its Receipts, its sessions' starts and ends, its usage
//! readings and its events. Each names what goes in; goals, prompts, names, titles, summaries and
//! notes never do. One that does not read is an entry too, so spoiling a file hides nothing.

pub(crate) mod moved;
pub(super) mod reduce;
pub mod rules_seen;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::audit::event;
use crate::audit::line::Entry;
use crate::cli::dispatch::Call;
use crate::sessions::record::store::{self, GENERAL_PROJECT};
use crate::shared::hash::sha256;
use crate::usage::ledger::Row;

/// Which records, and which of them are known already.
pub struct Scope<'a> {
    /// The only projects whose records are wanted; every one when none.
    pub projects: Option<Vec<String>>,
    /// Whether the entry with this id was written before.
    pub known: &'a dyn Fn(&str) -> bool,
    /// Read the agents' transcripts for new usage first, and price it.
    pub fresh: bool,
}

impl Scope<'_> {
    /// Whether a record of `project` is wanted: with projects named, one that has none is not.
    fn wants(&self, project: Option<&str>) -> bool {
        let Some(names) = &self.projects else {
            return true;
        };
        project.is_some_and(|project| names.iter().any(|name| name == project))
    }
}

/// Every entry of the profile that `scope` wants and does not know, oldest first. What was moved here
/// from another profile is left out until a person agrees (audit/records/moved.rs).
pub fn entries(call: &Call, config: &Value, scope: &Scope) -> Vec<Entry> {
    // Read on both sides of the records: a move that begins or is taken back meanwhile marks them
    // before it places them, and forgets them after they are gone.
    let before = moved::read(call);
    let mut found = receipts(call, config, scope);
    let (sessions, whose) = sessions(call, scope);
    found.extend(sessions);
    found.extend(usage(call, scope, &whose));
    let (Ok(before), Ok(after)) = (before, moved::read(call)) else {
        let id = format!("moved.unreadable.{}", today());
        let said = (!(scope.known)(&id)).then(|| unreadable(id, "moved"));
        return said.into_iter().collect();
    };
    let from = |id: &str| whose.get(id)?.from.clone();
    found.retain(|e| !before.holds(e, &from) && !after.holds(e, &from));
    // An event with no project is about the profile itself: the rules, the library, the log.
    let events = event::entries(call).into_iter();
    found.extend(events.filter(|e| e.project.is_none() || scope.wants(e.project.as_deref())));
    found.retain(|e| !(scope.known)(&e.id));
    found.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
    found
}

fn short(bytes: &[u8]) -> String {
    sha256(bytes)[..16].to_owned()
}

/// A record that could not be read, said once for each state it is in.
fn unreadable(id: String, target: &str) -> Entry {
    let mut entry = event::own_entry("log.unreadable", Some("unreadable"))
        // INFALLIBLE: a ULID only needs /dev/urandom.
        .expect("a ULID");
    entry.id = id;
    entry.target = Some(target.to_owned());
    entry.result = "failed";
    entry
}

/// Today, for what is said once a day while it lasts.
fn today() -> String {
    crate::shared::state::now_iso()[..10].to_owned()
}

fn receipts(call: &Call, config: &Value, scope: &Scope) -> Vec<Entry> {
    let profile = crate::profile::context::current(call);
    let Some(vault) = config["vault"].as_str().filter(|v| !v.is_empty()) else {
        return Vec::new();
    };
    let vault = Path::new(vault);
    let Some(files) = crate::receipts::store::files(vault) else {
        return vec![unreadable(
            format!("receipts.unreadable.{}", today()),
            "receipts",
        )];
    };
    let mut found = Vec::new();
    for path in files {
        let name = path.rsplit('/').next().unwrap_or_default();
        let id = name
            .trim_end_matches(".md")
            .rsplit('-')
            .next()
            .unwrap_or_default();
        let Ok(bytes) = std::fs::read(vault.join(&path)) else {
            found.push(unreadable(format!("{id}.unreadable.{}", today()), id));
            continue;
        };
        // Its content is in the id, so one that is changed later is written again.
        let line = format!("{id}.{}", short(&bytes));
        if (scope.known)(&line) {
            continue;
        }
        let Some(receipt) = crate::receipts::store::read(vault, &path) else {
            // A vault may be shared: only one that says it is this profile's.
            let ours = format!("profile: {profile}");
            let text = String::from_utf8_lossy(&bytes);
            if scope.projects.is_none() && text.lines().take(40).any(|l| l == ours) {
                found.push(unreadable(line, id));
            }
            continue;
        };
        let field = |key: &str| receipt.fields.get(key).and_then(Value::as_str);
        // The id is the file's, as two could say they are the same one.
        if field("profile") != Some(&profile)
            || receipt.id != id
            || !scope.wants(project(field("project")))
        {
            continue;
        }
        let what = receipt
            .kind
            .as_deref()
            .or(field("type"))
            .unwrap_or_default();
        found.push(Entry {
            id: line,
            kind: "receipt",
            at: stamp(name).unwrap_or_else(|| receipt.started.clone()),
            project: project(field("project")).map(str::to_owned),
            action: format!("receipt.{what}"),
            target: Some(id.to_owned()),
            result: match receipt.status.as_str() {
                "blocked" => "refused",
                "failed" => "failed",
                _ => "ok",
            },
            reason: reduce::reason(&Value::Object(receipt.outputs.clone())),
            data: reduce::receipt(&receipt.fields),
        });
    }
    found
}

/// The time in a Receipt's file name, `YYYYMMDDTHHMMSSZ`, as ISO: its own field is a local minute.
fn stamp(name: &str) -> Option<String> {
    let n = |from: usize, to: usize| name.get(from..to);
    let (year, month, day) = (n(0, 4)?, n(4, 6)?, n(6, 8)?);
    let (hour, minute, second) = (n(9, 11)?, n(11, 13)?, n(13, 15)?);
    let iso = format!("{year}-{month}-{day}T{hour}:{minute}:{second}.000Z");
    crate::shared::formats::schema::iso_ms(&iso).map(|_| iso)
}

/// A project's name; a General session has none.
fn project(name: Option<&str>) -> Option<&str> {
    name.filter(|name| *name != GENERAL_PROJECT)
}

/// Of a session: its project, and the one it was resumed from.
struct Whose {
    project: Option<String>,
    from: Option<String>,
}

/// Each session's start and end, and whose each session is by its id.
fn sessions(call: &Call, scope: &Scope) -> (Vec<Entry>, HashMap<String, Whose>) {
    let dir = PathBuf::from(crate::profile::context::path_of(call, "sessions"));
    let mut found = Vec::new();
    let mut whose = HashMap::new();
    if !dir.exists() {
        return (found, whose);
    }
    let Some((records, spoiled)) = store::scan(&dir) else {
        let id = format!("sessions.unreadable.{}", today());
        return (vec![unreadable(id, "sessions")], whose);
    };
    // With projects named, whose session it was is not known, so it is not said.
    if spoiled > 0 && scope.projects.is_none() {
        let mut entry = unreadable(
            format!("sessions.unreadable.{spoiled}.{}", today()),
            "sessions",
        );
        entry.data.insert("files".into(), json!(spoiled));
        found.push(entry);
    }
    for record in records {
        let text = |key: &str| record.get(key).and_then(Value::as_str);
        let id = text("id").unwrap_or_default();
        let project = project(text("project"));
        let of = Whose {
            project: project.map(str::to_owned),
            from: text("resumedFrom").map(str::to_owned),
        };
        whose.insert(id.to_owned(), of);
        // One that waits has not started.
        if record["lastState"]["state"] == "queued" || !scope.wants(project) {
            continue;
        }
        let entry = |line: String, at: &str, action: &str| Entry {
            id: line,
            kind: "session",
            at: at.to_owned(),
            project: project.map(str::to_owned),
            action: action.to_owned(),
            target: Some(id.to_owned()),
            result: "ok",
            reason: None,
            data: session(&record),
        };
        let started = text("startedAt").unwrap_or_default();
        found.push(entry(format!("{id}.started"), started, "session.started"));
        if let Some(ended) = text("endedAt") {
            let mut end = entry(format!("{id}.ended.{ended}"), ended, "session.ended");
            if record["lastState"]["state"] == "failed" {
                end.result = "failed";
            }
            found.push(end);
        }
    }
    (found, whose)
}

/// Of a session: which agent, how it was started and where. Its name and its goal come from the
/// conversation.
fn session(record: &Map<String, Value>) -> Map<String, Value> {
    let mut data = Map::new();
    let mut put = |key: &str, value: Option<&Value>| {
        if let Some(value) = value.filter(|v| !v.is_null()) {
            data.insert(key.into(), value.clone());
        }
    };
    put("type", record.get("kind"));
    put("agent", record.get("agent"));
    let model = record
        .get("model")
        .filter(|m| m.as_str().and_then(reduce::word).is_some());
    put("model", model);
    for key in ["mode", "effort", "permissionMode", "view", "parent"] {
        put(key, record.get(key));
    }
    let worktree = record.get("worktree").unwrap_or(&Value::Null);
    put("checkout", worktree.get("path").or(record.get("cwd")));
    put("branch", record.get("gitBranch").or(worktree.get("branch")));
    put("started", record.get("startedAt"));
    put("ended", record.get("endedAt"));
    put("org", record.get("org"));
    put("person", record.get("person"));
    data
}

fn usage(call: &Call, scope: &Scope, whose: &HashMap<String, Whose>) -> Vec<Entry> {
    let rows = match scope.fresh {
        true => crate::usage::service::list(call, None).map(|listed| listed.rows),
        false => {
            let file = crate::profile::context::path_of(call, "usage");
            crate::usage::ledger::read(Path::new(&file)).map(|(ledger, _)| ledger.rows)
        }
    };
    let Some(rows) = rows else {
        return vec![unreadable(format!("usage.unreadable.{}", today()), "usage")];
    };
    let entry = |row: Row| {
        // Not its cost: a new price list is no new reading.
        let read = json!([row.model, row.tier, row.at, row.tokens]);
        let reading = short(row.id.as_bytes());
        let print = short(crate::shared::formats::js_json::compact(&read).as_bytes());
        let id = format!("usage-{reading}.{print}");
        let project = whose.get(&row.session).and_then(|w| w.project.clone());
        if (scope.known)(&id) || !scope.wants(project.as_deref()) {
            return None;
        }
        let mut data = Map::new();
        data.insert("reading".into(), json!(reading));
        data.insert("agent".into(), json!(row.agent));
        for (key, value) in [("model", &row.model), ("tier", &row.tier)] {
            if let Some(value) = value.as_deref().and_then(reduce::word) {
                data.insert(key.into(), json!(value));
            }
        }
        data.insert("tokens".into(), json!(row.tokens));
        if let Some(cost) = row.estimated_cost_usd {
            data.insert(
                "estimatedCostUsd".into(),
                crate::shared::formats::js_json::number(cost),
            );
        }
        for (key, value) in [("org", &row.org), ("person", &row.person)] {
            if let Some(value) = value {
                data.insert(key.into(), json!(value));
            }
        }
        Some(Entry {
            id,
            kind: "usage",
            at: row.at,
            project,
            action: "usage.read".into(),
            target: Some(row.session),
            result: "ok",
            reason: None,
            data,
        })
    };
    rows.into_iter().filter_map(entry).collect()
}
