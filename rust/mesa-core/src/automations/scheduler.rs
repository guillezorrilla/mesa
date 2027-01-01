//! `mesa automations status|install|uninstall` as core's automations/service.ts runs them: the
//! run ledger (automations/state.ts) with no runs, and the profile's scheduler service
//! (automations/launchd.ts over shared/launch_agent/); the tick reads it too (`run_ledger`).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, add_warning, say_data};
use crate::shared::formats::schema::*;
use crate::shared::launch_agent::{Agent, Threw};

/// `StateSchema`'s keys, in the order its parse writes them.
const KEYS: [&str; 9] = [
    "installed",
    "stopping",
    "operation",
    "observations",
    "observedAt",
    "forges",
    "trackers",
    "worker",
    "runs",
];

/// `{token, pid}`, as the schema's operation and worker read.
fn holder(v: &Value) -> bool {
    v.as_object().is_some_and(|m| {
        m.len() == 2
            && m.get("token").is_some_and(Value::is_string)
            && m.get("pid").and_then(Value::as_u64).is_some_and(|p| p > 0)
    })
}

/// `z.iso.datetime()`: UTC, seconds, optional fraction.
fn iso(v: &Value) -> bool {
    v.as_str().is_some_and(|s| {
        let b = s.as_bytes();
        let digits =
            |r: std::ops::Range<usize>| b.get(r).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
        b.len() >= 20
            && digits(0..4)
            && b[4] == b'-'
            && digits(5..7)
            && b[7] == b'-'
            && digits(8..10)
            && b[10] == b'T'
            && digits(11..13)
            && b[13] == b':'
            && digits(14..16)
            && b[16] == b':'
            && digits(17..19)
            && (b.len() == 20 && b[19] == b'Z'
                || b[19] == b'.'
                    && b.len() > 21
                    && digits(20..b.len() - 1)
                    && b[b.len() - 1] == b'Z')
    })
}

/// RunSchema's keys, in the order its parse writes them.
const RUN_KEYS: [&str; 10] = [
    "id",
    "rule",
    "trigger",
    "status",
    "approved",
    "via",
    "startedAt",
    "endedAt",
    "result",
    "reason",
];

/// automations/state.ts RunSchema; `result` (a record of anything) is checked apart.
fn run_schema() -> S {
    obj(vec![
        ("id", Matches(crate::receipts::store::ulid)),
        ("rule", crate::automations::rules::rule_schema()),
        (
            "trigger",
            // TriggerSchema; its `decision` (a state rule's) is checked apart.
            obj(vec![
                (
                    "kind",
                    Enum(&[
                        "cron", "file", "state", "pr", "ticket", "asked", "once", "manual",
                    ]),
                ),
                ("at", Time),
                ("session", opt(text())),
                ("previous", opt(text())),
                ("value", text()),
                ("confidence", opt(num(0.0, 1.0))),
                ("source", opt(text())),
                ("pr", opt(int(1.0, 9_007_199_254_740_991.0))),
                ("event", opt(Enum(crate::automations::rules::PR_EVENTS))),
                ("url", opt(text())),
                // A pr event's pull request, branch, check, review state and author.
                ("prUrl", opt(text())),
                ("branch", opt(text())),
                // What it merged into, the tags of a release, and which look at it this is (`again`).
                ("into", opt(text())),
                ("tag", opt(text())),
                ("look", opt(text())),
                ("check", opt(text())),
                ("state", opt(text())),
                ("author", opt(text())),
                ("trusted", opt(Bool)),
                ("excerpt", opt(text())),
                ("view", opt(text())),
                // An ask's ticket, its author's login, and whether they may not ask (bots/asks).
                ("ticket", opt(text())),
                ("login", opt(text())),
                ("refused", opt(Bool)),
                // When it was written, and since when asks there are held (bots/asks/brake.rs).
                ("said", opt(Time)),
                ("held", opt(Time)),
            ]),
        ),
        (
            "status",
            Enum(&[
                "pending",
                "queued",
                "running",
                "done",
                "failed",
                "cancelled",
                // A bot's Heartbeat or check-in that was not its time (bots/goals/wake.rs).
                "skipped",
            ]),
        ),
        ("approved", def(Bool, json!(false))),
        ("via", opt(Enum(&["phone", "cli"]))),
        ("startedAt", opt(Time)),
        ("endedAt", opt(Time)),
        ("reason", opt(text())),
    ])
}

/// decisions/types.ts DecisionSchema in outline: a Faro call kept whole, its questions, answers,
/// backend, time and latency.
fn kept_decision(d: &Value) -> bool {
    let list = |k: &str| {
        d[k].as_array()
            .is_some_and(|a| a.iter().all(Value::is_object))
    };
    list("questions")
        && d["questions"].as_array().is_some_and(|q| !q.is_empty())
        && list("answers")
        && d["backend"].is_string()
        && iso(&d["at"])
        && d["latencyMs"].as_f64().is_some_and(|l| l >= 0.0)
}

/// The runs as RunSchema parses them, each in its order; the file's invalid_config for one that
/// does not parse.
fn runs(file: &Path, list: &Value) -> Result<Value, crate::cli::output::Failure> {
    let shown = file.display().to_string();
    let invalid = |issues: &[Issue]| crate::shared::formats::schema::invalid_config(&shown, issues);
    // An empty list reads as zod's `Invalid input` at the root.
    let refused = || invalid(&[]);
    let mut out = Vec::new();
    for run in list.as_array().ok_or_else(refused)? {
        let mut run = run.as_object().ok_or_else(refused)?.clone();
        let result = run.shift_remove("result");
        if result.as_ref().is_some_and(|r| !r.is_object()) {
            return Err(refused());
        }
        let decision = run
            .get_mut("trigger")
            .and_then(Value::as_object_mut)
            .and_then(|t| t.shift_remove("decision"));
        if decision.as_ref().is_some_and(|d| !kept_decision(d)) {
            return Err(refused());
        }
        let parsed = check(&run_schema(), Some(&Value::Object(run))).map_err(|i| invalid(&i))?;
        let Some(Value::Object(mut parsed)) = parsed else {
            return Err(refused());
        };
        if let Some(result) = result {
            parsed.insert("result".into(), result);
        }
        if let (Some(decision), Some(trigger)) = (decision, parsed["trigger"].as_object_mut()) {
            trigger.insert("decision".into(), decision);
        }
        out.push(Value::Object(
            RUN_KEYS
                .iter()
                .filter_map(|k| Some((k.to_string(), parsed.get(*k)?.clone())))
                .collect(),
        ));
    }
    Ok(Value::Array(out))
}

/// The ledger as `readYaml` parses it (automations/state.ts `read`), in the schema's order, or
/// readFileSync's error or the file's invalid_config.
pub fn ledger(file: &Path) -> Result<Map<String, Value>, crate::cli::output::Failure> {
    if !file.exists() {
        return Ok(default());
    }
    let text = crate::shared::state::read_text(file)?;
    let read = crate::shared::formats::yaml::read(file, &text)?;
    let shown = file.display().to_string();
    let refused = || crate::shared::formats::schema::invalid_config(&shown, &[]);
    let read = read.as_object().ok_or_else(refused)?;
    let fine =
        |k: &str, check: fn(&Value) -> bool, required: bool| read.get(k).map_or(!required, check);
    let observations = |v: &Value| {
        v.as_object()
            .is_some_and(|m| m.values().all(Value::is_string))
    };
    let shaped = read.keys().all(|k| KEYS.contains(&k.as_str()))
        && fine("installed", Value::is_boolean, true)
        && fine("stopping", Value::is_boolean, false)
        && fine("operation", holder, false)
        && fine("observations", observations, true)
        && fine("observedAt", iso, false)
        && fine("forges", Value::is_object, false)
        && fine("trackers", Value::is_object, false)
        && fine("worker", holder, false)
        && fine("runs", Value::is_array, true);
    if !shaped {
        return Err(refused());
    }
    let mut out: Map<String, Value> = KEYS
        .iter()
        .filter_map(|k| Some((k.to_string(), read.get(*k)?.clone())))
        .collect();
    out.insert("runs".into(), runs(file, &out["runs"])?);
    Ok(out)
}

/// As `ledger`, `None` for one that does not read.
pub fn run_ledger(file: &Path) -> Option<Map<String, Value>> {
    ledger(file).ok()
}

/// `readYaml(file, StateSchema)`'s refusal of a ledger `read` does not take: core's
/// invalid_config naming the file and the first key at fault. shortcut: a fault inside a run or a
/// value is named by its key, with zod's general words.
pub fn refusal(file: &Path) -> crate::cli::output::Failure {
    let shown = file.display();
    let parsed = std::fs::read(file)
        .ok()
        .and_then(|raw| String::from_utf8(raw).ok())
        .and_then(|text| crate::shared::formats::yaml::parse(&text));
    let message = match &parsed {
        None => format!("{shown}: not valid YAML"),
        Some(Value::Object(read)) => match read.keys().find(|k| !KEYS.contains(&k.as_str())) {
            Some(key) => format!("{shown}: {key}: Unrecognized key: \"{key}\""),
            None => {
                let key = ["installed", "observations", "runs"]
                    .into_iter()
                    .find(|k| !read.contains_key(*k))
                    .unwrap_or("runs");
                format!("{shown}: {key}: Invalid input")
            }
        },
        Some(other) => {
            let kind = match other {
                Value::Array(_) => "array",
                Value::Null => "null",
                Value::String(_) => "string",
                Value::Number(_) => "number",
                _ => "boolean",
            };
            format!("{shown}: (root): Invalid input: expected object, received {kind}")
        }
    };
    crate::cli::output::Failure::new("invalid_config", message)
}

/// `state.read().installed`, runs and all; a ledger it does not take is `refusal`.
pub fn installed(call: &Call) -> Result<bool, crate::cli::output::Failure> {
    let file = PathBuf::from(crate::profile::context::path_of(call, "automationState"));
    match run_ledger(&file) {
        Some(ledger) => Ok(ledger["installed"] == true),
        None => Err(refusal(&file)),
    }
}

/// What a command that made a bot or turned a rule `on` adds while the scheduler is not installed:
/// what it is for and what to run. None once it is, or when its ledger does not read.
pub fn missing(call: &Call, on: bool) -> Option<String> {
    if installed(call).ok()? {
        return None;
    }
    if on {
        return Some("nothing runs until the scheduler is on: mesa automations install".into());
    }
    let here = match crate::shared::system::linux() {
        true => "machine",
        false => "Mac",
    };
    Some(format!(
        "to work by itself (Heartbeat, check-ins, automations, asks from tickets and pull requests) it needs the scheduler, a background job on this {here}: mesa automations install. Its chat works without it."
    ))
}

fn default() -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("installed".into(), json!(false));
    m.insert("observations".into(), json!({}));
    m.insert("runs".into(), json!([]));
    m
}

/// `status`: the ledger, then the system's look at the service.
fn status(ledger: &Map<String, Value>, agent: &Agent) -> Result<Value, Threw> {
    let found = agent.status()?;
    let mut data = ledger.clone();
    let look = agent
        .look(&found)
        .ok_or_else(|| Threw("internal", String::new()))?;
    for (k, v) in look.as_object().into_iter().flatten() {
        data.insert(k.clone(), v.clone());
    }
    Ok(Value::Object(data))
}

/// The ledger written as `changeYaml` writes it: the schema's order, its runs' too, 0600.
pub fn save(file: &Path, ledger: &Map<String, Value>) -> Option<()> {
    saved(file, ledger).ok()
}

/// `save`, or what parseWith or writeFileAtomic throws.
pub(super) fn saved(
    file: &Path,
    ledger: &Map<String, Value>,
) -> Result<(), crate::cli::output::Failure> {
    let mut ordered: Map<String, Value> = KEYS
        .iter()
        .filter_map(|k| Some((k.to_string(), ledger.get(*k)?.clone())))
        .collect();
    let listed = ordered.get("runs").cloned().unwrap_or_default();
    ordered.insert("runs".into(), runs(file, &listed)?);
    let text = crate::shared::formats::yaml::write(&Value::Object(ordered), None);
    crate::shared::state::written(file, text.as_bytes(), 0o600)
}

/// `state.update`: the ledger changed under its lock (withFileLock), or core's error.
pub(super) fn update<R>(
    file: &Path,
    change: impl FnOnce(&mut Map<String, Value>) -> R,
) -> Result<R, crate::cli::output::Failure> {
    under_lock(file, || {
        let mut ledger = ledger(file)?;
        let out = change(&mut ledger);
        saved(file, &ledger)?;
        Ok(out)
    })?
}

/// As `update`, over a ledger with runs; `None` when it fails.
pub fn update_runs<R>(file: &Path, change: impl FnOnce(&mut Map<String, Value>) -> R) -> Option<R> {
    update(file, change).ok()
}

/// lock-file.ts `withFileLock`: `f` under `<file>.lock`, waited for as core waits, else its
/// `lockedBy`.
fn under_lock<R>(file: &Path, f: impl FnOnce() -> R) -> Result<R, crate::cli::output::Failure> {
    let lock = PathBuf::from(format!("{}.lock", file.display()));
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    match crate::shared::state::waited(&lock, 400, 5, f) {
        Some(Ok(done)) => Ok(done),
        Some(Err(())) => Err(crate::shared::state::locked_by(&name, &lock, &name)),
        None => {
            let message = format!("EACCES: permission denied, open '{}'", lock.display());
            Err(crate::cli::output::Failure::internal(message))
        }
    }
}

fn locked(message: &str) -> Failure {
    Failure::new("locked", message)
}

pub(super) fn operating(ledger: &Map<String, Value>) -> bool {
    ledger
        .get("operation")
        .and_then(|op| op["pid"].as_f64())
        .is_some_and(crate::shared::process::alive)
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let file = PathBuf::from(crate::profile::context::path_of(call, "automationState"));
    let agent = Agent::scheduler(call)?;
    if call.name == "automations status" {
        let data = ledger(&file).and_then(|ledger| status(&ledger, &agent).map_err(Failure::from));
        return Some(match data {
            Ok(data) => {
                let text = crate::shared::formats::yaml::write(&data, None);
                say_data(json, &data, text.trim_end())
            }
            Err(failure) => failure.answer(json),
        });
    }
    if let Some(code) = crate::shared::locked::no_folder(json, &file)? {
        return Some(code);
    }
    let install = call.name == "automations install";
    if !install && let Err(failure) = crate::audit::sending::sink::may_stop(call) {
        return Some(failure.answer(json));
    }
    // ctx.open(), read before the mark; its refusal is printed once the mark is gone.
    let config = crate::profile::config::read(&PathBuf::from(crate::profile::context::path_of(
        call, "config",
    )));
    let me = crate::shared::self_path::me()?;
    // `lifecycle`: the operation is marked under the lock, the action runs, the mark goes.
    // INFALLIBLE: a ULID only needs /dev/urandom.
    let token = crate::receipts::write::ulid(crate::shared::state::now_ms()).expect("a ULID");
    let pid = std::process::id();
    let marked = update(&file, |before| {
        if operating(before) {
            return Err(locked(
                "another scheduler install or uninstall is still running",
            ));
        }
        before.insert("operation".into(), json!({"token": token, "pid": pid}));
        Ok(())
    });
    if let Err(failure) = marked.and_then(|marked| marked) {
        return Some(failure.answer(json));
    }
    let flag = |m: &Map<String, Value>, k: &str| m.get(k) == Some(&json!(true));
    let action = || -> Option<Result<Value, Failure>> {
        match &config {
            Err(failure) => return Some(Err(failure.clone())),
            Ok(None) => {
                let message = crate::profile::config::not_found(&PathBuf::from(
                    crate::profile::context::path_of(call, "config"),
                ));
                return Some(Err(Failure::new("not_found", message)));
            }
            Ok(Some(_)) => {}
        }
        let now = match ledger(&file) {
            Ok(now) => now,
            Err(failure) => return Some(Err(failure)),
        };
        if !install {
            if !flag(&now, "installed") && !flag(&now, "stopping") {
                return Some(status(&now, &agent).map_err(Failure::from));
            }
            let stopping = update(&file, |s| {
                s.insert("installed".into(), json!(false));
                s.insert("stopping".into(), json!(true));
            });
            if let Err(failure) = stopping {
                return Some(Err(failure));
            }
            if let Err(threw) = agent.uninstall() {
                return Some(Err(threw.into()));
            }
            for _ in 0..50 {
                let s = match ledger(&file) {
                    Ok(s) => s,
                    Err(failure) => return Some(Err(failure)),
                };
                let worker = s.get("worker").and_then(|w| w["pid"].as_f64());
                if worker.is_none_or(|pid| !crate::shared::process::alive(pid)) {
                    let after = update(&file, |next| {
                        next.shift_remove("worker");
                        next.shift_remove("stopping");
                        next.clone()
                    });
                    return Some(
                        after.and_then(|after| status(&after, &agent).map_err(Failure::from)),
                    );
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            return Some(Err(locked(
                "scheduler unloaded, but an owned tick is still stopping; retry uninstall after it exits",
            )));
        }
        if flag(&now, "stopping") {
            return Some(Err(locked("finish uninstalling before reinstalling")));
        }
        if flag(&now, "installed") {
            let existing = match status(&now, &agent) {
                Ok(existing) => existing,
                Err(threw) => return Some(Err(threw.into())),
            };
            if existing["loaded"] != true {
                return Some(Err(locked(
                    "scheduler is marked installed but is not loaded; run automations uninstall, then install again",
                )));
            }
            return Some(Ok(existing));
        }
        if agent.exists() {
            return Some(Err(Failure::new(
                "usage",
                "scheduler plist already exists and is not owned by this profile",
            )));
        }
        // A dead manual worker must not prevent installation. The first tick
        // recovers its running action exactly as it does an interrupted tick.
        if super::tick::busy(&now) {
            return Some(Err(locked(
                "uninstall the existing scheduler before reinstalling",
            )));
        }
        let started = update(&file, |s| {
            if flag(s, "installed") || flag(s, "stopping") {
                return Err(locked("scheduler installation is already in progress"));
            }
            s.insert("installed".into(), json!(true));
            Ok(())
        });
        if let Err(failure) = started.and_then(|started| started) {
            return Some(Err(failure));
        }
        if let Err(threw) = agent.install(Some(&me))? {
            let undone = update(&file, |s| {
                s.insert("installed".into(), json!(false));
            });
            return Some(Err(undone.err().unwrap_or_else(|| threw.into())));
        }
        Some(ledger(&file).and_then(|now| status(&now, &agent).map_err(Failure::from)))
    };
    let outcome = action();
    // The mark goes whatever the action did.
    let unmarked = update(&file, |s| {
        if s.get("operation").is_some_and(|op| op["token"] == token) {
            s.shift_remove("operation");
        }
    });
    if let Err(failure) = unmarked {
        return Some(failure.answer(json));
    }
    Some(match outcome? {
        Err(failure) => failure.answer(json),
        Ok(data) => {
            let text = if install {
                "Scheduler installed."
            } else {
                "Scheduler uninstalled."
            };
            let (mut data, mut text) = (data, text.to_owned());
            if install {
                add_warning(
                    &mut data,
                    &mut text,
                    crate::shared::launch_agent::unattended(),
                );
            }
            say_data(json, &data, &text)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_a_ledger_in_cores_words() {
        let dir = std::env::temp_dir().join(format!("scheduler-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("automation-state.yaml");
        let said = |text: &str| {
            std::fs::write(&file, text).unwrap();
            assert!(run_ledger(&file).is_none());
            let f = refusal(&file);
            assert_eq!(f.code, "invalid_config");
            f.message.replacen(&file.display().to_string(), "F", 1)
        };
        assert_eq!(
            said("- 1\n"),
            "F: (root): Invalid input: expected object, received array"
        );
        assert_eq!(
            said("installed: true\nodd: 1\nobservations: {}\nruns: []\n"),
            "F: odd: Unrecognized key: \"odd\""
        );
        assert_eq!(
            said("installed: true\nruns: []\n"),
            "F: observations: Invalid input"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
