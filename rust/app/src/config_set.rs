//! `config set` (profile/service.ts `config.set`, profile/config.ts `setConfigValue`, lib/yaml-file.ts
//! `setYamlPath`): one dotted path set to its value read as YAML, under `config.yaml.lock`, the file
//! written back as the `yaml` package's Document writes it (yaml.rs), comments and styles kept. Rust
//! answers where the config loads and the new config validates; the vault (a receipt), worktrees
//! (its script hints), a path through a list or a scalar, a Mesa window's guards and an issue other
//! than an unknown field go to the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{Failure, fail, say_data};

/// gcp-config.ts `PERSON_ONLY_LOGS` and `CLOUD_LOGS_FROM_SESSION`.
const PERSON_ONLY_LOGS: [&str; 5] = ["gcp", "mask", "prodAsk", "fixProjects", "askModel"];
const CLOUD_LOGS_FROM_SESSION: &str = "Cloud Logs' projects, masking, prod confirmation, the code each service's Ask reads and Ask's model can only be changed from the Mesa app or a terminal outside a Mesa session";

/// `config set <path> <value>`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let given = call.one("path")?;
    let text = call.one("value")?;
    let next = match set(call, given, crate::yaml::parse(text)?)? {
        Ok(next) => next,
        Err(code) => return Some(code),
    };
    let shown = at(&crate::config::redacted(next), &path(given))?.clone();
    let data = json!({"path": given, "value": shown, "receipt": null});
    Some(say_data(call.json, &data, &format!("{given} = {shown}")))
}

/// CONFIG_ALIASES: the stored field of a path `config set` takes.
fn path(given: &str) -> Vec<String> {
    let dotted = match given {
        "vault.capture" => "vaultCapture",
        "worktrees.carryIgnoredDirectories" => "worktrees.carry",
        _ => given,
    };
    dotted.split('.').map(String::from).collect()
}

fn at<'a>(value: &'a Value, path: &[String]) -> Option<&'a Value> {
    path.iter()
        .try_fold(value, |node, key| node.as_object()?.get(key))
}

/// `setConfigValue(file, given, value)` with its guards: the config after, as the schema parses
/// it, or core's error as the answer.
pub fn set(call: &Call, given: &str, value: Value) -> Option<Result<Value, ExitCode>> {
    // callerOf: a window's session record that does not read throws; the original words it.
    crate::cloud_agent::caller(call)?;
    set_path(call, given, value, true)
}

/// `setConfigValue` alone, as the decision models call it: no window guard, and
/// `decisions.model` may change.
pub fn set_value(call: &Call, given: &str, value: Value) -> Option<Result<Value, ExitCode>> {
    set_path(call, given, value, false)
}

fn set_path(
    call: &Call,
    given: &str,
    value: Value,
    guarded: bool,
) -> Option<Result<Value, ExitCode>> {
    let json = call.json;
    let file = crate::profile::path_of(call, "config");
    let file = Path::new(&file);
    let keys = path(given);
    if keys[0] == "board" {
        let message = format!(
            "{}: board settings were removed with the Board view",
            file.display()
        );
        return Some(Err(fail(json, "invalid_config", &message)));
    }
    let Some(before) = crate::config::load(file)? else {
        return Some(Err(fail(
            json,
            "not_found",
            &crate::config::not_found(file),
        )));
    };
    if keys[0] == "vault" || keys[0] == "worktrees" {
        return None;
    }
    let window = guarded && crate::profile::window_id().is_some();
    let lock = std::path::PathBuf::from(format!("{}.lock", file.display()));
    let done = crate::state::waited(&lock, 400, 5, || {
        write(file, &keys, value, &before, json, guarded, window)
    })?;
    // withFileLock: config.yaml held by another mesa through its wait.
    done.unwrap_or_else(|()| {
        let failure = crate::state::locked_by("config.yaml", &lock, "config.yaml");
        Some(Err(failure.answer(json)))
    })
}

/// setPath under the lock: the document read, changed, checked and written.
fn write(
    file: &Path,
    keys: &[String],
    value: Value,
    before: &Value,
    json: bool,
    guarded: bool,
    window: bool,
) -> Option<Result<Value, ExitCode>> {
    let (config, written) = match change(file, keys, value)? {
        Ok(changed) => changed,
        Err(failure) => return Some(Err(failure.answer(json))),
    };
    if guarded && config["decisions"]["model"] != before["decisions"]["model"] {
        let message = "choose the decision model with mesa decisions use <model>";
        return Some(Err(fail(json, "usage", message)));
    }
    // cloudLogsGuard: in a Mesa window, Cloud Logs' person-only settings stay as they were.
    if window
        && PERSON_ONLY_LOGS
            .iter()
            .any(|k| config["logs"].get(k) != before["logs"].get(k))
    {
        return Some(Err(fail(json, "usage", CLOUD_LOGS_FROM_SESSION)));
    }
    let mode =
        std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(file).ok()?.permissions());
    crate::state::write_atomic(file, written.as_bytes(), mode & 0o777)?;
    Some(Ok(config))
}

/// setPath's change worked out, nothing written: the config it parses to and the file's new text
/// (the Document's, comments and styles kept), or readDocument's or parseWith's invalid_config.
/// `None` for a document the original must change (an edit through a list or a scalar throws).
fn change(file: &Path, keys: &[String], value: Value) -> Option<Result<(Value, String), Failure>> {
    let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
    let mut doc = match crate::yaml::document(file, &text) {
        Ok(doc) => doc,
        Err(failure) => return Some(Err(failure)),
    };
    doc.set(keys, Some(&value))?;
    Some(match crate::config::checked(&doc.value()?) {
        Ok(config) => Ok((config, doc.text()?)),
        Err(issues) => Err(crate::schema::invalid_config(
            &file.display().to_string(),
            &issues,
        )),
    })
}

/// Whether `set_value(call, given, value)` answers here, for a caller that must know before an
/// effect of its own; the config is one that loads.
pub fn settles(call: &Call, given: &str, value: Value) -> Option<()> {
    let file = crate::profile::path_of(call, "config");
    change(Path::new(&file), &path(given), value).map(drop)
}
