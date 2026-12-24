//! A board look over a profile's session records (core's sessions/service/board.ts boardLook,
//! board/board.ts listSessions, board/managed.ts managedRow): each record merged with its tmux
//! window and hook log, placed by Faro's rules, then the line counts, pull requests and crew news
//! the look adds. Everything a look could need that this port does not do (an agent listing with a
//! session in it, a model that supervises, readings to refresh, a checkout to diff, gh to ask, a
//! lock held, a record or file it does not read) is `None`, decided before any write.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::hooks::signals::{self as hooks, Event};
use crate::sessions::board::faro::{self, Signals, Window, ms};
use crate::sessions::window::tmux::Failed;

const RECENT_MS: i64 = 24 * 60 * 60 * 1000;
const FRESH_MS: i64 = 60_000;
/// How old the kept listing may be when `claude agents` does not answer.
const STALE_MS: i64 = 10 * FRESH_MS;
use crate::sessions::record::store::GENERAL_PROJECT as GENERAL;

/// A write the look makes once every row is settled.
enum Write {
    /// A record's new value (store.update with wait: false).
    Record(String, Value),
    /// sessions/listing.json, as keptListing writes it.
    Listing(String),
    /// pr-branches.json's value (withPullRequests' saveCache).
    Prs(Value),
}

/// The rows of `mesa sessions` in `scope` (board, all or archived), as boardLook gives them, or
/// the tmux failure that fails the look.
pub fn rows(call: &Call, scope: &str) -> Option<Result<Vec<Value>, Failed>> {
    look(call, scope, true)
}

/// One look; with `reconcile`, the exits and queued starts it finds due follow it.
fn look(call: &Call, scope: &str, reconcile: bool) -> Option<Result<Vec<Value>, Failed>> {
    let registry_file = crate::profile::context::path(call, "registry")?;
    let registry = match crate::projects::registry::registry_read(Path::new(&registry_file)) {
        Ok(registry) => registry,
        Err(failure) => return Some(Err(failure.into())),
    };
    let sessions = PathBuf::from(crate::profile::context::path(call, "sessions")?);
    let root = sessions.parent()?.to_path_buf();
    let profile = crate::profile::context::name(call)?;
    let every: Vec<Value> = crate::sessions::record::store::readable(&sessions)?
        .into_iter()
        .map(Value::Object)
        .collect();
    let config = match crate::profile::config::read(&root.join("config.yaml")) {
        Ok(config) => config,
        Err(failure) => return Some(Err(failure.into())),
    };
    // The chosen model, if it runs supervision automatically, places unsure rows beside the look.
    let placements = PathBuf::from(crate::profile::context::path(call, "placements")?);
    let supervisor = crate::decisions::place::supervising(call)?;
    let supervise = supervisor.as_deref().map(|p| (p, placements.as_path()));
    let tasks = match crate::tasks::file::read(&root.join("tasks.json"))? {
        Ok((tasks, _)) => tasks,
        Err(failure) => return Some(Err(failure.into())),
    };
    let now_ms = crate::shared::state::now_ms();
    let now = crate::shared::state::iso(now_ms);
    let mut in_scope = Vec::new();
    for r in &every {
        let keep = match scope {
            "all" => true,
            "archived" => r.get("archivedAt").is_some(),
            _ => {
                r.get("archivedAt").is_none()
                    && match r.get("endedAt") {
                        None => true,
                        Some(at) => now_ms - ms(at.as_str()?)? < RECENT_MS,
                    }
            }
        };
        if keep {
            in_scope.push(r.clone());
        }
    }
    let parents = parents_now(&every);
    let mut children: Vec<(String, Vec<String>)> = Vec::new();
    for (id, parent) in &parents {
        let Some(parent) = parent else { continue };
        match children.iter_mut().find(|(p, _)| p == parent) {
            Some((_, kids)) => kids.push(id.clone()),
            None => children.push((parent.clone(), vec![id.clone()])),
        }
    }
    // The tmux look: the pane-died hook as this mesa sets it, then the windows.
    let socket = format!("mesa-{profile}");
    // Any record at all, so a stale hook heals even when only old sessions are left; tmux missing
    // or hung fails the look (tmux_unavailable), a set-hook tmux refuses does not.
    if !every.is_empty() && !hook_set(&socket, &profile).unwrap_or(false) {
        let hook = crate::sessions::window::tmux::pane_died_hook(
            &crate::shared::self_path::me()?,
            &profile,
        );
        if let Err(failed) = crate::sessions::window::tmux::run(
            &socket,
            &["set-hook", "-g", "pane-died", &hook],
            None,
        ) {
            return Some(Err(failed));
        }
    }
    let windows = if in_scope.is_empty() {
        Vec::new()
    } else {
        match crate::sessions::window::tmux::windows(&socket, None) {
            Ok(rows) => rows,
            Err(failed) => return Some(Err(failed)),
        }
    };
    let label = |w: &Value| {
        format!(
            "{}:{}",
            w["project"].as_str().unwrap_or_default(),
            w["window"].as_str().unwrap_or_default()
        )
    };
    let by_label: HashMap<String, Value> = windows.iter().map(|w| (label(w), w.clone())).collect();
    let live: HashSet<String> = windows
        .iter()
        .filter(|w| w["dead"] != true)
        .map(label)
        .collect();
    let events_dir = sessions.join("events");
    let mut logs: HashMap<String, Vec<Event>> = HashMap::new();
    let mut events = |id: &str| -> Option<Vec<Event>> {
        if let Some(found) = logs.get(id) {
            return Some(found.clone());
        }
        let read = hooks::read(&events_dir, id)?;
        logs.insert(id.to_owned(), read.clone());
        Some(read)
    };
    let mut writes = Vec::new();
    // The listing: Claude's from the kept file while every running Claude session's window lives
    // and its last hook is no wait.
    let mut reuse = false;
    {
        let running: Vec<&Value> = in_scope
            .iter()
            .filter(|r| {
                r["agent"] == "claude"
                    && r.get("endedAt").is_none()
                    && faro::AGENT_STATES
                        .contains(&r["lastState"]["state"].as_str().unwrap_or_default())
            })
            .collect();
        if !running.is_empty() {
            reuse = true;
            for r in running {
                let log = events(r["id"].as_str()?)?;
                let waits = match hooks::state_event("claude", &log)? {
                    Some(e) => hooks::hook_state("claude", e)?.is_some_and(|s| !faro::waiting(s)),
                    None => false,
                };
                if !live.contains(&target(r)) || !waits {
                    reuse = false;
                }
            }
        }
    }
    let listing_file = sessions.join("listing.json");
    let home = crate::sessions::native::history::home()?;
    let kept = if reuse {
        kept_listing(&listing_file, now_ms, FRESH_MS)?
    } else {
        None
    };
    // A busy machine: `claude agents` did not answer in time, which says nothing of the sessions. The
    // last listing stands in, and the next look asks again.
    let asked = match kept {
        Some(_) => None,
        None => crate::sessions::native::discover::claude_listed(),
    };
    // It is only shown: nothing is saved, ended or started by what may be over by now.
    let late = (kept.is_none() && asked.is_none()).then_some(());
    let late = match late {
        Some(()) => Some(kept_listing(&listing_file, now_ms, STALE_MS)?.unwrap_or_default()),
        None => None,
    };
    let kept = kept.or(late.clone()).map(|(_, processes)| processes);
    let late = late.map(|(at, _)| at);
    let listed: Vec<Value> = match kept {
        Some(kept) => {
            let mut listed: Vec<Value> =
                crate::sessions::native::discover::codex_listed(&home, now_ms)?
                    .into_iter()
                    .map(|l| l.process)
                    .collect();
            listed.extend(kept.into_iter().filter(|p| p["agent"] == "claude"));
            listed
        }
        None => {
            let codex = crate::sessions::native::discover::codex_listed(&home, now_ms)?;
            let listed: Vec<Value> = asked
                .into_iter()
                .flatten()
                .chain(codex)
                .map(|l| l.process)
                .collect();
            let kept = json!({"at": now, "processes": listed});
            writes.push(Write::Listing(format!(
                "{}\n",
                crate::shared::formats::js_json::compact(&kept)
            )));
            listed
        }
    };
    let elsewhere: HashSet<String> = crate::sessions::native::history::elsewhere(call)?
        .into_iter()
        .collect();
    let mut held: HashSet<String> = every
        .iter()
        .filter_map(|r| r["agentSessionId"].as_str().map(str::to_owned))
        .collect();
    held.extend(elsewhere.iter().cloned());
    let logs = PathBuf::from(crate::profile::context::path(call, "logs")?);
    let read = own_session_ids(&home, &logs, &registry, &in_scope, held)?;
    // Matched with the ids read now, so a session's own thread is never listed as foreign.
    let looked: Vec<Value> = in_scope
        .iter()
        .map(|r| {
            let mut r = r.clone();
            if r.get("agentSessionId").is_none()
                && let Some(id) = r["id"].as_str().and_then(|id| read.get(id))
            {
                r["agentSessionId"] = json!(id);
            }
            r
        })
        .collect();
    let (runs, mut listed_as) = match_listed(&looked, &windows, &listed);
    if let Some(at) = late {
        // A hook since then knows better.
        for id in listed_as.keys().cloned().collect::<Vec<_>>() {
            let log = events(&id)?;
            let last = log.last().and_then(|e| ms(e.get("at")?.as_str()?));
            if last.is_some_and(|last| last > at) {
                listed_as.remove(&id);
            }
        }
    }
    let priority = Priority::new(&registry, config.as_ref());
    let holders = crate::sessions::record::holders::worktree_holders(&every);
    let over = |r: &Value| {
        r.get("endedAt").is_some()
            || ["done", "failed", "stopped"]
                .contains(&r["lastState"]["state"].as_str().unwrap_or_default())
    };
    let mut managed = Vec::new();
    for found in &in_scope {
        let id = found["id"].as_str()?.to_owned();
        let window = by_label.get(&target(found));
        let kids = children
            .iter()
            .find(|(p, _)| *p == id)
            .map(|(_, k)| k.clone())
            .unwrap_or_default();
        let (mut row, saved) = if found["agent"] == "terminal" {
            terminal_row(found, window, &kids, &now, now_ms, &socket, &mut events)?
        } else {
            let seen = Seen {
                listed_as: listed_as.get(&id),
                read: read.get(&id).map(String::as_str),
                supervise,
            };
            agent_row(
                found,
                window,
                &kids,
                &now,
                now_ms,
                &socket,
                &mut events,
                &priority,
                seen,
            )?
        };
        // With no listing to go by, a session without a window only seems over.
        if late.is_some() && found.get("endedAt").is_none() && over(&row) {
            row["lastState"] = found["lastState"].clone();
        }
        if let Some(record) = saved {
            writes.push(Write::Record(id.clone(), record));
        }
        let row_map = row.as_object_mut()?;
        if let Some((_, parent)) = parents.iter().find(|(c, _)| *c == id) {
            row_map.insert(
                "parentNow".into(),
                parent.as_ref().map_or(Value::Null, |p| json!(p)),
            );
        }
        let taken = crate::sessions::record::holders::taken_over(found, &holders);
        if !taken.is_empty() {
            row_map.insert("takenOver".into(), Value::Array(taken));
        }
        let reply = if found.get("endedAt").is_some() {
            match found.get("finalReply") {
                Some(kept) => (!kept.is_null()).then(|| kept.clone()),
                None => {
                    let reply = hooks::last_reply(&events(&id)?);
                    // Kept once, so its log is not read again (finalReply in board.ts).
                    let mut next = found.clone();
                    next["finalReply"] = reply.clone().unwrap_or(Value::Null);
                    let next = stored(&next)?;
                    if next != *found {
                        writes.push(Write::Record(id.clone(), next));
                    }
                    reply
                }
            }
        } else {
            hooks::last_reply(&events(&id)?)
        };
        if let Some(reply) = reply {
            row_map.insert("lastReply".into(), reply);
        }
        // refreshReadings: a live session's readings while it works or when its state just
        // changed, kept on its record (not waited for); one that does not read keeps the last.
        if row_map.get("endedAt").is_none() && row_map.get("agentSessionId").is_some() {
            let state = &row_map["lastState"]["state"];
            let resting = state != "working";
            let settled = resting
                && *state == found["lastState"]["state"]
                && row_map.get("gitBranch").is_some();
            let patch = if settled {
                None
            } else {
                crate::sessions::board::readings::changes(&row)
            };
            if let Some(patch) = patch.filter(|p| !p.is_empty()) {
                let mut record = writes
                    .iter()
                    .rev()
                    .find_map(|w| match w {
                        Write::Record(of, r) if *of == id => Some(r.clone()),
                        _ => None,
                    })
                    .unwrap_or_else(|| found.clone());
                let row_map = row.as_object_mut()?;
                for (key, value) in patch {
                    match value {
                        Some(v) => {
                            record[key] = v.clone();
                            row_map.insert(key.into(), v);
                        }
                        None => {
                            record.as_object_mut()?.remove(key);
                            row_map.remove(key);
                        }
                    }
                }
                writes.push(Write::Record(id.clone(), stored(&record)?));
            }
        }
        managed.push(row);
    }
    // ends.board: a row over by this look records its exit (receipts, the pane-died signal), and a
    // queued session whose wait is over starts, once this look's writes are done.
    // Rows this look found over, their exits recorded once its writes are done.
    let ended_now: Vec<Value> = managed
        .iter()
        .filter(|r| r.get("endedAt").is_none() && over(r) && r.get("backgroundId").is_none())
        .cloned()
        .collect();
    let mut due_after: Vec<String> = Vec::new();
    for r in &every {
        let (Some(after), Some(pending)) = (r["after"].as_str(), r.get("pending")) else {
            continue;
        };
        if r["lastState"]["state"] != "queued" {
            continue;
        }
        let claimed = match pending["claimedAt"].as_str() {
            Some(at) => now_ms - ms(at)? < 30_000,
            None => false,
        };
        let waited = managed.iter().chain(&every).find(|x| x["id"] == after);
        if !claimed && waited.is_none_or(over) && !due_after.iter().any(|a| a == after) {
            due_after.push(after.to_owned());
        }
    }
    // The listed sessions none of this profile's runs, as foreign rows; an archived look lists none.
    if scope != "archived" {
        let mut foreign: Vec<&Value> = listed
            .iter()
            .zip(&runs)
            .filter(|(p, runs)| {
                p["nativeState"] != "stopped"
                    && runs.is_none()
                    && !elsewhere.contains(p["agentSessionId"].as_str().unwrap_or_default())
            })
            .map(|(p, _)| p)
            .collect();
        foreign.sort_by(|a, b| a["startedAt"].as_str().cmp(&b["startedAt"].as_str()));
        for p in foreign {
            managed.push(foreign_row(p, &registry, &priority, &now, now_ms)?);
        }
    }
    if scope == "archived" {
        managed.sort_by(|a, b| {
            b["archivedAt"]
                .as_str()
                .unwrap_or_default()
                .cmp(a["archivedAt"].as_str().unwrap_or_default())
        });
    } else {
        managed.sort_by(|a, b| {
            let (x, y) = (
                a["attention"].as_f64().unwrap_or(0.0),
                b["attention"].as_f64().unwrap_or(0.0),
            );
            y.partial_cmp(&x)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a["startedAt"].as_str().cmp(&b["startedAt"].as_str()))
        });
    }
    let (rows, counted) = line_counts(call, &root, &registry, config.is_some(), managed)?;
    let (rows, prs) = pull_requests(&root, &registry, rows, now_ms);
    if let Some(prs) = prs {
        writes.push(Write::Prs(prs));
    }
    let (latest, asking) = match crew_reports(call)? {
        Ok(reports) => reports,
        Err(failure) => return Some(Err(failure.into())),
    };
    let rows = crew_news(rows, &tasks, &latest, &asking);
    let logs_dir = sessions.join("logs");
    let installed = crate::agents::claude::code_mode::installed();
    let mut rows: Vec<Value> = rows
        .into_iter()
        .map(|mut row| {
            if row["managed"] == true {
                let log = logs_dir.join(format!("{}.log", row["id"].as_str().unwrap_or_default()));
                row["hasOutputLog"] = json!(log.exists());
                if chat_reads_transcript(&row, &installed) {
                    row["chat"] = json!("transcript");
                }
            }
            row
        })
        .collect();
    for row in &mut rows {
        *row = crate::shared::formats::js_json::normalize(row);
    }
    if late.is_some() {
        writes.retain(|write| matches!(write, Write::Prs(_)));
    }
    // Every write. A file another process holds locked is not waited for or written (store.update
    // with wait: false): this look still shows what it learned, and the next one tries again.
    for write in writes {
        let file = match &write {
            Write::Record(id, _) => sessions.join(format!("{id}.json")),
            Write::Listing(_) => listing_file.clone(),
            Write::Prs(_) => root.join("pr-branches.json"),
        };
        match write {
            Write::Listing(text) => {
                let _ = crate::shared::state::write_atomic(&file, text.as_bytes(), 0o600);
            }
            Write::Record(id, value) => {
                let before = every.iter().find(|r| r["id"] == id.as_str());
                let _ = crate::shared::state::change_json_now::<(), ()>(&file, |raw| {
                    // Removed meanwhile (an open whose window failed): shown, not saved.
                    let Some(Value::Object(raw)) = raw else {
                        return crate::shared::state::Change::Fail(());
                    };
                    let mut next = raw.clone();
                    merge_into(&mut next, before, &value);
                    crate::shared::state::Change::Next(Value::Object(next), ())
                });
            }
            Write::Prs(value) => {
                let value = crate::shared::formats::js_json::normalize(&value);
                let _ = crate::shared::state::change_json_now::<(), ()>(&file, |_| {
                    crate::shared::state::Change::Next(value, ())
                });
            }
        }
    }
    keep_line_counts(&root, counted);
    if !reconcile || late.is_some() || (ended_now.is_empty() && due_after.is_empty()) {
        return Some(Ok(rows));
    }
    // end-signals.ts `board`: each exit a missed signal left, then what was queued after a
    // session over now; when either changed anything, the board as it is after them.
    let mut changed = false;
    for row in &ended_now {
        changed |= crate::sessions::end::pane_died::board_exit(call, row).unwrap_or(false)
            || row["kind"] == "run";
    }
    if !due_after.is_empty()
        && let Some(ctx) = crate::profile::config::open(call)
            .and_then(Result::ok)
            .and_then(|config| crate::sessions::start::launch::Ctx::new(call, config))
    {
        for after in &due_after {
            if let Some(due) = crate::sessions::start::queue::start::plan(call, &ctx, after) {
                changed |= crate::sessions::start::queue::start::start(call, &ctx, due).0;
            }
        }
    }
    if changed {
        look(call, scope, false)
    } else {
        Some(Ok(rows))
    }
}

/// Whether Chat shows live Terminal session `row` from its transcript, its agent running on, as
/// `mesa sessions view` cannot restart it in Structured view (code_mode::terminal_only).
fn chat_reads_transcript(
    row: &Value,
    installed: &crate::agents::claude::code_mode::Installed,
) -> bool {
    row["agent"] == "claude"
        && row["kind"] == "interactive"
        && row["alive"] == true
        && row["view"] != "structured"
        && row["background"].is_null()
        && row["endedAt"].is_null()
        && row["agentSessionId"]
            .as_str()
            .and_then(|id| crate::usage::readers::transcript("claude", id).flatten())
            .is_some_and(|file| crate::agents::claude::code_mode::terminal_only(&file, installed))
}

/// store.update's `{...current, ...patch}` of what a look changed: each field `value` sets apart
/// from the record as the look read it (`before`), and each one it dropped, over the file as it is
/// now, so the keys this port does not know stay as they are.
fn merge_into(raw: &mut Map<String, Value>, before: Option<&Value>, value: &Value) {
    let old = before.and_then(Value::as_object);
    for (k, v) in value.as_object().into_iter().flatten() {
        if old.and_then(|o| o.get(k)) != Some(v) {
            raw.insert(k.clone(), crate::shared::formats::js_json::normalize(v));
        }
    }
    for k in old.into_iter().flat_map(|o| o.keys()) {
        if value.get(k).is_none() {
            raw.shift_remove(k);
        }
    }
}

/// `project:window` of a record's window (targetLabel of windowOf).
fn target(r: &Value) -> String {
    format!(
        "{}:{}",
        r["tmux"]["session"].as_str().unwrap_or_default(),
        r["tmux"]["window"].as_str().unwrap_or_default()
    )
}

/// Whether the server's pane-died hook is already this mesa's, so setPaneDiedHook changes
/// nothing (or there is no server for it to reach); `Some(false)` when the original must set it.
fn hook_set(socket: &str, profile: &str) -> Option<bool> {
    let shown = crate::shared::process::run(
        "tmux",
        &[
            "-u",
            "-L",
            socket,
            "-f",
            "/dev/null",
            "show-hooks",
            "-g",
            "pane-died",
        ],
        5,
    )?;
    if !shown.ok {
        return Some(crate::sessions::window::tmux::nothing_there(
            shown.detail()?,
        ));
    }
    let me = crate::shared::self_path::me()?;
    let expected = format!(
        "pane-died[0] {}",
        crate::sessions::window::tmux::pane_died_hook(&me, profile)
    );
    let set: Vec<&str> = shown
        .stdout
        .split('\n')
        .filter(|l| l.starts_with("pane-died["))
        .collect();
    Some(set.len() == 1 && set[0] == expected)
}

/// The kept listing (keptListing): `Some(Some(listed))` when it stands in, saying whether it
/// lists a Claude session; `Some(None)` when it does not read or is `stale` ms old;
/// with when it was made.
fn kept_listing(file: &Path, now_ms: i64, stale: i64) -> Option<Option<(i64, Vec<Value>)>> {
    let Ok(bytes) = std::fs::read(file) else {
        return file.exists().then_some(None).or(Some(None));
    };
    let Ok(kept) = serde_json::from_slice::<Value>(&bytes) else {
        return Some(None);
    };
    let (Some(at), Some(processes)) = (kept["at"].as_str(), kept["processes"].as_array()) else {
        return Some(None);
    };
    let valid = processes.iter().all(|p| {
        ["claude", "codex", "antigravity"].contains(&p["agent"].as_str().unwrap_or_default())
            && p["agentSessionId"].is_string()
            && p["cwd"].is_string()
    });
    if !valid {
        return Some(None);
    }
    let at = ms(at)?;
    if now_ms - at >= stale {
        return Some(None);
    }
    Some(Some((at, processes.clone())))
}

/// familyOf's `next`: the session that continues each one, a resume or a handoff.
fn continuations(records: &[Value]) -> HashMap<String, String> {
    let s = |r: &Value, k: &str| r.get(k).and_then(Value::as_str).map(str::to_owned);
    let mut next: HashMap<String, String> = HashMap::new();
    for r in records {
        if let Some(from) = s(r, "handoffFrom") {
            next.entry(from)
                .or_insert_with(|| s(r, "id").unwrap_or_default());
        }
        if let Some(from) = s(r, "resumedFrom") {
            next.insert(from, s(r, "id").unwrap_or_default());
        }
    }
    for r in records {
        if let Some(by) = s(r, "resumedBy") {
            next.insert(s(r, "id").unwrap_or_default(), by);
        }
    }
    next
}

/// familyOf's `newest`: the newest session continuing `id`, `id` itself when none does.
fn newest(next: &HashMap<String, String>, id: &str) -> String {
    let mut seen = HashSet::new();
    let mut at = id.to_owned();
    while let Some(to) = next.get(&at) {
        if seen.contains(to) {
            break;
        }
        seen.insert(at.clone());
        at = to.clone();
    }
    at
}

/// `familyOf(records)({id, parent})` for a link that is no record (a gate report's): the newest
/// session continuing `parent`, unless that is `id`.
pub fn successor(records: &[Value], id: &str, parent: &str) -> Option<String> {
    let now = newest(&continuations(records), parent);
    (!parent.is_empty() && now != id).then_some(now)
}

/// Where session `id` reports now, by `parents_now`: `None` for no parent.
pub fn parent_now(records: &[Value], id: &str) -> Option<String> {
    parents_now(records)
        .into_iter()
        .find(|(of, _)| of == id)
        .and_then(|(_, now)| now)
}

/// withParentsNow over every record: each child's id and where it reports now.
pub fn parents_now(records: &[Value]) -> Vec<(String, Option<String>)> {
    let s = |r: &Value, k: &str| r.get(k).and_then(Value::as_str).map(str::to_owned);
    let next = continuations(records);
    let by_id: HashMap<String, &Value> = records
        .iter()
        .map(|r| (s(r, "id").unwrap_or_default(), r))
        .collect();
    let newest = |id: &str| newest(&next, id);
    records
        .iter()
        .filter(|r| r.get("parent").is_some())
        .map(|r| {
            let id = s(r, "id").unwrap_or_default();
            let mut seen: HashSet<String> = HashSet::from([id.clone()]);
            let mut from = r;
            let mut parent = s(r, "parent");
            while let Some(p) = parent.clone() {
                if Some(&p) != s(from, "handoffFrom").as_ref() || seen.contains(&p) {
                    break;
                }
                let Some(up) = by_id.get(&p) else { break };
                seen.insert(p);
                from = up;
                parent = s(up, "parent");
            }
            let now = parent.map(|p| newest(&p));
            (id, now.filter(|n| !seen.contains(n)))
        })
        .collect()
}

/// projectPriorities: each project's mesa.yaml priority, 0.5 when unknown; asked only for the
/// attention of a state that weighs it.
struct Priority(Option<HashMap<String, f64>>);

impl Priority {
    fn new(registry: &[Value], config: Option<&Value>) -> Self {
        // listProjects needs the config; without one every project counts as 0.5.
        let Some(config) = config else {
            return Priority(Some(HashMap::new()));
        };
        Priority(
            crate::projects::registry::rows(registry, config).map(|rows| {
                rows.iter()
                    .filter_map(|p| {
                        Some((
                            p["name"].as_str()?.to_owned(),
                            p["priority"].as_f64().unwrap_or(0.5),
                        ))
                    })
                    .collect()
            }),
        )
    }
    fn of(&self, project: &str) -> Option<f64> {
        Some(*self.0.as_ref()?.get(project).unwrap_or(&0.5))
    }
}

/// capturePane(window, 30): its last 30 lines, trailing newlines dropped; none when it fails.
fn capture(socket: &str, r: &Value) -> Option<String> {
    let exact = format!(
        "={}:={}",
        r["tmux"]["session"].as_str()?,
        r["tmux"]["window"].as_str()?
    );
    let ran = crate::shared::process::run(
        "tmux",
        &[
            "-u",
            "-L",
            socket,
            "-f",
            "/dev/null",
            "capture-pane",
            "-p",
            "-t",
            &exact,
            "-S",
            "-30",
        ],
        5,
    )?;
    if !ran.ok {
        return None;
    }
    let lines: Vec<&str> = ran.stdout.trim_end_matches('\n').split('\n').collect();
    Some(lines[lines.len().saturating_sub(30)..].join("\n"))
}

/// secondsBetween(from, until).
fn seconds_between(from: &str, until: i64) -> Option<i64> {
    Some(0.max((until - ms(from)? + 500).div_euclid(1000)))
}

/// saveLook's write of a new lastState: the record as the update leaves it.
fn save_look(found: &Value, learned: Learned) -> Option<Value> {
    let mut record = found.clone();
    // A stopped session keeps the stop's state, and takes only a name, and an id it has none of.
    if found.get("endedAt").is_some() {
        if let Some(id) = learned
            .agent_session_id
            .filter(|_| found.get("agentSessionId").is_none())
        {
            record["agentSessionId"] = json!(id);
        }
        if let Some(name) = learned.agent_name {
            record["agentName"] = json!(name);
        }
        return stored(&record);
    }
    if let Some(id) = learned.agent_session_id {
        record["agentSessionId"] = json!(id);
    }
    if let Some(name) = learned.agent_name {
        record["agentName"] = json!(name);
    }
    let Some(next) = learned.state else {
        return stored(&record);
    };
    let at_work = ["working", "waiting-permission", "waiting-question"];
    let finished = ["idle", "done", "failed"];
    let last = &found["lastState"];
    let s = |v: &Value| v["state"].as_str().unwrap_or_default().to_owned();
    let another_turn = s(last) == "idle"
        && s(next) == "idle"
        && last["source"] == "hook"
        && next["source"] == "hook"
        && next["at"].as_str() > last["at"].as_str();
    let unread = found["agent"] != "terminal"
        && ((at_work.contains(&s(last).as_str()) && finished.contains(&s(next).as_str()))
            || another_turn);
    // The record keeps it in its schema's order; the row shows Faro's own.
    let mut state = Map::new();
    for key in ["state", "confidence", "at", "source", "basis"] {
        if let Some(v) = next.get(key) {
            state.insert(key.into(), v.clone());
        }
    }
    record["lastState"] = Value::Object(state);
    if unread {
        record["unread"] = json!(true);
    }
    stored(&record)
}

/// What a look learned of a session, for saveLook: a new state, an agent session id, a name.
struct Learned<'a> {
    state: Option<&'a Value>,
    agent_session_id: Option<&'a str>,
    agent_name: Option<&'a str>,
}

/// What one look saw of a session beside its window: the process the listing names for it, and
/// the agent session id read for an agent that picks its own.
struct Seen<'a> {
    listed_as: Option<&'a Value>,
    read: Option<&'a str>,
    /// The supervising model and the placements file, when a model places unsure rows.
    supervise: Option<(&'a str, &'a Path)>,
}

/// match.ts `matchListed`: for each listed process the record it runs as (a background handle by
/// its id; else by its pane's pid, then by agent session id, the newest open record holding it),
/// and each record's listed process. Only an open record runs anywhere.
fn match_listed(
    records: &[Value],
    windows: &[Value],
    listed: &[Value],
) -> (Vec<Option<String>>, HashMap<String, Value>) {
    let open: Vec<&Value> = records
        .iter()
        .filter(|r| r.get("endedAt").is_none())
        .collect();
    let id = |r: &Value| r["id"].as_str().unwrap_or_default().to_owned();
    let by_window: HashMap<String, String> = open
        .iter()
        .filter(|r| r["agent"] != "terminal")
        .map(|r| (target(r), id(r)))
        .collect();
    let label = |w: &Value| {
        format!(
            "{}:{}",
            w["project"].as_str().unwrap_or_default(),
            w["window"].as_str().unwrap_or_default()
        )
    };
    let by_pane: HashMap<i64, Option<String>> = windows
        .iter()
        .filter_map(|w| {
            Some((
                w["panePid"].as_f64()? as i64,
                by_window.get(&label(w)).cloned(),
            ))
        })
        .collect();
    let keyed = |key: &str| -> HashMap<String, String> {
        open.iter()
            .filter_map(|r| Some((r[key].as_str().filter(|k| !k.is_empty())?.to_owned(), id(r))))
            .collect()
    };
    let (by_session, by_background) = (keyed("agentSessionId"), keyed("backgroundId"));
    let runs: Vec<Option<String>> = listed
        .iter()
        .map(
            |p| match p["backgroundId"].as_str().filter(|b| !b.is_empty()) {
                Some(handle) => by_background.get(handle).cloned(),
                None => p["pid"]
                    .as_f64()
                    .and_then(|pid| by_pane.get(&(pid as i64)).cloned().flatten())
                    .or_else(|| by_session.get(p["agentSessionId"].as_str()?).cloned()),
            },
        )
        .collect();
    let mut listed_as = HashMap::new();
    for (p, runs) in listed.iter().zip(&runs) {
        if let Some(id) = runs {
            listed_as.insert(id.clone(), p.clone());
        }
    }
    (runs, listed_as)
}

/// agent-ids.ts `ownSessionIds`, for the agents that pick their own id: each session that ran and
/// has none yet gets, newest session first and each taking one no session holds, Codex's newest
/// interactive thread started in its folder between its window opening and its stop, or the first
/// conversation Antigravity's log for its window names.
fn own_session_ids(
    home: &str,
    logs: &Path,
    registry: &[Value],
    records: &[Value],
    mut held: HashSet<String>,
) -> Option<HashMap<String, String>> {
    let mut unread: Vec<&Value> = records
        .iter()
        .filter(|r| {
            (r["agent"] == "codex" || r["agent"] == "antigravity")
                && r.get("agentSessionId").is_none()
                && faro::AGENT_STATES
                    .contains(&r["lastState"]["state"].as_str().unwrap_or_default())
        })
        .collect();
    let mut read = HashMap::new();
    if unread.is_empty() {
        return Some(read);
    }
    unread.sort_by(|a, b| b["startedAt"].as_str().cmp(&a["startedAt"].as_str()));
    for r in unread {
        let project = registry.iter().find(|e| e["name"] == r["project"]);
        if project.is_none() && r["project"] != GENERAL {
            continue;
        }
        let path = project.and_then(|p| p["path"].as_str());
        let Ok(folder) = crate::sessions::start::launch::folder_of(r.as_object()?, path) else {
            continue;
        };
        if r["agent"] == "antigravity" {
            let log = logs.join(format!("{}.agy.log", r["id"].as_str()?));
            let found = crate::hooks::antigravity::first_conversation(log.to_str()?)
                .filter(|id| !held.contains(id));
            if let Some(id) = found {
                held.insert(id.clone());
                read.insert(r["id"].as_str()?.to_owned(), id);
            }
            continue;
        }
        let since = ms(r["startedAt"].as_str()?)?;
        let until = match r["endedAt"].as_str() {
            Some(at) => ms(at)?,
            None => i64::MAX,
        };
        let mut best: Option<(i64, String)> = None;
        for t in crate::sessions::native::history::conversations_codex(home, since)? {
            let (Some(start), Some(Some(cwd))) = (
                ms(&t.started_at),
                crate::sessions::native::history::plain(Some(t.cwd)),
            ) else {
                continue;
            };
            let within = start >= since && start < until;
            if cwd == folder
                && within
                && !held.contains(&t.id)
                && best.as_ref().is_none_or(|(b, _)| start > *b)
            {
                best = Some((start, t.id));
            }
        }
        if let Some((_, id)) = best {
            held.insert(id.clone());
            read.insert(r["id"].as_str()?.to_owned(), id);
        }
    }
    Some(read)
}

/// foreign.ts `foreignRow`: a listed session no record runs, its project from its folder and its
/// state from the listing alone (a guess at working, 0.5, from one that says none).
fn foreign_row(
    p: &Value,
    registry: &[Value],
    priority: &Priority,
    now: &str,
    now_ms: i64,
) -> Option<Value> {
    let project = crate::projects::registry::project_of(p["cwd"].as_str()?, registry);
    let listed = faro::listed_state(p);
    let (state, confidence) = listed.unwrap_or(("working", 0.5));
    let last = json!({"state": state, "confidence": confidence, "at": now, "source": "listing"});
    let signals = Signals {
        now_ms,
        now: now.to_owned(),
        agent: p["agent"].as_str()?,
        background: false,
        last: &last,
        ended: false,
        event: None,
        window: Window {
            exists: true,
            dead: false,
            dead_status: None,
            dead_signal: None,
        },
        tail: None,
        listed,
        moved_on: None,
        placed: None,
        priority: project.as_deref().map_or(Some(0.5), |p| priority.of(p))?,
    };
    let (classified, attention, decision) = faro::place(&signals, now)?;
    let mut row = p.as_object()?.clone();
    let status = row.shift_remove("status");
    row.shift_remove("waitingFor");
    row.insert("lastState".into(), classified);
    row.insert(
        "attention".into(),
        attention
            .is_finite()
            .then(|| crate::shared::formats::js_json::number(attention))?,
    );
    row.insert("decision".into(), decision);
    let own = p
        .get("pid")
        .cloned()
        .unwrap_or_else(|| p["agentSessionId"].clone());
    let own = own.as_str().map_or_else(|| own.to_string(), str::to_owned);
    row.insert("id".into(), json!(format!("ext-{own}")));
    row.insert("managed".into(), json!(false));
    row.insert("project".into(), json!(project));
    row.insert("alive".into(), json!(true));
    if let Some(status) = status {
        row.insert("agentStatus".into(), status);
    }
    let running = seconds_between(p["startedAt"].as_str()?, now_ms)?;
    row.insert("runningSeconds".into(), json!(running));
    Some(Value::Object(row))
}

type Events<'a> = dyn FnMut(&str) -> Option<Vec<Event>> + 'a;

/// managedRow for a plain terminal.
fn terminal_row(
    found: &Value,
    window: Option<&Value>,
    kids: &[String],
    now: &str,
    now_ms: i64,
    socket: &str,
    events: &mut Events,
) -> Option<(Value, Option<Value>)> {
    let id = found["id"].as_str()?;
    let ended = found.get("endedAt").is_some();
    let setup = if ended {
        None
    } else {
        hooks::setup_state(&events(id)?)
    };
    let alive = window.is_some_and(|w| w["dead"] != true);
    let state = if ended {
        found["lastState"]["state"].as_str()?.to_owned()
    } else {
        match &setup {
            Some((state, _)) => (*state).to_owned(),
            None => (if alive { "working" } else { "done" }).to_owned(),
        }
    };
    let (last_state, saved) = if found["lastState"]["state"] == state.as_str() {
        (found["lastState"].clone(), None)
    } else {
        let at = setup.as_ref().map_or(json!(now), |(_, at)| at.clone());
        let source = if setup.is_some() { "hook" } else { "tmux" };
        let next = json!({"state": state, "confidence": 1, "at": at, "source": source});
        let learned = Learned {
            state: Some(&next),
            agent_session_id: None,
            agent_name: None,
        };
        let saved = save_look(found, learned)?;
        (next, Some(saved))
    };
    let tail = if window.is_some() && !ended {
        capture(socket, found)
    } else {
        None
    };
    let mut row = saved.clone().unwrap_or_else(|| found.clone());
    let until = match row.get("endedAt") {
        Some(at) => ms(at.as_str()?)?,
        None => now_ms,
    };
    let running = seconds_between(row["startedAt"].as_str()?, until)?;
    let map = row.as_object_mut()?;
    map.insert("lastState".into(), last_state);
    map.insert("attention".into(), json!(0));
    map.insert("managed".into(), json!(true));
    map.insert("children".into(), json!(kids));
    map.insert("alive".into(), json!(alive));
    map.insert("runningSeconds".into(), json!(running));
    if let Some(tail) = tail.filter(|t| !t.is_empty()) {
        let trimmed = tail.trim_end_matches(crate::shared::formats::schema::is_js_space);
        map.insert(
            "lastOutput".into(),
            json!(trimmed.split('\n').next_back().unwrap_or_default()),
        );
    }
    if found.get("parent").is_some() && hooks::setup_failed(&events(id)?) {
        map.insert("setupFailed".into(), json!(true));
    }
    if window.is_some_and(|w| w["held"] == true) {
        map.insert("held".into(), json!(true));
    }
    map.insert("supervision".into(), json!({"source": "rules"}));
    Some((row, saved))
}

/// managedRow for an agent's session.
#[allow(clippy::too_many_arguments)]
fn agent_row(
    found: &Value,
    window: Option<&Value>,
    kids: &[String],
    now: &str,
    now_ms: i64,
    socket: &str,
    events: &mut Events,
    priority: &Priority,
    seen: Seen,
) -> Option<(Value, Option<Value>)> {
    let id = found["id"].as_str()?;
    let agent = found["agent"].as_str()?;
    // A listing row that gives no state (Codex's) says nothing: not the state, nor that it lives.
    let listed = seen.listed_as.filter(|p| faro::listed_state(p).is_some());
    let listing = listed.and_then(faro::listed_state);
    let woke = found["events"]
        .as_array()?
        .iter()
        .rfind(|e| e["type"] == "woke" || e["type"] == "switched")
        .and_then(|e| e["at"].as_str())
        .unwrap_or_default()
        .to_owned();
    let ended = found.get("endedAt").is_some();
    let logged = if ended { Vec::new() } else { events(id)? };
    let recent: Vec<Event> = logged
        .iter()
        .filter(|e| e["at"].as_str().unwrap_or_default() >= woke.as_str())
        .cloned()
        .collect();
    let event = hooks::state_event(agent, &recent)?;
    let quitting = found.get("sleeping").is_some() || found.get("switching").is_some();
    let tail = if window.is_some() && !ended {
        capture(socket, found)
    } else {
        None
    };
    let dead = window.is_some_and(|w| w["dead"] == true);
    let moved_on = event.and_then(|e| super::moved_on(found, e, now_ms, tail.as_deref()));
    let last_output = tail
        .as_deref()
        .and_then(|t| crate::agents::reading::screen::last_line(agent, t))
        .filter(|l| !l.is_empty());
    let ran = faro::AGENT_STATES.contains(&found["lastState"]["state"].as_str()?);
    let last = &found["lastState"];
    // The screen the model may place: a live pane no hook or listing speaks for (wantOf); the look
    // only says it wants it placed, and takes a reply already saved for this very screen.
    let shown = tail
        .as_deref()
        .filter(|_| window.is_some() && !dead && event.is_none() && listing.is_none());
    let want = match (seen.supervise, shown) {
        (Some((provider, _)), Some(tail)) if ran && agent != "antigravity" => {
            crate::decisions::place::want_of(found, agent, tail, provider)
        }
        _ => None,
    };
    let reply = seen
        .supervise
        .and_then(|(_, file)| crate::decisions::place::look(file, id, want.as_ref()));
    let placed = reply.as_ref().and_then(|r| {
        let p = &r["placed"];
        Some((
            p["state"].as_str()?.to_owned(),
            p["confidence"].as_f64()?,
            p["source"].as_str()?.to_owned(),
        ))
    });
    let (classified, attention, decision) = if ran {
        let state_now = {
            // Priority matters only to the states that weigh it.
            let signals = signals_for(
                found,
                agent,
                window,
                event,
                tail.as_deref(),
                dead,
                ended || quitting,
                now,
                now_ms,
                listing,
                moved_on,
                placed.clone(),
                0.5,
            );
            faro::classify(&signals)?
        };
        let p = match state_now["state"].as_str()? {
            "done" => 0.5,
            _ if ended || quitting => 0.5,
            _ => priority.of(found["project"].as_str()?)?,
        };
        let signals = signals_for(
            found,
            agent,
            window,
            event,
            tail.as_deref(),
            dead,
            ended || quitting,
            now,
            now_ms,
            listing,
            moved_on,
            placed,
            p,
        );
        let (c, a, d) = faro::place(&signals, now)?;
        (c, a, Some(d))
    } else {
        (last.clone(), 0.0, None)
    };
    let changed = classified["state"] != last["state"]
        || classified["source"] != last["source"]
        || (classified["state"] == "idle"
            && classified["at"] != last["at"]
            && event.is_none_or(|e| e["event"] != "SessionStart"));
    // Listed by its pane's pid under another id: a /clear started a new conversation there; else
    // the id read for an agent that picks its own (Codex). A /rename, as the listing names it now.
    let moved = listed
        .and_then(|l| l["agentSessionId"].as_str())
        .filter(|m| Some(*m) != found["agentSessionId"].as_str());
    let agent_session_id = moved.or(seen.read);
    let agent_name = listed
        .and_then(|l| l["name"].as_str())
        .filter(|n| !n.is_empty() && Some(*n) != found["agentName"].as_str());
    let saved = if changed || agent_session_id.is_some() || agent_name.is_some() {
        let learned = Learned {
            state: changed.then_some(&classified),
            agent_session_id,
            agent_name,
        };
        Some(save_look(found, learned)?).filter(|s| s != found)
    } else {
        None
    };
    let record = saved.clone().unwrap_or_else(|| found.clone());
    let activity = if classified["state"] == "working" {
        hooks::activity(&recent)
    } else {
        None
    };
    let subagents = hooks::subagents(&recent);
    let end = match record.get("endedAt") {
        Some(at) => Some(at.as_str()?.to_owned()),
        None => ["done", "failed", "stopped"]
            .contains(&classified["state"].as_str()?)
            .then(|| classified["at"].as_str().map(str::to_owned))
            .flatten(),
    };
    let running = if ran {
        let until = match &end {
            Some(at) => ms(at)?,
            None => now_ms,
        };
        seconds_between(record["startedAt"].as_str()?, until)?
    } else {
        0
    };
    let conversation = record["goal"]
        .as_str()
        .is_some_and(|g| !crate::shared::formats::schema::js_trim(g).is_empty())
        || record["events"]
            .as_array()?
            .iter()
            .any(|e| e["type"] == "send")
        || hooks::prompted(&logged);
    let source = classified["source"].as_str()?;
    let supervision = if source == "jev" || source == "clef" {
        source.to_owned()
    } else {
        "rules".to_owned()
    };
    let mut row = record;
    let map = row.as_object_mut()?;
    map.insert("lastState".into(), classified);
    map.insert(
        "attention".into(),
        attention
            .is_finite()
            .then(|| crate::shared::formats::js_json::number(attention))?,
    );
    if let Some(decision) = decision {
        map.insert("decision".into(), decision);
    }
    map.insert("managed".into(), json!(true));
    map.insert("children".into(), json!(kids));
    let stopped = listed.is_some_and(|l| l["nativeState"] == "stopped");
    map.insert(
        "alive".into(),
        json!(!stopped && (window.is_some() || listed.is_some())),
    );
    map.insert("runningSeconds".into(), json!(running));
    for (from, to) in [("status", "agentStatus"), ("nativeState", "nativeState")] {
        if let Some(v) = listed.and_then(|l| l.get(from)) {
            map.insert(to.into(), v.clone());
        }
    }
    if let Some(line) = last_output {
        map.insert("lastOutput".into(), json!(line));
    }
    if conversation {
        map.insert("conversation".into(), json!(true));
    }
    if window.is_some_and(|w| w["held"] == true) {
        map.insert("held".into(), json!(true));
    }
    if let Some(activity) = activity {
        map.insert("activity".into(), activity);
    }
    if !subagents.is_empty() {
        map.insert("subagents".into(), Value::Array(subagents));
    }
    // supervisionOf: the model whose answer stands, its reply's ask, and pending while one is wanted.
    let mut shown = json!({"source": supervision});
    for (k, v) in reply
        .as_ref()
        .and_then(|r| r["ask"].as_object())
        .into_iter()
        .flatten()
    {
        shown[k] = v.clone();
    }
    if want.is_some() && reply.is_none() {
        shown["pending"] = json!(true);
    }
    map.insert("supervision".into(), shown);
    Some((row, saved))
}

#[allow(clippy::too_many_arguments)]
fn signals_for<'a>(
    found: &'a Value,
    agent: &'a str,
    window: Option<&Value>,
    event: Option<&'a Event>,
    tail: Option<&'a str>,
    dead: bool,
    ended: bool,
    now: &str,
    now_ms: i64,
    listed: Option<(&'static str, f64)>,
    moved_on: Option<super::codex::Reading>,
    placed: Option<(String, f64, String)>,
    priority: f64,
) -> Signals<'a> {
    Signals {
        now_ms,
        now: now.to_owned(),
        agent,
        background: found.get("background").is_some(),
        last: &found["lastState"],
        ended,
        event,
        window: Window {
            exists: window.is_some(),
            dead,
            dead_status: window.and_then(|w| w["deadStatus"].as_i64()),
            dead_signal: window.and_then(|w| w["deadSignal"].as_str().map(str::to_owned)),
        },
        // The screen speaks for state only from a live pane no hook speaks for.
        tail: tail.filter(|_| window.is_some() && !dead && event.is_none() && listed.is_none()),
        listed,
        moved_on,
        placed,
        priority,
    }
}

/// withLineCounts: a General or terminal session has none; an ended or resting one keeps its
/// cached count; any other is counted again when its checkout's state key changed (measure), the
/// new counts kept in the cache. A cache that does not read is removed and counts start again.
fn line_counts(
    call: &Call,
    root: &Path,
    registry: &[Value],
    config: bool,
    rows: Vec<Value>,
) -> Option<(Vec<Value>, Map<String, Value>)> {
    let file = root.join("sessions").join("line-counts.json");
    // readCache: a file that is not JSON, or not the schema's, is removed and read as empty.
    let text = match std::fs::read(&file) {
        Ok(bytes) => Some(String::from_utf8(bytes).ok()?),
        Err(_) if !file.exists() => None,
        Err(_) => return None,
    };
    let read = match text {
        None => None,
        Some(text) => crate::shared::formats::js_json::parse(&text)?,
    };
    let cache = match read {
        None => {
            if file.exists() {
                std::fs::remove_file(&file).ok()?;
            }
            Value::Object(Map::new())
        }
        Some(cache) => match crate::shared::formats::schema::check(&line_cache(), Some(&cache)) {
            Ok(Some(cache)) => cache,
            _ => {
                std::fs::remove_file(&file).ok()?;
                Value::Object(Map::new())
            }
        },
    };
    let mut fresh = Map::new();
    let mut out = Vec::new();
    for mut row in rows {
        if row["managed"] != true {
            out.push(row);
            continue;
        }
        let project = row["project"].as_str()?;
        if project == GENERAL || row["agent"] == "terminal" {
            out.push(row);
            continue;
        }
        let folder = row["cwd"].as_str().or(row["worktree"]["path"].as_str());
        // findProject: an unregistered project, or a config that does not load, counts none.
        if folder.is_none() && (!config || !registry.iter().any(|e| e["name"] == project)) {
            out.push(row);
            continue;
        }
        let kept = cache.get(row["id"].as_str()?);
        let resting = row["lastState"]["state"] != "working"
            && kept.is_some_and(|k| k["at"] == row["lastState"]["at"]);
        if row.get("endedAt").is_none() && !resting {
            let folder = match folder {
                Some(folder) => folder.to_owned(),
                None => registry.iter().find(|e| e["name"] == project)?["path"]
                    .as_str()?
                    .to_owned(),
            };
            // stateKey: a checkout git cannot read counts none, and one git was too slow for keeps its
            // last count.
            let args = ["rev-parse", "HEAD", "--git-path", "index"];
            let read = match crate::git::command::git(&folder, &args) {
                Some(Ok(read)) => read,
                Some(Err(())) => {
                    out.push(row);
                    continue;
                }
                None => {
                    if let Some(kept) = kept {
                        row["lines"] = json!({"added": kept["added"], "removed": kept["removed"]});
                    }
                    out.push(row);
                    continue;
                }
            };
            let mut lines = read.trim().split('\n');
            let head = lines.next().unwrap_or_default();
            if head.is_empty() {
                out.push(row);
                continue;
            }
            let index = Path::new(&folder).join(lines.next().unwrap_or_default());
            let mtime = std::fs::metadata(index)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0.0, |d| {
                    d.as_secs() as f64 * 1000.0 + f64::from(d.subsec_nanos()) / 1e6
                });
            let key = format!(
                "{head}:{}:{}",
                cli_help::js::number_to_string(mtime),
                row["lastState"]["at"].as_str()?
            );
            if kept.is_none_or(|k| k["key"] != key.as_str()) {
                if let Some(lines) = measure(call, registry, &row, project, &folder).flatten() {
                    let mut entry = json!({"key": key, "at": row["lastState"]["at"]});
                    entry["added"] = lines["added"].clone();
                    entry["removed"] = lines["removed"].clone();
                    fresh.insert(row["id"].as_str()?.to_owned(), entry);
                    row["lines"] = lines;
                }
                out.push(row);
                continue;
            }
        }
        if let Some(kept) = kept {
            row["lines"] = json!({"added": kept["added"], "removed": kept["removed"]});
        }
        out.push(row);
    }
    Some((out, fresh))
}

/// withLineCounts' changeJson of the counts just measured over the cache as it is then; a cache
/// that does not read, or a busy lock, keeps none, as core's catch does.
fn keep_line_counts(root: &Path, fresh: Map<String, Value>) {
    if fresh.is_empty() {
        return;
    }
    let file = root.join("sessions").join("line-counts.json");
    let _ = crate::shared::state::change_json_now::<(), ()>(&file, |current| {
        let mut next = match current {
            None => Map::new(),
            Some(current) => {
                match crate::shared::formats::schema::check(&line_cache(), Some(current)) {
                    Ok(Some(Value::Object(current))) => current,
                    _ => return crate::shared::state::Change::Fail(()),
                }
            }
        };
        next.extend(fresh);
        crate::shared::state::Change::Next(Value::Object(next), ())
    });
}

/// line-counts.ts `Cache`: each session's counts and the key and state time they were read at.
fn line_cache() -> crate::shared::formats::schema::S {
    let entry = crate::shared::formats::schema::obj(vec![
        ("key", crate::shared::formats::schema::text()),
        ("at", crate::shared::formats::schema::text()),
        (
            "added",
            crate::shared::formats::schema::num(f64::NEG_INFINITY, f64::INFINITY),
        ),
        (
            "removed",
            crate::shared::formats::schema::num(f64::NEG_INFINITY, f64::INFINITY),
        ),
    ]);
    crate::shared::formats::schema::record(entry)
}

/// line-counts.ts `measure`: the session's diff as `mesa diff` reads it (readSessionDiff)
/// counted; `Some(None)` where core throws, which leaves the row without counts.
fn measure(
    call: &Call,
    registry: &[Value],
    row: &Value,
    project: &str,
    folder: &str,
) -> Option<Option<Value>> {
    // readSessionDiff: from the top of the folder its agent works in.
    let top = match crate::git::command::git(folder, &["rev-parse", "--show-toplevel"]) {
        Some(Ok(out)) => crate::shared::formats::schema::js_trim(&out).to_owned(),
        _ => folder.to_owned(),
    };
    // sessionDiffBase: a worktree's recorded base while it is on its branch, else the default.
    let worktree = &row["worktree"];
    let mut base = None;
    if worktree.is_object() && worktree["path"].as_str() == Some(top.as_str()) {
        let Ok(on) = crate::git::command::current_branch(worktree["path"].as_str()?) else {
            return Some(None);
        };
        if on.as_deref() == worktree["branch"].as_str() {
            base = worktree["base"].as_str().map(str::to_owned);
        }
    }
    let Some(root) = registry.iter().find(|e| e["name"] == project) else {
        return Some(None);
    };
    let base = match base {
        Some(base) => Some(base),
        None => crate::worktrees::list::default_branch(call, project, root["path"].as_str()?)?,
    };
    // readBranchDiff: the checkout resolved, then a base that is there.
    let Ok(checkout) = crate::git::command::resolve_checkout(registry, project, Some(&top)) else {
        return Some(None);
    };
    let Some(base) = base.filter(|b| !b.is_empty()) else {
        return Some(None);
    };
    Some(match crate::git::branch_diff::read(&checkout, &base)? {
        Ok(diff) => Some(crate::git::command::diff_counts(&diff.patch)?),
        Err(_) => None,
    })
}

/// sessionBranch: the branch a Mesa session works on.
fn branch_of(row: &Value) -> Option<&str> {
    [
        &row["gitBranch"],
        &row["worktree"]["branch"],
        &row["pending"]["branch"],
    ]
    .into_iter()
    .filter_map(Value::as_str)
    .find(|b| !b.is_empty())
}

/// withPullRequests: each managed row on a branch with a pull request in its project's
/// repository gets the newest one. One `gh pr list` per stale project (kept 60 s), the branches a
/// list cut at gh's limit misses asked one by one (at most 5 a look); gh missing or logged out
/// lists none. The rows, and the cache to write; anything that fails gives the rows none.
fn pull_requests(
    root: &Path,
    registry: &[Value],
    rows: Vec<Value>,
    now_ms: i64,
) -> (Vec<Value>, Option<Value>) {
    // A pull request is never worth failing the board over.
    match with_pull_requests(root, registry, &rows, now_ms) {
        Some((pr_of, write)) => {
            let rows = rows
                .into_iter()
                .map(|mut row| {
                    if let Some(pr) = row["id"].as_str().and_then(|id| pr_of.get(id)) {
                        row["pr"] = pr.clone();
                    }
                    row
                })
                .collect();
            (rows, write)
        }
        None => (rows, None),
    }
}

/// How long a pull request cache entry is kept at all (pull-requests.ts KEEP_MS).
const KEEP_MS: i64 = 24 * 60 * 60_000;
/// At most this many branches are asked one by one per look (ASK_AT_ONCE).
const ASK_AT_ONCE: usize = 5;

/// `withPullRequests`' body: each session's pull request by id, and the cache to write.
fn with_pull_requests(
    root: &Path,
    registry: &[Value],
    rows: &[Value],
    now_ms: i64,
) -> Option<(HashMap<String, Value>, Option<Value>)> {
    let mut branches: Vec<(String, Branches)> = Vec::new();
    for row in rows.iter().filter(|r| r["managed"] == true) {
        let (Some(branch), Some(project)) = (
            branch_of(row),
            row["project"].as_str().filter(|p| *p != GENERAL),
        ) else {
            continue;
        };
        let at = match branches.iter().position(|(p, _)| p == project) {
            Some(at) => at,
            None => {
                branches.push((project.to_owned(), Vec::new()));
                branches.len() - 1
            }
        };
        let own = &mut branches[at].1;
        let id = row["id"].as_str().unwrap_or_default().to_owned();
        match own.iter_mut().find(|(b, _)| b == branch) {
            Some((_, ids)) => ids.push(id),
            None => own.push((branch.to_owned(), vec![id])),
        }
    }
    if branches.is_empty() {
        return Some((HashMap::new(), None));
    }
    let file = root.join("pr-branches.json");
    // readCache: a cache that does not read or validate is removed and read as none.
    let cached = crate::shared::state::read_json(&file)
        .and_then(|c| crate::shared::formats::schema::parse(&pr_cache(), c.as_ref())?)
        .and_then(|c| c.as_object().cloned());
    let mut known = match cached {
        Some(known) => known,
        None => {
            if file.exists() {
                let _ = std::fs::remove_file(&file);
            }
            Map::new()
        }
    };
    // `now - Date.parse(at)`: a date that does not parse is NaN, never stale and never kept.
    let age = |entry: &Value| ms(entry["at"].as_str()?).map(|t| now_ms - t);
    let names: HashSet<&str> = registry.iter().filter_map(|e| e["name"].as_str()).collect();
    // saveCache: projects no longer registered and entries a day old are dropped at each write.
    let prune = |known: &mut Map<String, Value>| {
        known.retain(|project, entry| {
            names.contains(project.as_str()) && age(entry).is_some_and(|a| a < KEEP_MS)
        });
    };
    let path_of = |project: &str| {
        registry
            .iter()
            .find(|e| e["name"] == project)
            .and_then(|e| e["path"].as_str())
            .map(str::to_owned)
    };
    // ghState, asked once a look and only once the look has gh work of its own.
    let mut ready: Option<bool> = None;
    let mut gh_ready = || {
        *ready.get_or_insert_with(|| {
            crate::shared::programs::cli_state::cli_state("gh", &["auth", "status"])
                .is_some_and(|s| s["state"] == "ready")
        })
    };
    let stale: Vec<String> = branches
        .iter()
        .map(|(p, _)| p.clone())
        .filter(|p| {
            known
                .get(p)
                .is_none_or(|e| age(e).is_some_and(|a| a >= FRESH_MS))
        })
        .collect();
    let mut write = false;
    if !stale.is_empty() {
        prune(&mut known);
        let at = crate::shared::state::iso(now_ms);
        // claimStale dates each entry now, keeping the rest of it, before gh is asked; each write
        // is in the schema's key order.
        for project in &stale {
            let mut entry = Map::new();
            entry.insert("at".into(), json!(at));
            entry.insert("pullRequests".into(), json!([]));
            if let Some(Value::Object(old)) = known.get(project) {
                for key in ["pullRequests", "limited", "asked"] {
                    if let Some(v) = old.get(key) {
                        entry.insert(key.into(), v.clone());
                    }
                }
            }
            known.insert(project.clone(), Value::Object(entry));
        }
        let ready = gh_ready();
        for project in &stale {
            let listed = match (ready, path_of(project)) {
                (true, Some(path)) => crate::git::pull_requests::list(&path).ok(),
                _ => None,
            };
            let entry = match listed {
                Some((prs, limited)) => {
                    let mut entry = json!({"at": at, "pullRequests": prs.iter().map(listed_of).collect::<Vec<_>>()});
                    if limited {
                        entry["limited"] = json!(true);
                    }
                    entry
                }
                // A list that failed (or no checkout to list in) keeps the last good one.
                None if ready => known
                    .get(project)
                    .cloned()
                    .unwrap_or_else(|| json!({"at": at, "pullRequests": []})),
                None => json!({"at": at, "pullRequests": []}),
            };
            known.insert(project.clone(), entry);
        }
        write = true;
    }
    // A list cut at gh's limit: the branches it misses, asked one by one (askMissed), each
    // claimed in its project's `asked` first.
    let asks: Vec<(String, String)> = branches
        .iter()
        .flat_map(|(project, by_branch)| {
            let entry = known.get(project).filter(|e| e.get("limited").is_some());
            let listed: Vec<&str> = entry
                .and_then(|e| e["pullRequests"].as_array())
                .into_iter()
                .flatten()
                .filter(|pr| pr["isCrossRepository"] != true)
                .filter_map(|pr| pr["headRefName"].as_str())
                .collect();
            let asked = entry.and_then(|e| e["asked"].as_array());
            by_branch
                .iter()
                .filter(|(b, _)| {
                    entry.is_some()
                        && !listed.contains(&b.as_str())
                        && !asked.is_some_and(|a| a.contains(&json!(b)))
                })
                .map(|(b, _)| (project.clone(), b.clone()))
                .collect::<Vec<_>>()
        })
        .take(ASK_AT_ONCE)
        .collect();
    if !asks.is_empty() {
        prune(&mut known);
        let mut claimed = Vec::new();
        for (project, branch) in asks {
            let Some(Value::Object(entry)) = known.get_mut(&project) else {
                continue;
            };
            let asked = entry.entry("asked").or_insert_with(|| json!([]));
            if asked.as_array().is_some_and(|a| a.contains(&json!(branch))) {
                continue;
            }
            if let Value::Array(asked) = asked {
                asked.push(json!(branch));
            }
            claimed.push((project, branch));
            write = true;
        }
        if !claimed.is_empty() && gh_ready() {
            for (project, branch) in claimed {
                let prs = path_of(&project)
                    .and_then(|path| crate::git::pull_requests::of_branch(&path, &branch).ok())
                    .unwrap_or_default();
                if let Some(list) = known
                    .get_mut(&project)
                    .and_then(|e| e["pullRequests"].as_array_mut())
                {
                    list.extend(prs.iter().map(listed_of));
                }
            }
        }
    }
    let mut pr_of: HashMap<String, Value> = HashMap::new();
    for (project, by_branch) in &branches {
        for pr in known
            .get(project)
            .and_then(|e| e["pullRequests"].as_array())
            .into_iter()
            .flatten()
        {
            if pr["isCrossRepository"] == true {
                continue;
            }
            let Some((_, ids)) = by_branch
                .iter()
                .find(|(b, _)| pr["headRefName"] == b.as_str())
            else {
                continue;
            };
            for id in ids {
                pr_of.entry(id.clone()).or_insert_with(
                    || json!({"number": pr["number"], "state": pr["state"], "url": pr["url"]}),
                );
            }
        }
    }
    Some((pr_of, write.then(|| Value::Object(known))))
}

/// `listedOf`: a pull request as the cache keeps it.
fn listed_of(pr: &Value) -> Value {
    json!({
        "number": pr["number"],
        "state": crate::git::pull_requests::card_state(pr),
        "url": pr["url"],
        "headRefName": pr["headRefName"],
        "isCrossRepository": pr["isCrossRepository"],
    })
}

/// A project's branches, each with the sessions on it, in the order rows name them.
type Branches = Vec<(String, Vec<String>)>;

/// The pull request cache's schema (pull-requests.ts `Cache`), its URLs read as `HttpsUrl`.
fn pr_cache() -> crate::shared::formats::schema::S {
    use crate::shared::formats::schema::*;
    let url = Matches(crate::prs::list::https_url);
    record(obj(vec![
        ("at", text()),
        (
            "pullRequests",
            list(obj(vec![
                ("number", num(f64::NEG_INFINITY, f64::INFINITY)),
                ("state", Enum(&["open", "draft", "merged", "closed"])),
                ("url", url),
                ("headRefName", text()),
                ("isCrossRepository", Bool),
            ])),
        ),
        ("limited", opt(Only(json!(true)))),
        ("asked", opt(list(text()))),
    ]))
}

/// Each child's newest report that says something, and the children asking a question.
pub(crate) type CrewReports = (Map<String, Value>, Vec<String>);

/// withCrewNews with no reports ledger: a coordinator's settled progress hidden, a child's task title.
/// reports/report-delivery.ts `latestReports(ctx, false)` and `askingChildren`: each child's newest
/// report as last written (an explicit one from before `latest` was kept still counts), and the
/// children with a question no one answered; `None` when the ledger does not read.
pub(crate) fn crew_reports(
    call: &Call,
) -> Option<Result<CrewReports, crate::cli::output::Failure>> {
    let file = crate::profile::context::path(call, "reports")?;
    let state = match crate::reports::ledger::read(Path::new(&file))? {
        Ok(Some(state)) => state,
        Ok(None) => return Some(Ok((Map::new(), Vec::new()))),
        Err(message) => {
            let failure = crate::cli::output::Failure::new("invalid_config", message);
            return Some(Err(failure));
        }
    };
    let mut latest = state["explicit"].as_object().cloned().unwrap_or_default();
    for (child, report) in state["latest"].as_object().into_iter().flatten() {
        latest.insert(child.clone(), report.clone());
    }
    let asking = crate::reports::ledger::open_questions(&state)
        .filter_map(|q| q["child"].as_str().map(str::to_owned))
        .collect();
    Some(Ok((latest, asking)))
}

fn crew_news(
    rows: Vec<Value>,
    tasks: &[Value],
    latest: &Map<String, Value>,
    asking: &[String],
) -> Vec<Value> {
    let first_line = |t: &str| {
        crate::shared::formats::schema::js_trim(t)
            .split('\n')
            .next()
            .unwrap_or_default()
            .trim_end_matches('\r')
            .to_owned()
    };
    let mut settled: Vec<(String, String)> = Vec::new();
    for task in tasks {
        let Some(coordinator) = task["coordinator"].as_str() else {
            continue;
        };
        let reported = task["worker"]
            .as_str()
            .filter(|w| !w.is_empty())
            .and_then(|w| latest.get(w)?["at"].as_str());
        let at = reported
            .filter(|s| !s.is_empty())
            .or(task["startedAt"].as_str().filter(|s| !s.is_empty()))
            .or(task["createdAt"].as_str())
            .unwrap_or_default()
            .to_owned();
        match settled.iter_mut().find(|(c, _)| c == coordinator) {
            Some((_, last)) => {
                if at > *last {
                    *last = at;
                }
            }
            None => settled.push((coordinator.to_owned(), at)),
        }
    }
    for task in tasks {
        if !["succeeded", "failed", "cancelled"]
            .contains(&task["state"].as_str().unwrap_or_default())
        {
            let coordinator = task["coordinator"].as_str().unwrap_or_default();
            settled.retain(|(c, _)| c != coordinator);
        }
    }
    rows.into_iter()
        .map(|mut row| {
            if row["managed"] != true {
                return row;
            }
            let id = row["id"].as_str().unwrap_or_default().to_owned();
            if let (Some(progress), Some((_, over))) = (
                row["progress"]["at"].as_str(),
                settled.iter().find(|(c, _)| *c == id),
            ) && !over.is_empty()
                && progress <= over.as_str()
                && let Some(map) = row.as_object_mut()
            {
                map.shift_remove("progress");
            }
            let reports = matches!(&row["parentNow"], Value::String(p) if !p.is_empty());
            if reports
                && let Some(task) = row["task"].as_str().filter(|t| !t.is_empty())
                && let Some(spec) = tasks
                    .iter()
                    .find(|t| t["id"] == task)
                    .and_then(|t| t["spec"].as_str())
            {
                let title = first_line(spec);
                if !title.is_empty() {
                    row["taskTitle"] = json!(title);
                }
            }
            if reports {
                if let Some(report) = latest
                    .get(&id)
                    .and_then(crate::sessions::board::crew::crew_report)
                {
                    row["report"] = report;
                }
                if asking.contains(&id) {
                    row["asking"] = json!(true);
                }
            }
            row
        })
        .collect()
}

/// sessionTree: children under their parent by their subtree's peak attention, each with its depth.
pub fn tree(rows: Vec<Value>) -> Vec<Value> {
    let ids: Vec<String> = rows
        .iter()
        .map(|r| r["id"].as_str().unwrap_or_default().to_owned())
        .collect();
    let parent_of = |r: &Value| {
        let p = r["parentNow"].as_str()?;
        (p != r["id"].as_str()? && ids.iter().any(|i| i == p)).then(|| p.to_owned())
    };
    let mut kids: HashMap<String, Vec<usize>> = HashMap::new();
    let mut tops = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        match parent_of(row) {
            Some(p) => kids.entry(p).or_default().push(i),
            None => tops.push(i),
        }
    }
    let mut peak: HashMap<usize, f64> = HashMap::new();
    fn peak_of(
        i: usize,
        rows: &[Value],
        ids: &[String],
        kids: &HashMap<String, Vec<usize>>,
        peak: &mut HashMap<usize, f64>,
    ) -> f64 {
        if let Some(known) = peak.get(&i) {
            return *known;
        }
        let own = rows[i]["attention"].as_f64().unwrap_or(0.0);
        peak.insert(i, own);
        let mut top = own;
        for &k in kids.get(&ids[i]).map(Vec::as_slice).unwrap_or_default() {
            top = top.max(peak_of(k, rows, ids, kids, peak));
        }
        peak.insert(i, top);
        top
    }
    let mut out = Vec::new();
    let mut placed = HashSet::new();
    #[allow(clippy::too_many_arguments)]
    fn place(
        i: usize,
        depth: usize,
        rows: &[Value],
        ids: &[String],
        kids: &HashMap<String, Vec<usize>>,
        peak: &mut HashMap<usize, f64>,
        placed: &mut HashSet<usize>,
        out: &mut Vec<Value>,
    ) {
        if !placed.insert(i) {
            return;
        }
        let mut row = rows[i].clone();
        row["depth"] = json!(depth);
        out.push(row);
        let mut group = kids.get(&ids[i]).cloned().unwrap_or_default();
        let peaks: Vec<f64> = group
            .iter()
            .map(|&k| peak_of(k, rows, ids, kids, peak))
            .collect();
        let mut order: Vec<usize> = (0..group.len()).collect();
        order.sort_by(|&a, &b| {
            peaks[b]
                .partial_cmp(&peaks[a])
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        group = order.into_iter().map(|o| group[o]).collect();
        for k in group {
            place(k, depth + 1, rows, ids, kids, peak, placed, out);
        }
    }
    let peaks: Vec<f64> = tops
        .iter()
        .map(|&t| peak_of(t, &rows, &ids, &kids, &mut peak))
        .collect();
    let mut order: Vec<usize> = (0..tops.len()).collect();
    order.sort_by(|&a, &b| {
        peaks[b]
            .partial_cmp(&peaks[a])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for o in order {
        place(
            tops[o],
            0,
            &rows,
            &ids,
            &kids,
            &mut peak,
            &mut placed,
            &mut out,
        );
    }
    for i in 0..rows.len() {
        place(i, 0, &rows, &ids, &kids, &mut peak, &mut placed, &mut out);
    }
    out
}

/// The CLI's text for the rows: one line each, its columns aligned.
pub fn text(rows: &[Value], archived: bool) -> Option<String> {
    let mut cells: Vec<Vec<String>> = Vec::new();
    for s in rows {
        let name = if s["managed"] == false {
            s["id"].as_str()?.to_owned()
        } else {
            crate::sessions::record::store::label(s.as_object()?)
        };
        let indent = "  ".repeat(s["depth"].as_u64().unwrap_or(0) as usize);
        // A foreign row's folder may be in no project.
        let project = s["project"].as_str().unwrap_or_default();
        let project_label = crate::sessions::record::store::project_label(project);
        let place = match branch_of(s) {
            Some(branch) => format!("{project_label} ({branch})"),
            None if !project.is_empty() => project_label.to_owned(),
            None => "-".into(),
        };
        let agent = s["agent"].as_str()?;
        let agent = if s["kind"] == "run" {
            format!("{agent} (run)")
        } else {
            agent.to_owned()
        };
        let state = s["lastState"]["state"].as_str()?;
        let state = if s["unread"] == true {
            format!("{state} (unread)")
        } else {
            state.to_owned()
        };
        let confidence = s["lastState"]["confidence"].as_f64()?;
        let context = match s["context"]["used"].as_f64() {
            Some(used) => format!("ctx {}%", js_round(used.clamp(0.0, 100.0))),
            None => "ctx -".into(),
        };
        let seconds = s["runningSeconds"].as_i64()?;
        let last = if s["managed"] != true {
            "not managed by mesa".to_owned()
        } else if archived && s["archivedAt"].is_string() {
            format!("archived {}", s["archivedAt"].as_str()?)
        } else if state == "queued" {
            format!("waiting on {}", s["after"].as_str().unwrap_or("undefined"))
        } else {
            s["lastOutput"].as_str().unwrap_or_default().to_owned()
        };
        cells.push(vec![
            format!("{indent}{name}"),
            place,
            agent,
            state,
            format!("{}%", js_round(confidence * 100.0)),
            crate::shared::formats::js_json::to_fixed(s["attention"].as_f64()?, 2),
            context,
            duration(seconds as f64),
            last,
        ]);
    }
    let rows: Vec<Vec<&str>> = cells
        .iter()
        .map(|c| c.iter().map(String::as_str).collect())
        .collect();
    Some(crate::cli::columns::columns(&rows).join("\n"))
}

/// Math.round: the nearest whole number, a half up.
fn js_round(x: f64) -> i64 {
    let f = x.floor();
    (if x - f >= 0.5 { f + 1.0 } else { f }) as i64
}

/// duration: `42s`, `5m03s`, `2h07m`.
pub(crate) fn duration(seconds: f64) -> String {
    use crate::shared::formats::js_json::number_text as t;
    let (h, m, s) = (
        (seconds / 3600.0).floor(),
        (seconds / 60.0).floor() % 60.0,
        seconds % 60.0,
    );
    let two = |n: f64| format!("{:0>2}", t(n));
    let truthy = |n: f64| n != 0.0 && !n.is_nan();
    if truthy(h) {
        format!("{}h{}m", t(h), two(m))
    } else if truthy(m) {
        format!("{}m{}s", t(m), two(s))
    } else {
        format!("{}s", t(s))
    }
}

/// A record value as an update leaves it (StoredRecordSchema): validated, its keys in shape order.
fn stored(value: &Value) -> Option<Value> {
    Some(Value::Object(crate::sessions::record::store::parse_record(
        value,
    )?))
}
