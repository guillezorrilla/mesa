//! `mesa automations status|install|uninstall` as core's automations/service.ts runs them, up to
//! launchd: the run ledger (automations/state.ts) with no runs, and the profile's LaunchAgent
//! plist (lib/launch-agent.ts) when it is not there. A plist that is there is read through
//! `launchctl`, and an install that would bootstrap one runs it: both are the original's, as is a
//! ledger with runs or an operation in progress.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::{fail, say_data, usage_error};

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

/// The ledger as `readYaml` parses it, in the schema's order, or its invalid_config for text
/// that is not YAML; `None` when it holds runs or a shape only the original judges.
fn ledger(file: &Path) -> Option<Result<Map<String, Value>, crate::output::Failure>> {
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
    (fine("installed", Value::is_boolean, true)
        && fine("stopping", Value::is_boolean, false)
        && fine("operation", holder, false)
        && fine("observations", observations, true)
        && fine("observedAt", iso, false)
        && fine("worker", holder, false)
        && fine("runs", empty, true))
    .then_some(())?;
    Some(Ok(KEYS
        .iter()
        .filter_map(|k| Some((k.to_string(), read.get(*k)?.clone())))
        .collect()))
}

fn default() -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("installed".into(), json!(false));
    m.insert("observations".into(), json!({}));
    m.insert("runs".into(), json!([]));
    m
}

/// `status`: the ledger, then launchd's view of a plist that is not there.
fn status(ledger: &Map<String, Value>, label: &str, plist: &Path) -> Option<Value> {
    let mut data = ledger.clone();
    data.insert("label".into(), json!(label));
    data.insert("plist".into(), json!(plist.to_str()?));
    data.insert("loaded".into(), json!(false));
    Some(Value::Object(data))
}

/// The ledger written as `changeYaml` writes it: the schema's order, 0600.
fn save(file: &Path, ledger: &Map<String, Value>) -> Option<()> {
    let text = crate::yaml::write(&Value::Object(ledger.clone()), None)?;
    crate::state::write_atomic(file, text.as_bytes(), 0o600)
}

enum Outcome {
    Fail(&'static str, String),
    Uninstalled,
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let file = PathBuf::from(crate::profile::path(call, "automationState")?);
    let (label, plist) = crate::launch_agent::place(call, "automations")?;
    if call.name == "automations status" {
        if plist.exists() {
            return None;
        }
        let ledger = match ledger(&file)? {
            Ok(ledger) => ledger,
            Err(failure) => return Some(failure.answer(json)),
        };
        let data = status(&ledger, &label, &plist)?;
        let text = crate::yaml::write(&data, None)?;
        return Some(say_data(json, &data, text.trim_end()));
    }
    if let Some(code) = crate::locked::no_folder(json, &file)? {
        return Some(code);
    }
    let install = call.name == "automations install";
    let config = PathBuf::from(crate::profile::path(call, "config")?);
    // `lifecycle`: the operation is marked under the lock, the action runs, the mark goes.
    let token = crate::receipt_write::ulid(crate::state::now_ms())?;
    let pid = std::process::id();
    let marked = crate::state::locked(&file, || -> Option<(Map<String, Value>, Outcome)> {
        let before = match ledger(&file)? {
            Ok(before) => before,
            Err(failure) => {
                return Some((Map::new(), Outcome::Fail("invalid_config", failure.message)));
            }
        };
        if before.contains_key("operation") {
            return None;
        }
        let flag = |k: &str| before.get(k) == Some(&json!(true));
        let outcome = match crate::config::load(&config)? {
            None => Outcome::Fail("not_found", crate::config::not_found(&config)),
            Some(_) if !install => {
                if flag("installed") || flag("stopping") || plist.exists() {
                    return None;
                }
                Outcome::Uninstalled
            }
            Some(_) if flag("stopping") => {
                Outcome::Fail("locked", "finish uninstalling before reinstalling".into())
            }
            Some(_) if flag("installed") => {
                if plist.exists() {
                    return None;
                }
                let m = "scheduler is marked installed but is not loaded; run automations uninstall, then install again";
                Outcome::Fail("locked", m.into())
            }
            Some(_) if plist.exists() => Outcome::Fail(
                "usage",
                "scheduler plist already exists and is not owned by this profile".into(),
            ),
            Some(_) if before.contains_key("worker") => Outcome::Fail(
                "locked",
                "uninstall the existing scheduler before reinstalling".into(),
            ),
            Some(_) => return None,
        };
        let mut next = Map::new();
        for k in KEYS {
            if k == "operation" {
                next.insert(k.into(), json!({"token": token, "pid": pid}));
            } else if let Some(v) = before.get(k) {
                next.insert(k.into(), v.clone());
            }
        }
        save(&file, &next)?;
        Some((next, outcome))
    })??;
    let (during, outcome) = marked;
    let mut after = during.clone();
    after.shift_remove("operation");
    // The mark goes under the lock again, waited for as core waits.
    let mut cleared = None;
    for _ in 0..50 {
        cleared = crate::state::locked(&file, || save(&file, &after));
        if cleared.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    cleared??;
    Some(match outcome {
        Outcome::Fail("usage", message) => usage_error(json, &message),
        Outcome::Fail(code, message) => fail(json, code, &message),
        Outcome::Uninstalled => say_data(
            json,
            &status(&during, &label, &plist)?,
            "Scheduler uninstalled.",
        ),
    })
}
