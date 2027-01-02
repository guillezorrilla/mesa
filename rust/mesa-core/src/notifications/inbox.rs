//! The Inbox (notifications/inbox.ts over inbox-store.ts, inbox-items.ts and delivery-plan.ts):
//! `notifications`, `read`, `clear`, `delivery`, `deliver` and `delivered`. Its notices are the
//! sessions' hook notices (named by their records' titles) and those of notifications/items.rs, with
//! the phone push's reads and claims (`pendingPushes`, `claimPushes`). A state file that does not
//! validate here goes to the original.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data};
use crate::notifications::hook_notice::hash20;
use crate::notifications::items::{doctor_item, projected, release_item};
use crate::notifications::muted::Muted;
use crate::shared::formats::schema::*;
use crate::shared::state::{Change, change_json, read_json};
use crate::shared::text::collate::{js_cmp, locale_cmp};

const FIXES: &[&str] = &["hooks install", "hooks update", "vault init"];
/// finished-hold.ts `FINISHED_HOLD_MS`.
const FINISHED_HOLD_MS: i64 = 5_000;

/// `CandidateSchema`, its `target` read apart (targetOk).
fn candidate_schema() -> S {
    let gate = obj(vec![
        ("id", text()),
        ("options", list(text())),
        ("question", text()),
    ]);
    let kinds = &[
        "input-required",
        "finished",
        "subagent",
        "doctor",
        "automation",
        "release",
        "gate",
        "coordinator",
        "limit",
        "cleanup",
        "library",
    ];
    obj(vec![
        ("session", text()),
        ("at", Time),
        ("kind", Enum(kinds)),
        ("title", text()),
        ("detail", opt(text())),
        ("fix", opt(Enum(FIXES))),
        ("gate", opt(gate)),
        ("percent", opt(num(0.0, f64::MAX))),
        (
            "slack",
            opt(obj(vec![("channel", text()), ("allow", opt(text()))])),
        ),
        ("fingerprint", text()),
        ("target", record(text())),
    ])
}

/// The target's discriminated union: each kind with only its own fields.
fn target_ok(target: &Value) -> bool {
    let Some(t) = target.as_object() else {
        return false;
    };
    let has = |keys: &[&str]| t.keys().all(|k| keys.contains(&k.as_str()));
    match t.get("kind").and_then(Value::as_str) {
        Some("session") => t.contains_key("id") && has(&["kind", "id", "window"]),
        Some("release") => t.contains_key("version") && has(&["kind", "version"]),
        Some("doctor" | "automations" | "inbox" | "usage") => has(&["kind"]),
        _ => false,
    }
}

/// `InboxStateSchema` in inbox-store.ts.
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
        ("items", def(list(candidate_schema()), json!([]))),
        (
            "offsets",
            def(record(int(0.0, 9_007_199_254_740_991.0)), json!({})),
        ),
        ("doctor", def(list(finding), json!([]))),
        ("startedAt", opt(Time)),
        ("seenVersion", opt(text())),
        (
            "releases",
            def(
                list(Strip(vec![("version", text()), ("at", Time)])),
                json!([]),
            ),
        ),
    ])
}

/// The state parsed: `None` for one zod would refuse, in the original's words.
fn parsed_state(value: &Value) -> Option<Value> {
    let state = parse(&state_schema(), Some(value))??;
    state["items"]
        .as_array()?
        .iter()
        .all(|i| target_ok(&i["target"]))
        .then_some(state)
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

/// `entries` sorted by `at` as `localeCompare` orders them, stably; `None` when a time is not
/// one shared/text/collate.rs orders.
fn by_time(mut entries: Vec<Value>) -> Option<Vec<Value>> {
    for e in &entries {
        e["at"].as_str()?;
    }
    entries.sort_by(|a, b| {
        locale_cmp(
            a["at"].as_str().unwrap_or_default(),
            b["at"].as_str().unwrap_or_default(),
        )
    });
    Some(entries)
}

/// What one `store.write` adds.
#[derive(Default)]
struct Delta {
    read: Vec<String>,
    cleared: Vec<String>,
    delivered: Vec<String>,
    pushed: Vec<String>,
    items: Vec<Value>,
    offsets: Map<String, Value>,
    started_at: Option<String>,
    seen_version: Option<String>,
    releases: Vec<Value>,
}

/// What the Inbox reads beside its state: the records, their hook logs, the failed runs and open
/// gates (`projected`), the
/// changelog's notes, the bots that are muted, and this Mesa's version.
struct Sources<'a> {
    records: &'a [Value],
    events: &'a Path,
    projected: &'a [Value],
    notes: &'a [Value],
    muted: &'a Muted,
    version: &'a str,
    now: &'a str,
}

/// The state as core's calls leave it; `wrote` says whether any write was made.
struct Store<'a> {
    state: Value,
    exists: bool,
    wrote: bool,
    from: &'a Sources<'a>,
}

impl Store<'_> {
    /// `merge` in inbox-store.ts.
    fn write(&mut self, delta: Delta) -> Option<()> {
        let s = &self.state;
        let mut entries = s["items"].as_array()?.clone();
        entries.extend(delta.items);
        let mut distinct: Vec<Value> = Vec::new();
        let mut last: HashMap<String, i64> = HashMap::new();
        for entry in by_time(entries)? {
            let at = iso_ms(entry["at"].as_str()?)?;
            let fingerprint = entry["fingerprint"].as_str()?.to_owned();
            if last.get(&fingerprint).is_some_and(|l| at - l < 2_000) {
                continue;
            }
            last.insert(fingerprint, at);
            distinct.push(entry);
        }
        // One notice per session, its newest; a coordinator's allow keeps its own beside it, and
        // each plan limit, cleanup, library arrival and monitor transition keeps its own.
        let key = |e: &Value| {
            let session = e["session"].as_str().unwrap_or_default();
            match e["kind"].as_str() {
                Some("coordinator") => format!("{session}:coordinator"),
                Some(kind @ ("limit" | "cleanup" | "library" | "automation")) => {
                    format!("{kind}:{}", e["fingerprint"].as_str().unwrap_or_default())
                }
                _ => session.to_owned(),
            }
        };
        let mut newest: HashMap<String, usize> = HashMap::new();
        for (i, e) in distinct.iter().enumerate() {
            newest.insert(key(e), i);
        }
        let mut items: Vec<Value> = distinct
            .iter()
            .enumerate()
            .filter(|(i, e)| newest.get(&key(e)) == Some(i))
            .map(|(_, e)| e.clone())
            .collect();
        if items.len() > 500 {
            items.drain(..items.len() - 500);
        }
        let mut offsets = s["offsets"].as_object()?.clone();
        for (id, after) in delta.offsets {
            let before = offsets.get(&id).and_then(Value::as_u64).unwrap_or(0);
            offsets.insert(id, json!(before.max(after.as_u64()?)));
        }
        let mut releases = s["releases"].as_array()?.clone();
        releases.extend(delta.releases);
        if releases.len() > 5 {
            releases.drain(..releases.len() - 5);
        }
        let doctor = s["doctor"].as_array()?.clone();
        let mut retained: HashSet<String> = HashSet::new();
        let doctor_items: Vec<Value> = doctor.iter().map(doctor_item).collect::<Option<_>>()?;
        let release_items: Vec<Value> = releases.iter().map(release_item).collect::<Option<_>>()?;
        for c in items
            .iter()
            .chain(&doctor_items)
            .chain(&release_items)
            .chain(self.from.projected)
        {
            retained.insert(id_of(c));
        }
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
            "pushed": joined("pushed", delta.pushed),
            "items": items,
            "offsets": offsets,
            "doctor": doctor,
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
        next["releases"] = json!(releases);
        self.state = crate::shared::formats::js_json::as_js(&next);
        self.wrote = true;
        self.exists = true;
        Some(())
    }

    /// `read`: `seeVersion` over the state, a release notice per version since the last one seen.
    fn read(&mut self) -> Option<()> {
        let running = self.from.version;
        let seen = self.state.get("seenVersion").and_then(Value::as_str);
        if seen == Some(running) {
            return Some(());
        }
        let versions: Vec<String> = self
            .from
            .notes
            .iter()
            .filter_map(|n| n["version"].as_str().map(str::to_owned))
            .collect();
        let since = if seen.is_some_and(|s| !s.is_empty()) || !self.exists {
            crate::release::semver::versions_since(&versions, seen, running)
        } else {
            Some(versions.into_iter().filter(|v| v == running).collect())
        };
        let Some(since) = since else {
            return Some(());
        };
        let at = self.from.now;
        self.write(Delta {
            seen_version: Some(running.to_owned()),
            releases: since
                .into_iter()
                .map(|version| json!({"version": version, "at": at}))
                .collect(),
            ..Delta::default()
        })
    }

    /// `all`: every notice, newest first, the hook logs read since their offsets first.
    fn all(&mut self) -> Option<Vec<Value>> {
        self.read()?;
        let current = self.state.clone();
        let mut fresh = Vec::new();
        let mut offsets = Map::new();
        for record in self.from.records {
            let id = record["id"].as_str()?;
            let before = match current["offsets"].get(id) {
                None => 0,
                Some(n) => n.as_u64()?,
            };
            let (found, after) = crate::hooks::events::scan(self.from.events, id, before)?;
            for e in &found {
                if let Some(item) = crate::notifications::hook_notice::hook_item(id, e)? {
                    // CandidateSchema's `at` is an ISO time in UTC: any other is no notice here.
                    if !iso_datetime(item["at"].as_str()?) {
                        continue;
                    }
                    // A check's result says what the person is to hear of it, a healthy one nothing.
                    if item["kind"] == "finished"
                        && crate::bots::checks::told(record, item["at"].as_str()?)
                    {
                        continue;
                    }
                    fresh.push(item);
                }
            }
            if after != before {
                offsets.insert(id.to_owned(), json!(after));
            }
        }
        let items = current["items"].as_array()?;
        let sessions: HashSet<&str> = items.iter().filter_map(|i| i["session"].as_str()).collect();
        let stale = sessions.len() < items.len();
        if !fresh.is_empty() || !offsets.is_empty() || stale {
            self.write(Delta {
                items: fresh,
                offsets,
                ..Delta::default()
            })?;
        }
        let s = &self.state;
        let mut entries: Vec<Value> = s["items"].as_array()?.clone();
        for f in s["doctor"].as_array()? {
            entries.push(doctor_item(f)?);
        }
        for r in s["releases"].as_array()? {
            entries.push(release_item(r)?);
        }
        entries.extend(self.from.projected.iter().cloned());
        let cleared: HashSet<String> = strings(&s["cleared"]).into_iter().collect();
        let read: HashSet<String> = strings(&s["read"]).into_iter().collect();
        let titles: HashMap<&str, String> = self
            .from
            .records
            .iter()
            .filter_map(|r| {
                let id = r["id"].as_str()?;
                Some((
                    id,
                    crate::sessions::record::store::title(r, &format!("Session {id}")),
                ))
            })
            .collect();
        let mut items: Vec<Value> = by_time(entries)?
            .into_iter()
            .filter(|e| !cleared.contains(&id_of(e)))
            .map(|mut e| {
                let id = id_of(&e);
                let release = match e["target"]["kind"].as_str() {
                    Some("release") => self
                        .from
                        .notes
                        .iter()
                        .find(|n| n["version"] == e["target"]["version"])
                        .cloned(),
                    _ => None,
                };
                let muted = self.from.muted.covers(&e);
                let map = e.as_object_mut()?;
                map.shift_remove("fingerprint");
                map.shift_remove("bot");
                map.shift_remove("tells");
                if muted {
                    map.insert("muted".into(), json!(true));
                }
                if let Some(notes) = release {
                    map.insert("notes".into(), notes);
                }
                map.insert("id".into(), json!(id));
                map.insert("read".into(), json!(read.contains(&id)));
                if let Some(session) = map["session"].as_str().filter(|s| !s.is_empty()) {
                    let title = titles
                        .get(session)
                        .cloned()
                        .unwrap_or_else(|| format!("Session {session}"));
                    map.insert("sessionTitle".into(), json!(title));
                }
                Some(e)
            })
            .collect::<Option<_>>()?;
        items.reverse();
        Some(items)
    }
}

/// `planDelivery` in delivery-plan.ts over `items` (newest first): the plan, and the ids skipped.
fn plan_delivery(
    items: &[Value],
    settings: &Value,
    started_at: &str,
    delivered: &[String],
    now: &str,
    seen_at: &dyn Fn(&str) -> Option<String>,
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
    let now_ms = iso_ms(now)?;
    let mut skipped = Vec::new();
    let mut pending = Vec::new();
    for item in items {
        let kind = item["kind"].as_str()?;
        let id = item["id"].as_str()?;
        let at = item["at"].as_str()?;
        if kind == "release" {
            continue;
        }
        let fresh = (kind == "automation" || js_cmp(at, started_at).is_ge())
            && !delivered.iter().any(|d| d == id);
        if !fresh {
            continue;
        }
        let finished = kind == "finished";
        let seen =
            finished && js_cmp(&seen_at(item["session"].as_str()?).unwrap_or_default(), at).is_ge();
        if item["read"] == true || item["muted"] == true || mode(item)? == "off" || seen {
            skipped.push(id.to_owned());
        } else if finished && now_ms - iso_ms(at)? < FINISHED_HOLD_MS {
            continue;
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
            "automation" => item["detail"]
                .as_str()
                .unwrap_or("Open Automations to review")
                .chars()
                .take(300)
                .collect(),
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
pub(super) enum Op {
    List,
    Mark(String, &'static str),
    MarkAll,
    ClearAll,
    Delivered(Vec<String>),
    Delivery {
        claim: bool,
    },
    /// `pendingPushes` since a time, finished turns or not.
    Pending {
        since: String,
        finished: bool,
    },
    /// `claimPushes`.
    Claim(Vec<String>),
    /// A notice kept delivered and pushed (no banner, no phone push), read or not; none when one
    /// with its fingerprint, or one of these others of the same notice, is kept already.
    Notice(Value, bool, Vec<String>),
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
    })?;
    Some(Ok(()))
}

/// `delivery`: the plan, `startedAt` set first and the skipped ones acknowledged.
fn delivery(store: &mut Store, settings: &Value) -> Option<Value> {
    store.read()?;
    let state = store.state.clone();
    let now = store.from.now;
    let started_at = match state["startedAt"].as_str() {
        Some(at) => at.to_owned(),
        None => {
            store.write(Delta {
                started_at: Some(now.to_owned()),
                ..Delta::default()
            })?;
            now.to_owned()
        }
    };
    let records = store.from.records;
    let seen_at = |session: &str| {
        records
            .iter()
            .find(|r| r["id"] == session)
            .and_then(|r| r["seenAt"].as_str().map(str::to_owned))
    };
    let items = store.all()?;
    let delivered = strings(&state["delivered"]);
    let (plan, skipped) = plan_delivery(&items, settings, &started_at, &delivered, now, &seen_at)?;
    if !skipped.is_empty() {
        store.write(Delta {
            delivered: skipped,
            ..Delta::default()
        })?;
    }
    Some(plan)
}

/// `pendingPushes(since)` with pushPending's own filter: the unread question and permission notices
/// since then no push took, and finished turns and what checks told when `finished`. Those of a
/// muted bot count as pushed, so none comes late once it is unmuted.
fn pending(store: &mut Store, since: &str, finished: bool) -> Option<Vec<Value>> {
    store.read()?;
    let taken = strings(&store.state["pushed"]);
    let due = store.all()?.into_iter().filter(|item| {
        let kind = item["kind"].as_str().unwrap_or_default();
        let check = kind == "automation" && item["target"]["kind"] == "session";
        (kind == "input-required" || ((kind == "finished" || check) && finished))
            && item["read"] != true
            && js_cmp(item["at"].as_str().unwrap_or_default(), since).is_ge()
            && !taken.iter().any(|t| item["id"] == t.as_str())
    });
    let (muted, items): (Vec<Value>, Vec<Value>) = due.partition(|item| item["muted"] == true);
    if !muted.is_empty() {
        let ids = muted
            .iter()
            .filter_map(|i| i["id"].as_str().map(str::to_owned));
        store.write(Delta {
            pushed: ids.collect(),
            ..Delta::default()
        })?;
    }
    Some(items)
}

/// `op` over the state file's value `current`: the outcome, and the next state when core writes.
fn run(
    op: &Op,
    current: Option<&Value>,
    from: &Sources,
    config: Option<&Value>,
) -> Option<(Outcome, Option<Value>)> {
    let state = match current {
        Some(value) => parsed_state(value)?,
        None => {
            json!({"read": [], "cleared": [], "delivered": [], "pushed": [], "items": [], "offsets": {}, "doctor": [], "releases": []})
        }
    };
    let mut store = Store {
        state,
        exists: current.is_some(),
        wrote: false,
        from,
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
                crate::cli::columns::columns(&cells).join("\n")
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
                    store.write(delta)?;
                    Ok((json!({"id": id, "read": true}), format!("Marked {id} read")))
                } else {
                    delta.cleared = vec![id.clone()];
                    store.write(delta)?;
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
                })?;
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
                })?;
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
        Op::Pending { since, finished } => {
            Ok((json!(pending(&mut store, since, *finished)?), String::new()))
        }
        Op::Notice(item, read, same) => {
            store.read()?;
            let kept = store.state["items"].as_array()?.iter().any(|i| {
                i["fingerprint"] == item["fingerprint"]
                    || same.iter().any(|s| i["fingerprint"] == *s)
            });
            let id = id_of(item);
            if !kept {
                let seen = vec![id.clone()];
                store.write(Delta {
                    items: vec![item.clone()],
                    read: if *read { seen.clone() } else { Vec::new() },
                    delivered: seen.clone(),
                    pushed: seen,
                    ..Delta::default()
                })?;
            }
            Ok((json!({"id": id}), String::new()))
        }
        Op::Claim(ids) => {
            store.read()?;
            let taken = strings(&store.state["pushed"]);
            let fresh: Vec<String> = ids
                .iter()
                .filter(|id| !taken.contains(id))
                .cloned()
                .collect();
            if !fresh.is_empty() {
                store.write(Delta {
                    pushed: fresh.clone(),
                    ..Delta::default()
                })?;
            }
            Ok((json!(fresh), String::new()))
        }
    };
    let next = store.wrote.then_some(store.state);
    Some((outcome, next))
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let one = |name: &str| call.one(name).filter(|v| !v.is_empty());
    let op = match call.name.as_str() {
        "notifications" => Op::List,
        // cli/checks.rs has refused an id with --all, and neither.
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
            Op::Delivered(call.arg("ids").split(',').map(str::to_owned).collect())
        }
        "notifications delivery" => Op::Delivery {
            claim: call.values.given("claim"),
        },
        // "notifications deliver", the last name cli/dispatch.rs routes here.
        _ => {
            let data = crate::notifications::deliver::deliver(call)?;
            let text = data["detail"]
                .as_str()
                .or(data["status"].as_str())
                .unwrap_or_default()
                .to_owned();
            return Some(say_data(call.json, &data, &text));
        }
    };
    Some(match outcome(call, &op)? {
        Ok((data, text)) => say_data(call.json, &data, &text),
        Err((code, message)) => fail(call.json, code, &message),
    })
}

/// `pendingPushes(since)`, finished turns too when `finished`; `None` for the original.
pub fn pending_pushes(call: &Call, since: &str, finished: bool) -> Option<Vec<Value>> {
    let op = Op::Pending {
        since: since.to_owned(),
        finished,
    };
    outcome(call, &op)?.ok()?.0.as_array().cloned()
}

/// Whether the person has read or cleared the notice `candidate`.
pub(crate) fn seen(call: &Call, candidate: &Value) -> bool {
    let file = PathBuf::from(crate::profile::context::path_of(call, "notifications"));
    let state = read_json(&file).flatten().unwrap_or_default();
    let id = id_of(candidate);
    ["read", "cleared"]
        .iter()
        .any(|key| strings(&state[*key]).contains(&id))
}

/// A read notice on session `session` for the person to review, `title` and `detail`, raised
/// by no hook (a coordinator's allow, ADR-0003); `None` when the Inbox does not read.
pub fn notice(call: &Call, session: &str, title: &str, detail: &str) -> Option<()> {
    let at = crate::shared::state::now_iso();
    let item = json!({
        "session": session,
        "at": at,
        "kind": "coordinator",
        "title": title,
        "detail": detail,
        "fingerprint": hash20(&format!("{session}:{at}:{title}")),
        "target": {"kind": "session", "id": session},
    });
    outcome(call, &Op::Notice(item, true, Vec::new()))?
        .ok()
        .map(|_| ())
}

/// An unread notice that a plan limit is at `percent` (usage/limits/notice.rs), opening Usage;
/// none when one with `fingerprint`, or one of its window's `same` others, is in the Inbox
/// already, cleared or not.
pub fn limit_notice(
    call: &Call,
    fingerprint: &str,
    same: Vec<String>,
    title: &str,
    percent: f64,
) -> Option<()> {
    let item = json!({
        "session": "",
        "at": crate::shared::state::now_iso(),
        "kind": "limit",
        "title": title,
        "percent": crate::shared::formats::js_json::number(percent),
        "fingerprint": fingerprint,
        "target": {"kind": "usage"},
    });
    outcome(call, &Op::Notice(item, false, same))?
        .ok()
        .map(|_| ())
}

/// An unread notice that a sweep cleaned `project` (worktrees/cleanup/sweep.rs): `title`, and under it
/// `branches`.
pub fn cleanup_notice(call: &Call, project: &str, title: &str, branches: &str) -> Option<()> {
    let at = crate::shared::state::now_iso();
    let item = json!({
        "session": "",
        "at": at,
        "kind": "cleanup",
        "title": title,
        "detail": branches,
        "fingerprint": hash20(&format!("cleanup:{project}:{at}")),
        "target": {"kind": "inbox"},
    });
    outcome(call, &Op::Notice(item, false, Vec::new()))?
        .ok()
        .map(|_| ())
}

/// One local Inbox entry per monitor transition. Do not enqueue phone pushes or banners.
pub(crate) fn monitor_notice(call: &Call, id: &str, title: &str) -> Option<()> {
    let item = super::items::automation_item(
        &json!(crate::shared::state::now_iso()),
        title.to_owned(),
        json!("Open Local automation in API Studio to inspect the run."),
        format!("api-monitor:{id}"),
        "inbox",
    );
    outcome(call, &Op::Notice(item, false, Vec::new()))?
        .ok()
        .map(|_| ())
}

/// An unread notice of what is new in the profile's Company library, once for each `fingerprint`.
pub fn library_notice(call: &Call, fingerprint: &str, title: &str, detail: &str) -> Option<()> {
    let item = json!({
        "session": "",
        "at": crate::shared::state::now_iso(),
        "kind": "library",
        "title": title,
        "detail": detail,
        "fingerprint": fingerprint,
        "target": {"kind": "inbox"},
    });
    outcome(call, &Op::Notice(item, false, Vec::new()))?
        .ok()
        .map(|_| ())
}

/// `claimPushes(ids)`: the ones no other process took first, now marked pushed.
pub fn claim_pushes(call: &Call, ids: Vec<String>) -> Option<Vec<String>> {
    let (claimed, _) = outcome(call, &Op::Claim(ids)).and_then(Result::ok)?;
    Some(strings(&claimed))
}

fn records_of(call: &Call) -> Option<Vec<Value>> {
    let sessions = crate::profile::context::path_of(call, "sessions");
    let records = crate::sessions::record::store::readable(Path::new(&sessions))?;
    Some(records.into_iter().map(Value::Object).collect())
}

/// `op` over the profile's Inbox, its state written under its lock when the op changes it.
pub(super) fn outcome(call: &Call, op: &Op) -> Option<Outcome> {
    let config = match op {
        Op::Delivery { .. } => Some(crate::profile::config::load(Path::new(
            &crate::profile::context::path_of(call, "config"),
        ))??),
        _ => None,
    };
    let records = records_of(call)?;
    let events = PathBuf::from(crate::profile::context::path_of(call, "events"));
    let notes = crate::release::about::notes()?;
    let now = crate::shared::state::now_iso();
    let file = PathBuf::from(crate::profile::context::path_of(call, "notifications"));
    let gates = projected(call, &records)?;
    let from = Sources {
        records: &records,
        events: &events,
        projected: &gates,
        notes: &notes,
        muted: &Muted::load(call, &records),
        version: &crate::cli::table::table().version,
        now: &now,
    };
    let (outcome, next) = run(op, read_json(&file)?.as_ref(), &from, config.as_ref())?;
    if next.is_none() {
        return Some(outcome);
    }
    write(call, &file, op, &from, config.as_ref())
}

/// The run again under the state file's lock, its next state written as `changeJson` writes it;
/// a delivery's claim under the delivery lock, a push's under the push lock, too.
fn write(
    call: &Call,
    file: &Path,
    op: &Op,
    from: &Sources,
    config: Option<&Value>,
) -> Option<Outcome> {
    let change = || {
        change_json::<Outcome, ()>(file, |current| {
            // Read again under the lock: an older reader would drop what it saw of a newer notice.
            let Some(records) = records_of(call) else {
                return Change::Original;
            };
            let Some(gates) = projected(call, &records) else {
                return Change::Original;
            };
            let from = Sources {
                records: &records,
                projected: &gates,
                muted: &Muted::load(call, &records),
                ..*from
            };
            match run(op, current, &from, config) {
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
            crate::shared::state::locked_at(&lock, change)??
        }
        Op::Claim(_) => {
            let lock = PathBuf::from(format!("{}.push.lock", file.to_str()?));
            crate::shared::state::locked_at(&lock, change)??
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
        let (plan, skipped) = plan_delivery(
            &items,
            &settings,
            "2026-11-01T00:00:00.000Z",
            &[],
            "2026-11-03T00:00:00.000Z",
            &|_| None,
        )
        .unwrap_or_default();
        assert_eq!(plan["kind"], "digest");
        assert_eq!(plan["title"], "2 Mesa notices");
        assert_eq!(plan["sound"], true);
        assert_eq!(skipped, vec!["c".to_owned()]);
        assert!(plan["id"].as_str().is_some_and(|id| id.len() == 27));
    }

    #[test]
    fn a_coordinator_notice_stays_read_beside_the_workers_newer_prompt() {
        let events = std::env::temp_dir().join("mesa-inbox-coordinator-test-none");
        let from = Sources {
            records: &[],
            events: &events,
            projected: &[],
            notes: &[],
            muted: &Muted::of(&[], &[]),
            version: "0.0.0",
            now: "2026-11-02T00:00:09.000Z",
        };
        let notice = |kind: &str, at: &str, title: &str| json!({"session": "wo12rker", "at": at, "kind": kind, "title": title, "fingerprint": hash20(title), "target": {"kind": "session", "id": "wo12rker"}});
        let allowed = notice(
            "coordinator",
            "2026-11-02T00:00:01.000Z",
            "Allowed by coordinator: tests",
        );
        let (_, state) = run(&Op::Notice(allowed, true, Vec::new()), None, &from, None).unwrap();
        let mut state = state.unwrap();
        let asks = notice(
            "input-required",
            "2026-11-02T00:00:05.000Z",
            "Session needs permission",
        );
        let items = state["items"].as_array_mut().unwrap();
        items.push(asks);
        let (listed, _) = run(&Op::List, Some(&state), &from, None).unwrap();
        let listed = listed.unwrap().0;
        let shown: Vec<(&str, bool)> = listed
            .as_array()
            .unwrap()
            .iter()
            .map(|i| (i["kind"].as_str().unwrap(), i["read"] == true))
            .collect();
        assert!(shown.contains(&("coordinator", true)));
        assert!(shown.contains(&("input-required", false)));
    }

    #[test]
    fn a_muted_bots_notices_stay_unread_and_reach_no_banner_or_phone_even_later() {
        let events = std::env::temp_dir().join("mesa-inbox-muted-test-none");
        let records = [
            json!({"id": "home0001", "bot": "scout"}),
            json!({"id": "work0001", "parent": "home0001"}),
            json!({"id": "mine0001"}),
        ];
        let asks = |session: &str, at: &str| json!({"session": session, "at": at, "kind": "input-required", "title": "Session needs permission", "fingerprint": session, "target": {"kind": "session", "id": session}});
        let state = json!({"read": [], "cleared": [], "startedAt": "2026-11-01T00:00:00.000Z", "items": [
            asks("work0001", "2026-11-02T00:00:01.000Z"),
            asks("mine0001", "2026-11-02T00:00:05.000Z"),
        ]});
        let budget = json!({"session": "", "at": "2026-11-02T00:00:03.000Z", "kind": "automation", "bot": "scout", "title": "t", "detail": "d", "fingerprint": "budget", "target": {"kind": "automations"}});
        let muted = |on: bool| Muted::of(&[json!({"name": "scout", "muted": on})], &records);
        let config = json!({"notifications": {"inputRequired": "sound", "automation": "sound", "quiet": false}});
        let go = |op: &Op, state: &Value, on: bool| {
            let from = Sources {
                records: &records,
                events: &events,
                projected: std::slice::from_ref(&budget),
                notes: &[],
                muted: &muted(on),
                version: "0.0.0",
                now: "2026-11-02T00:00:09.000Z",
            };
            let (said, next) = run(op, Some(state), &from, Some(&config)).unwrap();
            (said.unwrap().0, next.unwrap_or_else(|| state.clone()))
        };
        let pushes = Op::Pending {
            since: "2026-11-01T00:00:00.000Z".into(),
            finished: false,
        };
        let sessions = |items: &Value| -> Vec<String> {
            let items = items.as_array().unwrap().iter();
            items
                .map(|i| i["session"].as_str().unwrap().to_owned())
                .collect()
        };

        let (listed, _) = go(&Op::List, &state, true);
        assert_eq!(sessions(&listed), ["mine0001", "", "work0001"]);
        for (at, muted) in [(0, None), (1, Some(true)), (2, Some(true))] {
            assert_eq!(listed[at]["read"], false);
            assert_eq!(listed[at].get("muted").and_then(Value::as_bool), muted);
            assert!(listed[at].get("bot").is_none());
        }
        let (plan, state) = go(&Op::Delivery { claim: true }, &state, true);
        assert_eq!(plan["kind"], "notice");
        assert_eq!(plan["target"]["id"], "mine0001");
        let (pushed, state) = go(&pushes, &state, true);
        assert_eq!(sessions(&pushed), ["mine0001"]);

        // Unmuted, what came meanwhile is not sent late.
        assert_eq!(
            go(&Op::Delivery { claim: true }, &state, false).0["kind"],
            "none"
        );
        assert_eq!(sessions(&go(&pushes, &state, false).0), ["mine0001"]);
    }
}
