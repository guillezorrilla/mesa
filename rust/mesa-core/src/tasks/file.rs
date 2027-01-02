//! The profile's `tasks.json` as core's tasks/task-file.ts reads it: the TaskFile schema, and
//! the states a reader works out (withStates, withGates).

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::shared::formats::schema::{Enum, S, Time, def, int, list, obj, opt, parse, text};
use crate::tasks::{activity, criteria};

/// Why a task failed whose worker ended and said nothing.
const NO_REPORT: &str = "ended without a report";

/// `tasks retry` and `tasks cancel` (tasks/tasks.ts `retry`, `cancel`): task `id` changed under
/// the lock, the file settled first as its store reads; not_found for an id `file` lacks.
pub fn unknown(
    call: &crate::cli::dispatch::Call,
    file: &std::path::Path,
    id: &str,
) -> Option<std::process::ExitCode> {
    use crate::cli::output::Failure;
    use crate::shared::state::{Change, change_json};
    let retry = call.name == "tasks retry";
    let (_, checked) = super::verification::before_change(call, file);
    let changed = change_json::<Value, Failure>(file, |current| {
        let (tasks, gates) = match checked(current) {
            Ok(read) => read,
            Err(failure) => return Change::Fail(failure),
        };
        let Some(found) = tasks.iter().find(|t| t["id"] == id).cloned() else {
            return Change::Fail(Failure::new(
                "not_found",
                format!("no task {id}; see mesa tasks"),
            ));
        };
        let next = if retry {
            if found["state"] != "failed" && found["state"] != "cancelled" {
                return Change::Fail(state_error(&found, "retry", "failed or cancelled"));
            }
            if let Err(failure) = crate::bots::items::outcome::may_return(&found) {
                return Change::Fail(failure);
            }
            retried(found)
        } else {
            if !is_open(&found) {
                return Change::Fail(state_error(&found, "cancel", "pending or ready"));
            }
            let mut next = found;
            next["state"] = json!("cancelled");
            next
        };
        let tasks = with_states(
            tasks
                .into_iter()
                .map(|t| if t["id"] == id { next.clone() } else { t })
                .collect(),
        );
        let shown = with_gates(&tasks, &gates)
            .into_iter()
            .find(|t| t["id"] == id)
            .unwrap_or_default();
        Change::Next(next_file(tasks, gates), shown)
    })
    .unwrap_or_else(|| Err(crate::profile::fresh::unchanged(file)));
    Some(match changed {
        Ok(task) => {
            let text = format!(
                "{} {}",
                task["id"].as_str().unwrap_or_default(),
                task["state"].as_str().unwrap_or_default()
            );
            crate::cli::output::say_data(call.json, &task, &text)
        }
        Err(failure) => failure.answer(call.json),
    })
}

/// `task` waiting to be started again, its last attempt kept.
pub(crate) fn retried(task: Value) -> Value {
    let mut next = with_attempt(task);
    if let Some(task) = next.as_object_mut() {
        for key in ["worker", "reason", "startFailures", "startedAt"] {
            task.remove(key);
        }
    }
    if let Some(rows) = next.get_mut("criteria").and_then(Value::as_array_mut) {
        for row in rows {
            if let Some(fields) = row.as_object_mut() {
                fields.shift_remove("evidence");
            }
            row["status"] = json!("unchecked");
        }
    }
    crate::bots::items::outcome::forget(&mut next);
    next["state"] = json!("pending");
    next
}

/// The tasks the stopped `workers` left without a report, each back where it can be started again:
/// its worker and its id.
pub(crate) fn back_to_ready(
    call: &crate::cli::dispatch::Call,
    workers: &[&str],
) -> Result<Vec<(String, String)>, crate::cli::output::Failure> {
    use crate::shared::state::{Change, change_json};
    let file = std::path::PathBuf::from(crate::profile::context::path_of(call, "tasks"));
    if workers.is_empty() || !file.exists() {
        return Ok(Vec::new());
    }
    change_json(&file, |current| {
        let (tasks, gates) = match settled_file(call, &file, current) {
            Ok(read) => read,
            Err(failure) => return Change::Fail(failure),
        };
        let mut back = Vec::new();
        let tasks = tasks.into_iter().map(|task| {
            let text = |key: &str| task[key].as_str().unwrap_or_default().to_owned();
            let left = task["state"] == "failed" && task["reason"] == NO_REPORT;
            if !left || !workers.contains(&text("worker").as_str()) {
                return task;
            }
            back.push((text("worker"), text("id")));
            retried(task)
        });
        let tasks = with_states(tasks.collect());
        Change::Next(next_file(tasks, gates), back)
    })
    .unwrap_or_else(|| Err(crate::profile::fresh::unchanged(&file)))
}

/// tasks.ts `stateError`: a running task names its worker to stop; another, the states `verb`
/// takes.
fn state_error(task: &Value, verb: &str, wanted: &str) -> crate::cli::output::Failure {
    let s = |k: &str| task[k].as_str().unwrap_or_default().to_owned();
    let message = if task["state"] == "running" {
        let worker = task["worker"].as_str().unwrap_or("<worker>");
        format!(
            "task {} is running; stop its worker first: mesa stop {worker}",
            s("id")
        )
    } else {
        format!(
            "{verb} takes a {wanted} task; {} is {}",
            s("id"),
            s("state")
        )
    };
    crate::cli::output::Failure::new("usage", message)
}

/// A retried task's history: the attempt that ended (its worker, state, reason, start and the
/// retry's time) added to `attempts`; a start that never had a worker leaves none.
fn with_attempt(mut task: Value) -> Value {
    let Some(worker) = task.get("worker").cloned() else {
        return task;
    };
    // The schema's key order: worker, state, reason, startedAt, endedAt.
    let mut attempt = json!({"worker": worker, "state": task["state"]});
    for key in ["reason", "startedAt"] {
        if let Some(v) = task.get(key).filter(|v| v.is_string()) {
            attempt[key] = v.clone();
        }
    }
    attempt["endedAt"] = json!(crate::shared::state::now_iso());
    let mut attempts = task["attempts"].as_array().cloned().unwrap_or_default();
    attempts.push(attempt);
    task["attempts"] = Value::Array(attempts);
    task
}

/// START_GRACE_MS: how long a claim may wait for its worker to open.
const START_GRACE_MS: i64 = 30 * 60_000;
/// START_LIMIT: the failed starts in a row that fail a task.
const START_LIMIT: i64 = 3;

/// task-file.ts `settle` with task-store.ts `newsOf`: each running task settled by its worker (its
/// kept explicit report, else whether its record ended; a claim whose worker never opened within
/// the grace is a failed start), then the waiting ones' states worked out (withStates).
pub fn settle(
    call: &crate::cli::dispatch::Call,
    tasks: Vec<Value>,
) -> Result<Vec<Value>, crate::cli::output::Failure> {
    let sessions = std::path::PathBuf::from(crate::profile::context::path_of(call, "sessions"));
    let reports = std::path::PathBuf::from(crate::profile::context::path_of(call, "reports"));
    settle_at(tasks, &sessions, &reports, crate::shared::state::now_ms())
}

/// `settle` over the profile's `sessions` folder and `reports` ledger at `now`.
fn settle_at(
    tasks: Vec<Value>,
    sessions: &std::path::Path,
    reports: &std::path::Path,
    now: i64,
) -> Result<Vec<Value>, crate::cli::output::Failure> {
    use crate::cli::output::Failure;
    let mut ledger: Option<Value> = None;
    let mut inbox = None;
    let mut settled = Vec::new();
    for mut task in tasks {
        if task["state"] == "queued" {
            let worker = task["worker"].as_str().unwrap_or_default();
            // A delivery records its receipt before removing the message. Read in the
            // opposite order so even a cancellation before task creation is observable.
            use crate::sessions::input::queue;
            let held =
                inbox.get_or_insert_with(|| queue::all(&sessions.with_file_name(queue::TERMINAL)));
            let held = held
                .as_ref()
                .map_err(|why| Failure::internal(why.clone()))?;
            let record = crate::sessions::input::send::find(sessions, worker)
                .ok_or_else(|| crate::profile::fresh::unread(sessions))?;
            let sent = record
                .as_ref()
                .and_then(|r| r["events"].as_array())
                .and_then(|events| {
                    events
                        .iter()
                        .find(|e| e["type"] == "send" && e["task"] == task["id"])
                });
            if let Some(event) = sent {
                task["startedAt"] = event["at"].clone();
                task["state"] = json!("running");
                activity::note(
                    std::slice::from_mut(&mut task),
                    &[],
                    None,
                    event["at"].as_str().unwrap_or_default(),
                );
            } else if !held
                .iter()
                .any(|m| m["task"] == task["id"] && m["session"] == worker)
            {
                task["state"] = json!("cancelled");
            } else if record.is_none_or(|r| r.get("endedAt").is_some()) {
                task["state"] = json!("failed");
                task["reason"] = json!("worker ended before delivery");
            }
        }
        if task["state"] != "running" {
            settled.push(task);
            continue;
        }
        let Some(worker) = task["worker"].as_str().map(str::to_owned) else {
            // An item its bot works on itself (`mesa bots items set`): no start claimed it.
            if activity::is_item(&task) && task.get("startedAt").is_none() {
                settled.push(task);
                continue;
            }
            let since = task["startedAt"].as_str().or(task["createdAt"].as_str());
            // Date.parse of a time that does not read is NaN, never past the grace.
            let late = since
                .and_then(crate::shared::formats::schema::iso_ms)
                .is_some_and(|since| now - since > START_GRACE_MS);
            settled.push(if late {
                failed_start(&task, "its worker never opened")
            } else {
                task
            });
            continue;
        };
        // keptReport: the ledger's explicit report, read once.
        if ledger.is_none() {
            ledger = Some(match crate::reports::ledger::read(reports) {
                Some(Ok(state)) => state.unwrap_or_default(),
                Some(Err(message)) => return Err(Failure::new("invalid_config", message)),
                None => return Err(crate::profile::fresh::unread(reports)),
            });
        }
        let report = ledger
            .as_ref()
            .map_or(&Value::Null, |l| &l["explicit"][&worker]);
        if report["heldTask"] == task["id"] {
            settled.push(task);
            continue;
        }
        // A follow-up's worker reported before it was given the task: that report is the last one's.
        let report = if reported_before(report, &task)
            || (report.get("evidence").is_some() && report["task"] != task["id"])
        {
            &Value::Null
        } else {
            report
        };
        let mut next = task;
        criteria::apply(&mut next, report);
        // The task history and retry goals are visible beyond the private report recipient.
        let private = crate::sessions::record::privacy::protected(sessions, &worker);
        let message = if private {
            &json!("Private worker report")
        } else {
            &report["message"]
        };
        if !private {
            activity::heard(&mut next, ledger.as_ref().unwrap_or(&Value::Null));
        }
        if report["kind"] == "done" {
            next["state"] = json!("succeeded");
            activity::finished(&mut next, &report["at"], "succeeded", message);
        } else if report["kind"] == "failed" {
            next["state"] = json!("failed");
            next["reason"] = json!(message.as_str().unwrap_or_default());
            activity::finished(&mut next, &report["at"], "failed", message);
        } else if report.get("advisor").is_none() {
            let ended = match crate::sessions::record::store::find(sessions, &worker) {
                Some(Ok(Some(record))) => record
                    .get("endedAt")
                    .filter(|at| crate::shared::formats::js_json::truthy(at))
                    .cloned(),
                Some(Ok(None)) => Some(json!(crate::shared::state::iso(now))),
                _ => {
                    let file = sessions.join(format!("{worker}.json"));
                    return Err(crate::profile::fresh::unread(&file));
                }
            };
            if let Some(at) = ended {
                next["state"] = json!("failed");
                next["reason"] = json!(NO_REPORT);
                activity::finished(&mut next, &at, "failed", &json!(NO_REPORT));
            }
        }
        settled.push(next);
    }
    let mut settled = with_states(settled);
    activity::note(&mut settled, &[], None, &crate::shared::state::iso(now));
    Ok(settled)
}

/// The file a command writes: `tasks`, with what it did in the activity of each item, and `gates`.
pub(crate) fn next_file(mut tasks: Vec<Value>, gates: Vec<Value>) -> Value {
    let (by, now) = (activity::actor(), crate::shared::state::now_iso());
    activity::note(&mut tasks, &gates, Some(&by), &now);
    json!({"tasks": tasks, "gates": gates})
}

/// Whether `report` came before `task` started (a follow-up given to a worker that had reported).
fn reported_before(report: &Value, task: &Value) -> bool {
    let at = |v: &Value| v.as_str().and_then(crate::shared::formats::schema::iso_ms);
    matches!((at(&report["at"]), at(&task["startedAt"])), (Some(r), Some(s)) if r < s)
}

/// `failedStart`: one more failed start, the task back to waiting, or failed at START_LIMIT.
pub fn failed_start(t: &Value, why: &str) -> Value {
    let mut next = t.as_object().cloned().unwrap_or_default();
    next.shift_remove("startedAt");
    next.shift_remove("worker");
    let count = t["startFailures"].as_i64().unwrap_or(0) + 1;
    if count >= START_LIMIT {
        next.insert("state".into(), json!("failed"));
        next.insert(
            "reason".into(),
            json!(format!("start failed {count} times: {why}")),
        );
    } else {
        next.insert("state".into(), json!("pending"));
    }
    next.insert("startFailures".into(), json!(count));
    Value::Object(next)
}

pub fn is_open(t: &Value) -> bool {
    t["state"] == "pending" || t["state"] == "ready"
}

pub fn is_live(t: &Value) -> bool {
    is_open(t) || t["state"] == "running" || t["state"] == "queued"
}

/// Not `!is_live`: a task with an open gate reads `blocked`, which is neither.
pub(crate) fn is_closed(t: &Value) -> bool {
    matches!(
        t["state"].as_str(),
        Some("succeeded" | "failed" | "cancelled")
    )
}

/// `withStates`: a waiting task is ready when every dep before it succeeded, else pending.
pub fn with_states(tasks: Vec<Value>) -> Vec<Value> {
    let mut states: Vec<(Value, bool)> = Vec::new();
    tasks
        .into_iter()
        .map(|mut task| {
            if is_open(&task) {
                let deps = task["deps"].as_array().cloned().unwrap_or_default();
                let ready = deps.iter().all(|dep| {
                    states
                        .iter()
                        .rev()
                        .find(|(id, _)| id == dep)
                        .is_some_and(|(_, releases)| *releases)
                });
                task["state"] = json!(if ready { "ready" } else { "pending" });
            }
            states.push((task["id"].clone(), criteria::releases(&task)));
            task
        })
        .collect()
}

/// `withGates`: a live task with an open gate reads `blocked`.
pub fn with_gates(tasks: &[Value], gates: &[Value]) -> Vec<Value> {
    // The generic task views are profile-wide. Only the pin command authorizes an agent.
    let agent = crate::profile::context::agent().is_some();
    let gated: Vec<&Value> = gates
        .iter()
        .filter(|g| g.get("resolvedAt").is_none())
        .map(|g| &g["task"])
        .collect();
    tasks
        .iter()
        .map(|t| {
            let mut t = t.clone();
            if agent && let Some(fields) = t.as_object_mut() {
                fields.shift_remove("pins");
            }
            if gated.contains(&&t["id"]) && is_live(&t) {
                t["state"] = json!("blocked");
            }
            t
        })
        .collect()
}

/// The `TaskFile` schema in tasks/task-file.ts: the tasks and gates with their keys in the
/// schema's order, `[]` for a missing list; `None` for anything it would refuse.
pub fn valid(file: Option<&Value>) -> Option<(Vec<Value>, Vec<Value>)> {
    let Some(file) = file else {
        return Some((Vec::new(), Vec::new()));
    };
    let parsed = parse(&schema(), Some(file))??;
    let take = |key: &str| parsed[key].as_array().cloned().unwrap_or_default();
    Some((take("tasks"), take("gates")))
}

/// A task file's tasks and gates.
pub type TasksAndGates = (Vec<Value>, Vec<Value>);

/// `readJson(file, TaskFile)`: the tasks and gates, none with no file; core's invalid_config for
/// a file that is not JSON or not a task file (`None` for an issue the original words).
pub fn read(file: &std::path::Path) -> Option<Result<TasksAndGates, crate::cli::output::Failure>> {
    if !file.exists() {
        return Some(Ok((Vec::new(), Vec::new())));
    }
    let shown = file.to_str()?;
    let bytes = std::fs::read(file).ok()?;
    let Some(raw) = crate::shared::formats::js_json::parse(&String::from_utf8_lossy(&bytes))?
    else {
        let message = format!("{shown}: task graphs is not valid JSON");
        return Some(Err(crate::cli::output::Failure::new(
            "invalid_config",
            message,
        )));
    };
    Some(
        match crate::shared::formats::schema::check(&schema(), Some(&raw)) {
            Ok(parsed) => {
                let parsed = parsed?;
                let take = |key: &str| parsed[key].as_array().cloned().unwrap_or_default();
                Ok((take("tasks"), take("gates")))
            }
            Err(issues) => Err(crate::shared::formats::schema::invalid_config(
                shown, &issues,
            )),
        },
    )
}

/// The `TaskFile` schema.
fn schema() -> S {
    let states = &[
        "pending",
        "ready",
        "queued",
        "running",
        "blocked",
        "succeeded",
        "failed",
        "cancelled",
    ];
    let task = obj(vec![
        ("id", text()),
        ("spec", text()),
        ("graph", text()),
        ("deps", list(text())),
        ("criteria", opt(criteria::schema())),
        ("state", Enum(states)),
        ("coordinator", opt(text())),
        ("createdAt", Time),
        ("startedAt", opt(Time)),
        ("worker", opt(text())),
        ("reason", opt(text())),
        ("startFailures", opt(int(1.0, 9_007_199_254_740_991.0))),
        ("follows", opt(text())),
        (
            "attempts",
            opt(list(obj(vec![
                ("worker", text()),
                ("state", text()),
                ("reason", opt(text())),
                ("startedAt", opt(Time)),
                ("endedAt", Time),
            ]))),
        ),
        // A bot's item (bots/items/mod.rs): its number in the profile, what the person reads, what
        // happened (tasks/activity.rs) and how many of those entries the person has seen.
        ("number", opt(int(1.0, 9_007_199_254_740_991.0))),
        ("title", opt(text())),
        ("doneMeans", opt(text())),
        ("itemKind", opt(Enum(&["finding", "planned"]))),
        ("nextStep", opt(text())),
        (
            "links",
            opt(list(obj(vec![
                ("url", text()),
                ("kind", Enum(&["pull-request", "ticket", "link"])),
            ]))),
        ),
        // How a closed finding ended, and what fixes an open one (bots/items/outcome.rs, fix.rs).
        ("outcome", opt(Enum(crate::bots::items::outcome::NAMES))),
        ("fixes", opt(crate::bots::items::fix::schema())),
        // The id of the finding it repeats.
        ("duplicateOf", opt(text())),
        // When a check last saw an open finding, how many looks since did not, until when the person
        // put an item aside, and its last change no activity says (bots/items/recheck.rs, snooze.rs,
        // stale.rs).
        ("confirmed", opt(obj(vec![("at", Time), ("text", text())]))),
        (
            "unseen",
            opt(obj(vec![
                ("count", int(1.0, 9_007_199_254_740_991.0)),
                ("run", text()),
            ])),
        ),
        ("snoozedUntil", opt(Time)),
        ("snoozedAt", opt(Time)),
        ("changedAt", opt(Time)),
        // The person has it: none of its bot's sessions starts it (bots/items/hand.rs).
        ("assignee", opt(Enum(&["person"]))),
        ("activity", opt(activity::schema())),
        ("seen", opt(int(0.0, 9_007_199_254_740_991.0))),
        (
            "pins",
            opt(list(obj(vec![
                ("path", text()),
                ("project", text()),
                ("digest", text()),
            ]))),
        ),
    ]);
    let gate = obj(vec![
        ("id", text()),
        ("task", text()),
        ("question", text()),
        ("options", list(text())),
        ("recommend", opt(text())),
        ("by", opt(text())),
        ("at", Time),
        ("option", opt(text())),
        ("resolvedAt", opt(Time)),
    ]);
    obj(vec![
        ("tasks", def(list(task), json!([]))),
        ("gates", def(list(gate), json!([]))),
    ])
}

/// task-store.ts `change`'s read: the file `valid`, then settled (`settle`); what core's read
/// throws for a file that does not validate or news that does not read.
pub fn settled_file(
    call: &Call,
    file: &std::path::Path,
    current: Option<&Value>,
) -> Result<TasksAndGates, crate::cli::output::Failure> {
    let (tasks, gates) = valid(current).ok_or_else(|| crate::profile::fresh::unread(file))?;
    Ok((settle(call, tasks)?, gates))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settle_fails_a_worker_gone_and_a_claim_past_its_grace() {
        let dir = std::env::temp_dir().join(format!("mesa-settle-{}", std::process::id()));
        let at = |ms: i64| crate::shared::state::iso(ms);
        let now = 1_800_000_000_000;
        let tasks = vec![
            json!({"id": "t-a", "deps": [], "state": "running", "worker": "a1b2c3d4", "createdAt": at(now)}),
            json!({"id": "t-b", "deps": [], "state": "running", "createdAt": at(now - 31 * 60_000)}),
            json!({"id": "t-c", "deps": [], "state": "running", "createdAt": at(now)}),
            json!({"id": "t-d", "deps": [], "state": "running", "worker": "d1b2c3d4", "createdAt": at(now)}),
        ];
        // Its done report waits for an advisor, so its end is no failure.
        let waits = json!({"id": "r", "parent": "p", "child": "d1b2c3d4", "childName": "d",
            "kind": "blocked", "at": at(now), "advisor": "s1"});
        std::fs::create_dir_all(&dir).expect("a folder");
        let ledger = json!({"explicit": {"d1b2c3d4": waits}}).to_string();
        std::fs::write(dir.join("reports.json"), ledger).expect("a ledger");
        let settled = settle_at(tasks, &dir.join("sessions"), &dir.join("reports.json"), now)
            .unwrap_or_default();
        let states: Vec<&Value> = settled.iter().map(|t| &t["state"]).collect();
        assert_eq!(
            states,
            [
                &json!("failed"),
                &json!("ready"),
                &json!("running"),
                &json!("running")
            ]
        );
        assert_eq!(settled[0]["reason"], "ended without a report");
        assert_eq!(settled[1]["startFailures"], 1);
    }

    #[test]
    fn a_follow_up_is_settled_only_by_a_report_after_it_started() {
        let task = json!({"startedAt": "2026-12-15T10:00:00.000Z"});
        assert!(reported_before(
            &json!({"at": "2026-12-15T09:59:00.000Z"}),
            &task
        ));
        assert!(!reported_before(
            &json!({"at": "2026-12-15T10:01:00.000Z"}),
            &task
        ));
        assert!(!reported_before(&Value::Null, &task));
    }

    #[test]
    fn a_retry_keeps_the_attempt_that_ended() {
        let failed = json!({"id": "t", "state": "failed", "worker": "a1b2c3d4", "reason": "tests red",
            "startedAt": "2026-12-15T10:00:00.000Z"});
        let kept = with_attempt(failed);
        let attempt = &kept["attempts"][0];
        assert_eq!(
            (attempt["worker"].as_str(), attempt["state"].as_str()),
            (Some("a1b2c3d4"), Some("failed"))
        );
        assert_eq!(attempt["reason"], "tests red");
        assert!(attempt["endedAt"].is_string());
        assert!(
            with_attempt(json!({"state": "failed"}))
                .get("attempts")
                .is_none()
        );
    }
}
