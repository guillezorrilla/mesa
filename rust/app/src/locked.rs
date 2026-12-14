//! Core's locks with its errors (lock-file.ts `withFileLock`, vault-lock.ts `withVaultLock`), and
//! the automation and phone-queue commands that change a state file under one: approving or cancelling an automation run, a rule removed or
//! switched (automation_rules.rs), a queued phone message removed.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::{Failure, say_data};

/// lock-file.ts `withFileLock`: `f` while holding `<file>.lock`, waited for as core waits, else
/// `lockedBy`; a lock that cannot be created is the error Node gives for its temp file.
pub fn with_file_lock<R>(file: &Path, f: impl FnOnce() -> R) -> Result<R, Failure> {
    let lock = PathBuf::from(format!("{}.lock", file.display()));
    let what = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    match crate::state::waited(&lock, 400, 5, f) {
        Some(Ok(done)) => Ok(done),
        Some(Err(())) => Err(crate::state::locked_by(&what, &lock, &what)),
        None => {
            let temp = crate::state::lock_temp(file).unwrap_or_else(|| lock.clone());
            Err(unwritable(file, "open", &temp))
        }
    }
}

/// vault-lock.ts `withVaultLock`: `f` holding the vault's `.mesa/lock`, waited for as core
/// waits (250 pauses of 20 ms), else `lockedBy('the vault')`.
pub fn with_vault_lock<R>(vault: &Path, f: impl FnOnce() -> R) -> Result<R, Failure> {
    let mesa = vault.join(".mesa");
    std::fs::create_dir_all(&mesa).map_err(|e| {
        let shown = mesa.display().to_string();
        Failure::internal(crate::state::node_error(&e, "mkdir", &shown))
    })?;
    let lock = mesa.join("lock");
    match crate::state::waited(&lock, 250, 20, f) {
        Some(Ok(done)) => Ok(done),
        Some(Err(())) => Err(crate::state::locked_by("the vault", &lock, "vault")),
        None => Err(unwritable(&lock, "open", &lock)),
    }
}

/// What Node throws writing into `file`'s folder: the folder's own error, else permission denied.
fn unwritable(file: &Path, syscall: &str, shown: &Path) -> Failure {
    let e = std::fs::metadata(file.parent().unwrap_or(Path::new("/")))
        .err()
        .unwrap_or_else(|| std::io::Error::from_raw_os_error(13));
    Failure::internal(crate::state::node_error(
        &e,
        syscall,
        &shown.display().to_string(),
    ))
}

/// changeYaml makes no folder: in a profile folder that is not there the lock's temp file cannot
/// be created, and that is core's error (`Some(Some(..))`).
pub fn no_folder(json: bool, file: &Path) -> Option<Option<ExitCode>> {
    if file.parent().is_none_or(Path::exists) {
        return Some(None);
    }
    let temp = crate::state::lock_temp(file).unwrap_or_else(|| file.with_extension("lock"));
    Some(Some(unwritable(file, "open", &temp).answer(json)))
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(match call.name.as_str() {
        "automations approve" | "automations cancel" => run(call),
        "queue remove" => queue_remove(call),
        _ => crate::automation_rules::change(call).unwrap_or_else(|code| code),
    })
}

/// automations/service.ts `approve` and `cancel`: one run of the ledger changed under its lock.
fn run(call: &Call) -> ExitCode {
    let json = call.json;
    let file = PathBuf::from(crate::profile::path_of(call, "automationState"));
    let id = call.arg("id");
    let approve = call.name == "automations approve";
    let changed = with_file_lock(&file, || -> Result<Value, Failure> {
        let mut ledger = ledger(&file)?;
        if approve && ledger["installed"] != true {
            return Err(Failure::new("usage", "scheduler is not installed"));
        }
        let run = ledger
            .get_mut("runs")
            .and_then(Value::as_array_mut)
            .and_then(|runs| runs.iter_mut().find(|r| r["id"] == id))
            .and_then(Value::as_object_mut)
            .ok_or_else(|| Failure::new("not_found", format!("no automation run {id}")))?;
        let status = run["status"].as_str().unwrap_or_default();
        if approve {
            if status != "pending" {
                return Err(Failure::new("usage", "only pending runs can be approved"));
            }
            run.insert("approved".into(), json!(true));
            run.insert("status".into(), json!("queued"));
            run.shift_remove("reason");
        } else {
            if status != "pending" && status != "queued" {
                return Err(Failure::new("usage", "only waiting runs can be cancelled"));
            }
            run.insert("status".into(), json!("cancelled"));
            run.insert("endedAt".into(), json!(crate::state::now_iso()));
            run.insert("reason".into(), json!("cancelled by user"));
        }
        let run = Value::Object(run.clone());
        crate::scheduler::save(&file, &ledger).ok_or_else(|| unwritable(&file, "open", &file))?;
        Ok(run)
    });
    match changed.and_then(|r| r) {
        Ok(run) => {
            let text = if approve {
                "Run approved for the next tick."
            } else {
                "Run cancelled."
            };
            say_data(json, &run, text)
        }
        Err(failure) => failure.answer(json),
    }
}

/// state.ts `automationState`'s read inside `update`: the default with no file, else the ledger
/// with its runs, or the file's error.
fn ledger(file: &Path) -> Result<Map<String, Value>, Failure> {
    if let Some(Err(failure)) = crate::scheduler::ledger(file) {
        return Err(failure);
    }
    crate::scheduler::run_ledger(file)
        .ok_or_else(|| crate::schema::invalid_config(&file.display().to_string(), &[]))
}

/// phone/service.ts `queue.remove`: the profile opened, then the message taken out.
fn queue_remove(call: &Call) -> ExitCode {
    let json = call.json;
    if let Err(code) = crate::config::loaded(call) {
        return code;
    }
    let id = call.arg("id");
    let root = crate::profile::path_of(call, "root");
    let file = Path::new(&root).join("phone-queue.json");
    match crate::phone_queue::remove(&file, id) {
        Ok(true) => say_data(
            json,
            &json!({"id": id, "removed": true}),
            &format!("removed {id}"),
        ),
        Ok(false) => {
            let message = format!(
                "queued message {id} is no longer queued: the listener typed it, or it was removed"
            );
            crate::output::fail(json, "not_found", &message)
        }
        Err(message) => crate::output::fail(json, "internal", &message),
    }
}
