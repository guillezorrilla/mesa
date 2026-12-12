//! The Inbox (notifications/inbox.ts over inbox-store.ts, inbox-items.ts and delivery-plan.ts)
//! of a profile with no session records: `notifications`, `read`, `clear`, `delivery`,
//! `deliver` and `delivered`. Its notices are then Doctor's findings and the open gates of
//! tasks.json. Hook notices, automation runs, release notices and a version change go to the
//! original, as does every read of a state file that does not validate here.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::dispatch::Call;
use crate::output::{fail, say_data};
use crate::schema::*;
use crate::state::{Change, change_json, read_json};

const FIXES: &[&str] = &["hooks install", "hooks update", "vault init"];

/// `InboxStateSchema` in inbox-store.ts, as far as this port reads it.
fn state_schema() -> S {
    let finding = obj(vec![
        ("at", Time),
        ("name", text()),
        ("status", Enum(&["warn", "fail"])),
        ("fingerprint", opt(text())),
        ("detail", opt(text())),
        ("fix", opt(Enum(FIXES))),
    ]);
    obj(vec![
        ("read", list(text())),
        ("cleared", list(text())),
        ("delivered", def(list(text()), json!([]))),
        ("pushed", def(list(text()), json!([]))),
        // Hook notices come from session records; a state holding one is the original's.
        ("items", empty_list()),
        (
            "offsets",
            def(record(int(0.0, 9_007_199_254_740_991.0)), json!({})),
        ),
        ("doctor", def(list(finding), json!([]))),
        ("startedAt", opt(Time)),
        ("seenVersion", opt(text())),
        // Release notices carry the changelog's notes: the original joins them.
        ("releases", empty_list()),
    ])
}

/// The first 20 hex digits of `text`'s SHA-256.
fn hash20(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()[..20]
        .to_owned()
}

/// `doctorItem` in inbox-items.ts.
fn doctor_item(f: &Value) -> Option<Value> {
    let (name, status) = (f["name"].as_str()?, f["status"].as_str()?);
    let fix = f["fix"].as_str().filter(|s| !s.is_empty());
    let mut item = json!({
        "session": "",
        "at": f["at"],
        "kind": "doctor",
        "title": if fix.is_some() { name.to_owned() } else { format!("Doctor: {name}") },
    });
    if let Some(detail) = f["detail"].as_str().filter(|s| !s.is_empty()) {
        item["detail"] = json!(detail);
    }
    if let Some(fix) = fix {
        item["fix"] = json!(fix);
    }
    item["fingerprint"] = match f["fingerprint"].as_str() {
        Some(fingerprint) => json!(fingerprint),
        None => json!(hash20(&format!("{name}:{status}"))),
    };
    item["target"] = json!({"kind": "doctor"});
    Some(item)
}

/// `gatesService.open` then `gateItems`: one notice per open gate on a live task.
fn gate_items(file: Option<&Value>) -> Option<Vec<Value>> {
    let (tasks, gates) = crate::task_file::valid(file)?;
    Some(
        gates
            .iter()
            .filter_map(|g| {
                // `new Map(tasks)`: the last task of an id is the one found.
                let task = tasks.iter().rev().find(|t| t["id"] == g["task"])?;
                if g.get("resolvedAt").is_some() || !crate::task_file::is_live(task) {
                    return None;
                }
                let coordinator = task["coordinator"].as_str().filter(|c| !c.is_empty());
                let question = g["question"].as_str()?;
                let target = match coordinator {
                    Some(id) => json!({"kind": "session", "id": id}),
                    None => json!({"kind": "inbox"}),
                };
                Some(json!({
                    "session": coordinator.unwrap_or(""),
                    "at": g["at"],
                    "kind": "gate",
                    "title": question.chars().take(200).collect::<String>(),
                    "gate": {"id": g["id"], "options": g["options"], "question": question},
                    "fingerprint": format!("gate:{}", g["id"].as_str()?),
                    "target": target,
                }))
            })
            .collect(),
    )
}

fn id_of(candidate: &Value) -> String {
    format!(
        "{}:{}",
        candidate["at"].as_str().unwrap_or_default(),
        candidate["fingerprint"].as_str().unwrap_or_default()
    )
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// What one `store.write` adds.
#[derive(Default)]
struct Delta {
    read: Vec<String>,
    cleared: Vec<String>,
    delivered: Vec<String>,
    started_at: Option<String>,
    seen_version: Option<String>,
}

/// The state as core's calls leave it: `write` is `merge` in inbox-store.ts, with no new hook
/// notices or releases; `wrote` says whether any was made.
struct Store<'a> {
    state: Value,
    exists: bool,
    wrote: bool,
    gates: &'a [Value],
    version: &'a str,
}

impl Store<'_> {
    fn write(&mut self, delta: Delta) {
        let s = &self.state;
        let retained: HashSet<String> = s["doctor"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(doctor_item)
            .chain(self.gates.iter().cloned())
            .map(|c| id_of(&c))
            .collect();
        let joined = |key: &str, more: Vec<String>| {
            let mut seen = HashSet::new();
            let all: Vec<String> = strings(&s[key])
                .into_iter()
                .chain(more)
                .filter(|id| seen.insert(id.clone()) && retained.contains(id))
                .collect();
            json!(all)
        };
        let mut next = json!({
            "read": joined("read", delta.read),
            "cleared": joined("cleared", delta.cleared),
            "delivered": joined("delivered", delta.delivered),
            "pushed": joined("pushed", Vec::new()),
            "items": [],
            "offsets": s["offsets"],
            "doctor": s["doctor"],
        });
        if let Some(at) = s
            .get("startedAt")
            .cloned()
            .or(delta.started_at.map(Value::from))
        {
            next["startedAt"] = at;
        }
        if let Some(v) = delta
            .seen_version
            .map(Value::from)
            .or(s.get("seenVersion").cloned())
        {
            next["seenVersion"] = v;
        }
        next["releases"] = json!([]);
        self.state = next;
        self.wrote = true;
        self.exists = true;
    }

    /// `read`: `seeVersion` over the state; `None` when it would add release notices.
    fn read(&mut self) -> Option<()> {
        let version = self.version.to_owned();
        match self.state.get("seenVersion").and_then(Value::as_str) {
            Some(seen) if seen == version => Some(()),
            // A fresh profile: no release notice, the version recorded.
            None if !self.exists => {
                self.write(Delta {
                    seen_version: Some(version),
                    ..Delta::default()
                });
                Some(())
            }
            _ => None,
        }
    }

    /// `all`: every notice, newest first, as `inboxItems` lists them.
    fn all(&mut self) -> Option<Vec<Value>> {
        self.read()?;
        let s = &self.state;
        let mut entries: Vec<Value> = s["doctor"]
            .as_array()?
            .iter()
            .map(doctor_item)
            .collect::<Option<_>>()?;
        entries.extend(self.gates.iter().cloned());
        // Stable on equal times, as `Array.prototype.sort` is; each time's `localeCompare` known.
        for e in &entries {
            let at = e["at"].as_str()?;
            crate::collate::locale_cmp(at, at)?;
        }
        entries.sort_by(|a, b| {
            crate::collate::locale_cmp(
                a["at"].as_str().unwrap_or_default(),
                b["at"].as_str().unwrap_or_default(),
            )
            .unwrap_or(std::cmp::Ordering::Equal)
        });
        let cleared: HashSet<String> = strings(&s["cleared"]).into_iter().collect();
        let read: HashSet<String> = strings(&s["read"]).into_iter().collect();
        let mut items: Vec<Value> = entries
            .into_iter()
            .filter(|e| !cleared.contains(&id_of(e)))
            .map(|mut e| {
                let id = id_of(&e);
                let map = e.as_object_mut()?;
                map.shift_remove("fingerprint");
                map.insert("id".into(), json!(id));
                map.insert("read".into(), json!(read.contains(&id)));
                // No record: a session's notice is named by its id.
                if let Some(session) = map["session"].as_str().filter(|s| !s.is_empty()) {
                    let title = format!("Session {session}");
                    map.insert("sessionTitle".into(), json!(title));
                }
                Some(e)
            })
            .collect::<Option<_>>()?;
        items.reverse();
        Some(items)
    }
}

/// `planDelivery` in delivery-plan.ts over `items` (newest first), for no finished turns: the
/// plan, and the ids skipped.
fn plan_delivery(
    items: &[Value],
    settings: &Value,
    started_at: &str,
    delivered: &[String],
) -> Option<(Value, Vec<String>)> {
    let mode = |item: &Value| -> Option<String> {
        let kind = item["kind"].as_str()?;
        let key = if kind == "input-required" || kind == "gate" {
            "inputRequired"
        } else {
            kind
        };
        Some(settings[key].as_str()?.to_owned())
    };
    let mut skipped = Vec::new();
    let mut pending = Vec::new();
    for item in items {
        let kind = item["kind"].as_str()?;
        let id = item["id"].as_str()?;
        if kind == "release" || kind == "finished" {
            // A finished turn needs a record; none is here. A release never is delivered.
            if kind == "finished" {
                return None;
            }
            continue;
        }
        let fresh = (kind == "automation" || item["at"].as_str()? >= started_at)
            && !delivered.iter().any(|d| d == id);
        if !fresh {
            continue;
        }
        if item["read"] == true || mode(item)? == "off" {
            skipped.push(id.to_owned());
        } else if pending.len() < 500 {
            pending.push(item);
        }
    }
    if settings["quiet"] == true || pending.is_empty() {
        return Some((json!({"kind": "none"}), skipped));
    }
    let ids: Vec<&str> = pending.iter().filter_map(|i| i["id"].as_str()).collect();
    if let [item] = pending[..] {
        let body = match item["kind"].as_str()? {
            "doctor" => "Open Doctor to review and fix".to_owned(),
            // An automation notice needs its run, which is the original's.
            "automation" => return None,
            _ => item["sessionTitle"].as_str().unwrap_or_default().to_owned(),
        };
        let plan = json!({
            "kind": "notice",
            "id": item["id"],
            "ids": ids,
            "title": item["title"],
            "body": body,
            "sound": mode(item)? == "sound",
            "target": item["target"],
        });
        return Some((plan, skipped));
    }
    let mut sound = false;
    for item in &pending {
        sound |= mode(item)? == "sound";
    }
    let plan = json!({
        "kind": "digest",
        "id": format!("digest-{}", hash20(&ids.join("\n"))),
        "ids": ids,
        "title": format!("{} Mesa notices", ids.len()),
        "body": "Open Inbox to review your sessions",
        "sound": sound,
        "target": {"kind": "inbox"},
    });
    Some((plan, skipped))
}

/// What a call asks of the Inbox.
enum Op {
    List,
    Mark(String, &'static str),
    MarkAll,
    ClearAll,
    Delivered(Vec<String>),
    Delivery { claim: bool },
    Deliver,
}

/// A call's answer: its data and text, or a MesaError's code and message.
type Outcome = Result<(Value, String), (&'static str, String)>;

/// `markDelivered`.
fn mark_delivered(
    store: &mut Store,
    ids: Vec<String>,
) -> Option<Result<(), (&'static str, String)>> {
    store.read()?;
    let state = store.state.clone();
    let mut known: HashSet<String> = store
        .all()?
        .iter()
        .filter_map(|i| i["id"].as_str().map(str::to_owned))
        .collect();
    known.extend(strings(&state["cleared"]));
    known.extend(strings(&state["delivered"]));
    if ids.is_empty() || ids.len() > 500 || ids.iter().any(|id| !known.contains(id)) {
        return Some(Err(("not_found", "notification item not found".into())));
    }
    store.write(Delta {
        delivered: ids,
        ..Delta::default()
    });
    Some(Ok(()))
}

/// `delivery`: the plan, `startedAt` set first and the skipped ones acknowledged.
fn delivery(store: &mut Store, settings: &Value) -> Option<Value> {
    store.read()?;
    let state = store.state.clone();
    let started_at = match state["startedAt"].as_str() {
        Some(at) => at.to_owned(),
        None => {
            let now = crate::state::now_iso();
            store.write(Delta {
                started_at: Some(now.clone()),
                ..Delta::default()
            });
            now
        }
    };
    let items = store.all()?;
    let (plan, skipped) =
        plan_delivery(&items, settings, &started_at, &strings(&state["delivered"]))?;
    if !skipped.is_empty() {
        store.write(Delta {
            delivered: skipped,
            ..Delta::default()
        });
    }
    Some(plan)
}

/// `op` over the state file's value `current`: the outcome, and the next state when core writes.
fn run(
    op: &Op,
    current: Option<&Value>,
    gates: &[Value],
    config: Option<&Value>,
) -> Option<(Outcome, Option<Value>)> {
    let state = match current {
        Some(value) => parse(&state_schema(), Some(value))??,
        None => {
            json!({"read": [], "cleared": [], "delivered": [], "pushed": [], "items": [], "offsets": {}, "doctor": [], "releases": []})
        }
    };
    let version = &crate::table::table().version;
    let mut store = Store {
        state,
        exists: current.is_some(),
        wrote: false,
        gates,
        version,
    };
    let shown = |items: Vec<Value>| -> Vec<Value> {
        items
            .into_iter()
            .filter(|i| i["kind"] != "finished")
            .collect()
    };
    let outcome: Outcome = match op {
        Op::List => {
            let items = shown(store.all()?);
            let rows: Vec<Vec<String>> = items
                .iter()
                .map(|i| {
                    let title = i["title"].as_str().unwrap_or_default();
                    vec![
                        (if i["read"] == true { "read" } else { "unread" }).to_owned(),
                        i["at"].as_str().unwrap_or_default().to_owned(),
                        i["session"].as_str().unwrap_or_default().to_owned(),
                        match i["fix"].as_str() {
                            Some(fix) => format!("{title} (run mesa {fix})"),
                            None => title.to_owned(),
                        },
                        i["id"].as_str().unwrap_or_default().to_owned(),
                    ]
                })
                .collect();
            let text = if rows.is_empty() {
                "no notifications".to_owned()
            } else {
                let cells: Vec<Vec<&str>> = rows
                    .iter()
                    .map(|r| r.iter().map(String::as_str).collect())
                    .collect();
                crate::columns::columns(&cells).join("\n")
            };
            Ok((json!(items), text))
        }
        Op::Mark(id, field) => {
            if !store.all()?.iter().any(|i| i["id"] == id.as_str()) {
                Err(("not_found", format!("no inbox item {id}")))
            } else {
                let mut delta = Delta::default();
                if *field == "read" {
                    delta.read = vec![id.clone()];
                    store.write(delta);
                    Ok((json!({"id": id, "read": true}), format!("Marked {id} read")))
                } else {
                    delta.cleared = vec![id.clone()];
                    store.write(delta);
                    Ok((json!({"id": id, "cleared": true}), format!("Cleared {id}")))
                }
            }
        }
        Op::MarkAll => {
            let unread: Vec<String> = shown(store.all()?)
                .iter()
                .filter(|i| i["read"] != true)
                .filter_map(|i| i["id"].as_str().map(str::to_owned))
                .collect();
            let count = unread.len();
            if count > 0 {
                store.write(Delta {
                    read: unread,
                    ..Delta::default()
                });
            }
            Ok((
                json!({"count": count}),
                format!("Marked {count} notifications read"),
            ))
        }
        Op::ClearAll => {
            let items = store.all()?;
            let ids: Vec<String> = items
                .iter()
                .filter_map(|i| i["id"].as_str().map(str::to_owned))
                .collect();
            if !ids.is_empty() {
                store.write(Delta {
                    cleared: ids,
                    ..Delta::default()
                });
            }
            let count = shown(items).len();
            Ok((
                json!({"count": count}),
                format!("Cleared {count} notifications"),
            ))
        }
        Op::Delivered(ids) => match mark_delivered(&mut store, ids.clone())? {
            Err(e) => Err(e),
            Ok(()) => Ok((
                json!({"ids": ids, "delivered": true}),
                format!("Recorded {} delivered", ids.len()),
            )),
        },
        Op::Delivery { claim } => {
            let plan = delivery(&mut store, &config?["notifications"])?;
            if *claim
                && plan["kind"] != "none"
                && let Err(e) = mark_delivered(&mut store, strings(&plan["ids"]))?
            {
                return Some((Err(e), None));
            }
            let text = match plan["kind"].as_str() {
                Some("none") => "no delivery pending".to_owned(),
                _ => plan["title"].as_str()?.to_owned(),
            };
            Ok((plan, text))
        }
        Op::Deliver => {
            let config = config?;
            // phone.push: with no hook notices nothing is due; it reads the state first.
            if config["phone"]["push"] != "never" {
                store.read()?;
                store.all()?;
            }
            let plan = delivery(&mut store, &config["notifications"])?;
            if plan["kind"] == "none" {
                Ok((json!({"status": "none"}), "none".to_owned()))
            } else {
                // backgroundDelivery: a helper to run is the original's.
                match std::env::var_os("MESA_NOTIFICATION_HELPER") {
                    Some(helper) if helper.to_str()?.starts_with('/') => return None,
                    _ => {}
                }
                let detail = "Install from bundled Mesa, or set MESA_NOTIFICATION_HELPER to its absolute Contents/MacOS executable. The notice is in the Inbox.";
                Ok((
                    json!({"status": "unavailable", "detail": detail}),
                    detail.to_owned(),
                ))
            }
        }
    };
    let next = store.wrote.then_some(store.state);
    Some((outcome, next))
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let one = |name: &str| call.one(name).filter(|v| !v.is_empty());
    let op = match call.name.as_str() {
        "notifications" => Op::List,
        // checks.rs has refused an id with --all, and neither.
        "notifications read" | "notifications clear" => {
            let read = call.name == "notifications read";
            match (one("id"), read) {
                (Some(id), true) => Op::Mark(id.to_owned(), "read"),
                (Some(id), false) => Op::Mark(id.to_owned(), "cleared"),
                (None, true) => Op::MarkAll,
                (None, false) => Op::ClearAll,
            }
        }
        "notifications delivered" => {
            Op::Delivered(call.one("ids")?.split(',').map(str::to_owned).collect())
        }
        "notifications delivery" => Op::Delivery {
            claim: call.values.given("claim"),
        },
        "notifications deliver" => Op::Deliver,
        _ => return None,
    };
    if !crate::profile::no_records(call)? {
        return None;
    }
    // shortcut: failed automation runs need the run ledger; a profile with one goes to the original.
    if Path::new(&crate::profile::path(call, "automationState")?).exists() {
        return None;
    }
    let config = match op {
        Op::Delivery { .. } | Op::Deliver => Some(crate::config::load(Path::new(
            &crate::profile::path(call, "config")?,
        ))??),
        _ => None,
    };
    let file = PathBuf::from(crate::profile::path(call, "notifications")?);
    let tasks = PathBuf::from(crate::profile::path(call, "tasks")?);
    let gates = gate_items(read_json(&tasks)?.as_ref())?;
    let (outcome, next) = run(&op, read_json(&file)?.as_ref(), &gates, config.as_ref())?;
    let outcome = if next.is_none() {
        outcome
    } else {
        write(&file, &tasks, &op, config.as_ref())?
    };
    Some(match outcome {
        Ok((data, text)) => say_data(call.json, &data, &text),
        Err((code, message)) => fail(call.json, code, &message),
    })
}

/// The run again under the state file's lock, its next state written as `changeJson` writes it;
/// a claim under the delivery lock too.
fn write(file: &Path, tasks: &Path, op: &Op, config: Option<&Value>) -> Option<Outcome> {
    let change = || {
        change_json::<Outcome, ()>(file, |current| {
            let Some(gates) = read_json(tasks).and_then(|t| gate_items(t.as_ref())) else {
                return Change::Original;
            };
            match run(op, current, &gates, config) {
                None => Change::Original,
                Some((outcome, Some(next))) => Change::Next(next, outcome),
                Some((outcome, None)) => match current {
                    Some(current) => Change::Next(current.clone(), outcome),
                    None => Change::Original,
                },
            }
        })
    };
    let result = match op {
        Op::Delivery { claim: true } => {
            let lock = PathBuf::from(format!("{}.delivery.lock", file.to_str()?));
            crate::state::locked_at(&lock, change)??
        }
        _ => change()?,
    };
    result.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_due_notices_make_a_digest_and_read_ones_are_skipped() {
        let item = |id: &str, read: bool| json!({"id": id, "at": "2026-11-02T00:00:00.000Z", "kind": "doctor", "read": read, "title": "t", "target": {"kind": "doctor"}});
        let settings = json!({"quiet": false, "doctor": "sound", "inputRequired": "off"});
        let items = [item("a", false), item("b", false), item("c", true)];
        let (plan, skipped) =
            plan_delivery(&items, &settings, "2026-11-01T00:00:00.000Z", &[]).unwrap_or_default();
        assert_eq!(plan["kind"], "digest");
        assert_eq!(plan["title"], "2 Mesa notices");
        assert_eq!(plan["sound"], true);
        assert_eq!(skipped, vec!["c".to_owned()]);
        assert!(plan["id"].as_str().is_some_and(|id| id.len() == 27));
    }
}
