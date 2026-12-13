//! `config set` (profile/service.ts `config.set`, profile/config.ts `setConfigValue`, lib/yaml-file.ts
//! `setYamlPath`): one dotted path set to its value read as YAML, under `config.yaml.lock`, the file
//! written back as the `yaml` package's Document writes it (yaml_out.rs). Rust answers where the
//! config loads, its file is as Mesa writes it (the init header aside, no comment or style of a
//! person's, which only the Document would keep) and the new config validates; the vault (a
//! receipt), worktrees (its script hints), a path through a list, a Mesa window's guards and an
//! issue other than an unknown field go to the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{Failure, fail, say_data};

/// gcp-config.ts `PERSON_ONLY_LOGS` and `CLOUD_LOGS_FROM_SESSION`.
const PERSON_ONLY_LOGS: [&str; 5] = ["gcp", "mask", "prodAsk", "fixProjects", "askModel"];
const CLOUD_LOGS_FROM_SESSION: &str = "Cloud Logs' projects, masking, prod confirmation, the code each service's Ask reads and Ask's model can only be changed from the Mesa app or a terminal outside a Mesa session";

/// createProfile's header.
const HEADER: &str = "Mesa profile config. Edit with `mesa config set <path> <value>`.";

/// `config set <path> <value>`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let given = call.one("path")?;
    let text = call.one("value")?;
    // `parse` of nothing but a comment or space is null, which yaml.rs does not say.
    if text.trim().is_empty() || text.trim_start().starts_with('#') {
        return None;
    }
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
    let file = crate::profile::path(call, "config")?;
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

/// setPath's change worked out, nothing written: the config it parses to and the file's new text,
/// or parseWith's invalid_config. `None` for a file the original must change.
fn change(file: &Path, keys: &[String], value: Value) -> Option<Result<(Value, String), Failure>> {
    let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
    let headed = format!("# {HEADER}\n\n");
    let header = text.starts_with(&headed).then_some(HEADER);
    let (raw, mut styles) = crate::yaml::parse_styled(&text)?;
    if crate::yaml_out::document_with(&raw, header, &styles)? != text {
        return None;
    }
    let (kept, next) = set_in(&raw, keys, value)?;
    styles.retain(|(path, _)| !path.starts_with(keys) || (kept && path == keys));
    Some(match crate::config::checked(&next) {
        Ok(config) => Ok((
            config,
            crate::yaml_out::document_with(&next, header, &styles)?,
        )),
        Err(issues) => Err(crate::schema::invalid_config(
            &file.display().to_string(),
            &issues,
        )?),
    })
}

/// Whether `set_value(call, given, value)` answers here, for a caller that must know before an
/// effect of its own; the config is one that loads.
pub fn settles(call: &Call, given: &str, value: Value) -> Option<()> {
    let file = crate::profile::path(call, "config")?;
    change(Path::new(&file), &path(given), value).map(drop)
}

/// `doc.setIn(keys, value)`: maps made along the way, a key set where it was or added last; true
/// when a scalar is set over a scalar, whose node (and so its style) stays.
fn set_in(raw: &Value, keys: &[String], value: Value) -> Option<(bool, Value)> {
    let mut next = raw.clone();
    let (last, parents) = keys.split_last()?;
    let mut node = &mut next;
    for key in parents {
        let map = node.as_object_mut()?;
        node = map.entry(key.clone()).or_insert_with(|| json!({}));
        // A list or a scalar on the way: `setIn` throws, or indexes a list; the original's.
        if !node.is_object() {
            return None;
        }
    }
    let scalar = |v: &Value| !(v.is_object() || v.is_array());
    let kept = match node.as_object()?.get(last) {
        // A node keeps its source, which a null or a boolean set over it writes where it reads as
        // one (`~`, `True`).
        Some(Value::String(old)) if !value.is_string() && scalar(&value) => {
            let reads_as = [
                "", "~", "null", "Null", "NULL", "true", "True", "TRUE", "false", "False", "FALSE",
            ];
            if reads_as.contains(&old.as_str()) {
                return None;
            }
            true
        }
        Some(old) => scalar(old) && scalar(&value),
        None => false,
    };
    node.as_object_mut()?.insert(last.clone(), value);
    Some((kept, next))
}
