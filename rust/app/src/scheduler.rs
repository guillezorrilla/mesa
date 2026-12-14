//! `mesa automations status|install|uninstall` as core's automations/service.ts runs them: the
//! run ledger (automations/state.ts) with no runs, and the profile's scheduler LaunchAgent
//! (automations/launchd.ts over launch_agent.rs). Status, install and uninstall leave a ledger with
//! runs to the original; the tick reads it (`run_ledger`).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::launch_agent::{Agent, Threw};
use crate::output::{fail, say_data, usage_error};
use crate::schema::*;

/// `StateSchema`'s keys, in the order its parse writes them.
const KEYS: [&str; 7] = [
    "installed",
    "stopping",
    "operation",
    "observations",
    "observedAt",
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
const RUN_KEYS: [&str; 9] = [
    "id",
    "rule",
    "trigger",
    "status",
    "approved",
    "startedAt",
    "endedAt",
    "result",
    "reason",
];

/// automations/state.ts RunSchema; `result` (a record of anything) is checked apart.
fn run_schema() -> S {
    obj(vec![
        ("id", Matches(crate::receipts::ulid)),
        ("rule", crate::automation_rules::rule_schema()),
        (
            "trigger",
            // TriggerSchema; its `decision` (a state rule's) is checked apart.
            obj(vec![
                ("kind", Enum(&["cron", "file", "state"])),
                ("at", Time),
                ("session", opt(text())),
                ("previous", opt(text())),
                ("value", text()),
                ("confidence", opt(num(0.0, 1.0))),
                ("source", opt(text())),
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
            ]),
        ),
        ("approved", def(Bool, json!(false))),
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

/// The runs as RunSchema parses them, each in its order; `None` for one only the original judges.
fn runs(list: &Value) -> Option<Value> {
    let mut out = Vec::new();
    for run in list.as_array()? {
        let mut run = run.as_object()?.clone();
        let result = run.shift_remove("result");
        if result.as_ref().is_some_and(|r| !r.is_object()) {
            return None;
        }
        let decision = run
            .get_mut("trigger")
            .and_then(Value::as_object_mut)
            .and_then(|t| t.shift_remove("decision"));
        if decision.as_ref().is_some_and(|d| !kept_decision(d)) {
            return None;
        }
        let mut parsed = parse(&run_schema(), Some(&Value::Object(run)))??;
        let parsed = parsed.as_object_mut()?;
        if let Some(result) = result {
            parsed.insert("result".into(), result);
        }
        if let Some(decision) = decision {
            parsed["trigger"]
                .as_object_mut()?
                .insert("decision".into(), decision);
        }
        out.push(Value::Object(
            RUN_KEYS
                .iter()
                .filter_map(|k| Some((k.to_string(), parsed.get(*k)?.clone())))
                .collect(),
        ));
    }
    Some(Value::Array(out))
}

/// The ledger as `readYaml` parses it, in the schema's order, or its invalid_config for text
/// that is not YAML; `None` when it holds runs or a shape only the original judges.
pub fn ledger(file: &Path) -> Option<Result<Map<String, Value>, crate::output::Failure>> {
    read(file, false)
}

/// As `ledger`, its runs read too.
pub fn run_ledger(file: &Path) -> Option<Map<String, Value>> {
    read(file, true)?.ok()
}

fn read(
    file: &Path,
    with_runs: bool,
) -> Option<Result<Map<String, Value>, crate::output::Failure>> {
    if !file.exists() {
        return Some(Ok(default()));
    }
    let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
    let read = match crate::yaml::read(file, &text)? {
        Ok(read) => read,
        Err(failure) => return Some(Err(failure)),
    };
    let read = read.as_object()?;
    read.keys()
        .all(|k| KEYS.contains(&k.as_str()))
        .then_some(())?;
    let fine =
        |k: &str, check: fn(&Value) -> bool, required: bool| read.get(k).map_or(!required, check);
    let observations = |v: &Value| {
        v.as_object()
            .is_some_and(|m| m.values().all(Value::is_string))
    };
    let empty = |v: &Value| v.as_array().is_some_and(Vec::is_empty);
    let list: fn(&Value) -> bool = if with_runs { Value::is_array } else { empty };
    (fine("installed", Value::is_boolean, true)
        && fine("stopping", Value::is_boolean, false)
        && fine("operation", holder, false)
        && fine("observations", observations, true)
        && fine("observedAt", iso, false)
        && fine("worker", holder, false)
        && fine("runs", list, true))
    .then_some(())?;
    let mut out: Map<String, Value> = KEYS
        .iter()
        .filter_map(|k| Some((k.to_string(), read.get(*k)?.clone())))
        .collect();
    out.insert("runs".into(), runs(&out["runs"])?);
    Some(Ok(out))
}

/// `readYaml(file, StateSchema)`'s refusal of a ledger `read` does not take: core's
/// invalid_config naming the file and the first key at fault. shortcut: a fault inside a run or a
/// value is named by its key, with zod's general words.
pub fn refusal(file: &Path) -> crate::output::Failure {
    let shown = file.display();
    let parsed = std::fs::read(file)
        .ok()
        .and_then(|raw| String::from_utf8(raw).ok())
        .and_then(|text| crate::yaml::parse(&text));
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
    crate::output::Failure::new("invalid_config", message)
}

/// `state.read().installed`, runs and all; a ledger it does not take is `refusal`.
pub fn installed(call: &Call) -> Option<Result<bool, crate::output::Failure>> {
    let file = PathBuf::from(crate::profile::path(call, "automationState")?);
    Some(match run_ledger(&file) {
        Some(ledger) => Ok(ledger["installed"] == true),
        None => Err(refusal(&file)),
    })
}

fn default() -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("installed".into(), json!(false));
    m.insert("observations".into(), json!({}));
    m.insert("runs".into(), json!([]));
    m
}

/// `status`: the ledger, then launchd's look at the plist.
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
    let mut ordered: Map<String, Value> = KEYS
        .iter()
        .filter_map(|k| Some((k.to_string(), ledger.get(*k)?.clone())))
        .collect();
    ordered.insert("runs".into(), runs(ordered.get("runs")?)?);
    let text = crate::yaml::write(&Value::Object(ordered), None)?;
    crate::state::write_atomic(file, text.as_bytes(), 0o600)
}

/// `state.update`: the ledger changed under its lock, waited for as core waits.
pub fn update<R>(file: &Path, change: impl FnMut(&mut Map<String, Value>) -> R) -> Option<R> {
    changed(file, |f| ledger(f)?.ok(), change)
}

/// As `update`, over a ledger with runs.
pub fn update_runs<R>(file: &Path, change: impl FnMut(&mut Map<String, Value>) -> R) -> Option<R> {
    changed(file, run_ledger, change)
}

fn changed<R>(
    file: &Path,
    read: fn(&Path) -> Option<Map<String, Value>>,
    mut change: impl FnMut(&mut Map<String, Value>) -> R,
) -> Option<R> {
    for _ in 0..50 {
        let done = crate::state::locked(file, || {
            let mut ledger = read(file)?;
            let out = change(&mut ledger);
            save(file, &ledger)?;
            Some(out)
        });
        if let Some(done) = done {
            return done;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    None
}

fn print(json: bool, threw: &Threw) -> ExitCode {
    match threw.0 {
        "usage" => usage_error(json, &threw.1),
        code => fail(json, code, &threw.1),
    }
}

fn locked(message: &str) -> Threw {
    Threw("locked", message.into())
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let file = PathBuf::from(crate::profile::path(call, "automationState")?);
    let agent = Agent::scheduler(call)?;
    if call.name == "automations status" {
        let ledger = match ledger(&file)? {
            Ok(ledger) => ledger,
            Err(failure) => return Some(failure.answer(json)),
        };
        let data = match status(&ledger, &agent) {
            Ok(data) => data,
            Err(threw) => return Some(print(json, &threw)),
        };
        let text = crate::yaml::write(&data, None)?;
        return Some(say_data(json, &data, text.trim_end()));
    }
    if let Some(code) = crate::locked::no_folder(json, &file)? {
        return Some(code);
    }
    let install = call.name == "automations install";
    // ctx.open(), read before the mark so a config Rust cannot judge goes to the original whole.
    let config = crate::config::read(&PathBuf::from(crate::profile::path(call, "config")?))?;
    let me = crate::self_path::me()?;
    // `lifecycle`: the operation is marked under the lock, the action runs, the mark goes.
    let token = crate::receipt_write::ulid(crate::state::now_ms())?;
    let pid = std::process::id();
    let marked = crate::state::locked(&file, || -> Option<Result<(), Threw>> {
        let mut before = match ledger(&file)? {
            Ok(before) => before,
            Err(failure) => return Some(Err(Threw("invalid_config", failure.message))),
        };
        let alive = before
            .get("operation")
            .and_then(|op| op["pid"].as_f64())
            .is_some_and(crate::process::alive);
        if alive {
            return Some(Err(locked(
                "another scheduler install or uninstall is still running",
            )));
        }
        before.insert("operation".into(), json!({"token": token, "pid": pid}));
        save(&file, &before)?;
        Some(Ok(()))
    })??;
    if let Err(threw) = marked {
        return Some(print(json, &threw));
    }
    let flag = |m: &Map<String, Value>, k: &str| m.get(k) == Some(&json!(true));
    let action = || -> Option<Result<Value, Threw>> {
        match &config {
            // Printed whole, details and all, once the mark is gone.
            Err(_) => return Some(Err(Threw("config", String::new()))),
            Ok(None) => {
                let message =
                    crate::config::not_found(&PathBuf::from(crate::profile::path(call, "config")?));
                return Some(Err(Threw("not_found", message)));
            }
            Ok(Some(_)) => {}
        }
        let now = ledger(&file)?.ok()?;
        if !install {
            if !flag(&now, "installed") && !flag(&now, "stopping") {
                return Some(status(&now, &agent));
            }
            update(&file, |s| {
                s.insert("installed".into(), json!(false));
                s.insert("stopping".into(), json!(true));
            })?;
            if let Err(threw) = agent.uninstall() {
                return Some(Err(threw));
            }
            for _ in 0..50 {
                let s = ledger(&file)?.ok()?;
                let worker = s.get("worker").and_then(|w| w["pid"].as_f64());
                if worker.is_none_or(|pid| !crate::process::alive(pid)) {
                    let after = update(&file, |next| {
                        next.shift_remove("worker");
                        next.shift_remove("stopping");
                        next.clone()
                    })?;
                    return Some(status(&after, &agent));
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
                Err(threw) => return Some(Err(threw)),
            };
            if existing["loaded"] != true {
                return Some(Err(locked(
                    "scheduler is marked installed but is not loaded; run automations uninstall, then install again",
                )));
            }
            return Some(Ok(existing));
        }
        if agent.exists() {
            return Some(Err(Threw(
                "usage",
                "scheduler plist already exists and is not owned by this profile".into(),
            )));
        }
        if now.contains_key("worker") {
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
        })?;
        if let Err(threw) = started {
            return Some(Err(threw));
        }
        if let Err(threw) = agent.install(Some(&me))? {
            update(&file, |s| {
                s.insert("installed".into(), json!(false));
            })?;
            return Some(Err(threw));
        }
        Some(status(&ledger(&file)?.ok()?, &agent))
    };
    let outcome = action();
    // The mark goes whatever the action did.
    update(&file, |s| {
        if s.get("operation").is_some_and(|op| op["token"] == token) {
            s.shift_remove("operation");
        }
    })?;
    Some(match outcome? {
        Err(Threw("config", _)) => config.err()?.answer(json),
        Err(threw) => print(json, &threw),
        Ok(data) => {
            let text = if install {
                "Scheduler installed."
            } else {
                "Scheduler uninstalled."
            };
            say_data(json, &data, text)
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
