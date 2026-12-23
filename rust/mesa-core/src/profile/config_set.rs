//! `config set` (profile/service.ts `config.set`, profile/config.ts `setConfigValue`, lib/yaml-file.ts
//! `setYamlPath`): one dotted path set to its value read as YAML, under `config.yaml.lock`, the file
//! written back as the `yaml` package's Document writes it (shared/formats/yaml.rs), comments and styles kept,
//! with the service's guards (scripts, the decision model, Cloud Logs' person-only settings), the
//! vault's vault-change receipt and worktrees' script hints.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// gcp-config.ts `PERSON_ONLY_LOGS` and `CLOUD_LOGS_FROM_SESSION`.
const PERSON_ONLY_LOGS: [&str; 5] = ["gcp", "mask", "prodAsk", "fixProjects", "askModel"];
const CLOUD_LOGS_FROM_SESSION: &str = "Cloud Logs' projects, masking, prod confirmation, the code each service's Ask reads and Ask's model can only be changed from the Mesa app or a terminal outside a Mesa session";

/// trust.ts `APPROVAL_FROM_SESSION`.
const APPROVAL_FROM_SESSION: &str = "worktree scripts and checks can only be approved from the Mesa app or a terminal outside a Mesa session";

/// `config set <path> <value>`: config.ts `configSet` over profile/service.ts `config.set`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let given = call.arg("path");
    let text = call.arg("value");
    let value = match crate::shared::formats::yaml::caught(text) {
        Ok(value) => value,
        Err(message) => {
            return Some(crate::cli::output::fail_held(
                json, "internal", &message, None,
            ));
        }
    };
    let (next, before) = match set_result(call, given, value) {
        Ok(set) => set,
        Err(code) => return Some(code),
    };
    let keys = path(given);
    let shown = at(&crate::profile::config::redacted(next.clone()), &keys).cloned();
    let mut data = json!({"path": given});
    if let Some(value) = &shown {
        data["value"] = value.clone();
    }
    let text = format!(
        "{given} = {}",
        shown
            .as_ref()
            .map_or("undefined".into(), crate::shared::formats::js_json::compact)
    );
    let recorded = receipt(call, given, &next, &before);
    Some(crate::receipts::write::recorded(
        json, data, &text, recorded,
    ))
}

/// The recorder's answer for `config set`: worktrees' script hints as its warning, and for
/// `vault` a vault-change receipt in the new vault and the one it leaves (`alsoVault`), when the
/// value changed. Every other path keeps none.
fn receipt(call: &Call, given: &str, next: &Value, before: &Value) -> (Value, Option<String>) {
    if given == "worktrees" || given == "worktrees.setup" || given == "worktrees.teardown" {
        let scripts = next["worktrees"].as_object().cloned().unwrap_or_default();
        return (Value::Null, crate::projects::trust::hints(&scripts));
    }
    let keys = path(given);
    if given != "vault" || at(next, &keys) == at(before, &keys) {
        return (Value::Null, None);
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let secrets = crate::profile::config::secrets(next);
    let redact = |v: &Value| {
        let text = v.as_str().map_or_else(
            || crate::shared::formats::js_json::compact(v),
            str::to_owned,
        );
        json!(crate::shared::text::redact::whole(&text, &home, &secrets))
    };
    let previous = before["vault"].as_str().filter(|v| !v.is_empty());
    let mut inputs = json!({"path": given});
    if let Some(previous) = previous {
        inputs["vault"] = redact(&json!(previous));
    }
    let action = || crate::receipts::write::Action {
        kind_type: "action",
        kind: "vault-change",
        summary: format!("Set config {given}"),
        inputs: inputs.clone(),
        outputs: json!({"value": redact(&next["vault"])}),
        ..Default::default()
    };
    // The value word is always `***` in the receipt's command.
    let value = call.arg("value");
    let argv: Vec<String> = crate::cli::dispatch::argv()
        .unwrap_or_default()
        .into_iter()
        .map(|w| if w == value { "***".into() } else { w })
        .collect();
    let profile = crate::profile::context::current(call);
    let vault_of = |config: &Value| {
        crate::receipts::write::vault_of(Some(config))
            .unwrap_or_else(|| Err("no receipt: the vault could not be read".into()))
    };
    let (receipt, warning) =
        crate::receipts::write::kept(vault_of(next), &profile, &argv, action());
    let departed = previous.map(|v| {
        crate::receipts::write::kept(vault_of(&json!({"vault": v})), &profile, &argv, action()).1
    });
    (
        receipt,
        crate::sessions::start::launch::join_warnings(warning, departed.flatten()),
    )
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
pub fn set(call: &Call, given: &str, value: Value) -> Result<Value, ExitCode> {
    set_result(call, given, value).map(|(next, _)| next)
}

/// `set`'s answer, with the config before it (configIfAny: null when none reads).
fn set_result(call: &Call, given: &str, value: Value) -> Result<(Value, Value), ExitCode> {
    // callerOf: a window's session record that does not read throws.
    let caller = crate::logs::cloud::agent::caller_read(call).map_err(|f| f.answer(call.json))?;
    set_path(call, given, Some(value), Some(caller.in_window)).map_err(|f| f.answer(call.json))
}

/// `setConfigValue` alone, as the decision models call it: no window guard, and
/// `decisions.model` may change.
pub fn set_value(call: &Call, given: &str, value: Value) -> Result<Value, ExitCode> {
    put(call, given, Some(value)).map_err(|failure| failure.answer(call.json))
}

/// `set_value` with its failure unprinted; no value removes `given`.
pub fn put(call: &Call, given: &str, value: Option<Value>) -> Result<Value, Failure> {
    set_path(call, given, value, None).map(|(next, _)| next)
}

/// setConfigValue under `config.yaml.lock`; `window` is whether the caller is in a Mesa window
/// when the service's guards apply (`None` for none).
fn set_path(
    call: &Call,
    given: &str,
    value: Option<Value>,
    window: Option<bool>,
) -> Result<(Value, Value), Failure> {
    let file = crate::profile::context::path_of(call, "config");
    let file = Path::new(&file);
    let keys = path(given);
    if keys[0] == "board" {
        let message = format!(
            "{}: board settings were removed with the Board view",
            file.display()
        );
        return Err(Failure::new("invalid_config", message));
    }
    let own = crate::profile::config::own(file).ok().flatten();
    let own = own.unwrap_or_default();
    let value = crate::profile::managed::may_set(&keys.join("."), value, &own)?;
    // configIfAny: a config that does not read is none, which this set may repair.
    let before = match crate::profile::config::own(file) {
        Ok(Some(config)) => config,
        Ok(None) => {
            return Err(Failure::new(
                "not_found",
                crate::profile::config::not_found(file),
            ));
        }
        Err(_) => Value::Null,
    };
    let guards = Guards {
        before: &before,
        model: window.is_some(),
        window: window == Some(true),
    };
    let lock = std::path::PathBuf::from(format!("{}.lock", file.display()));
    let done = crate::shared::state::waited(&lock, 400, 5, || write(file, &keys, value, &guards))
        .unwrap_or_else(|| {
            let message = format!("{}: its lock could not be taken", lock.display());
            Ok(Err(Failure::internal(message)))
        });
    match done {
        Ok(Ok(next)) => Ok((crate::profile::managed::laid(next)?, before)),
        Ok(Err(failure)) => Err(failure),
        // withFileLock: config.yaml held by another mesa through its wait.
        Err(()) => Err(crate::shared::state::locked_by(
            "config.yaml",
            &lock,
            "config.yaml",
        )),
    }
}

/// The service's guards on the next config: `model` (modelGuard), and in a Mesa window
/// (`window`) scriptGuard and cloudLogsGuard.
struct Guards<'a> {
    before: &'a Value,
    model: bool,
    window: bool,
}

impl Guards<'_> {
    fn check(&self, next: &Value) -> Result<(), Failure> {
        let before = self.before;
        let refuse = |message: &str| Err(Failure::new("usage", message));
        let model = before["decisions"]["model"].as_str().unwrap_or("none");
        if self.model && next["decisions"]["model"] != model {
            return refuse("choose the decision model with mesa decisions use <model>");
        }
        if !self.window {
            return Ok(());
        }
        // currentScripts: none from a config that does not read.
        let scripts = |key: &str| before["worktrees"].get(key).cloned().unwrap_or(json!([]));
        if ["setup", "teardown"]
            .iter()
            .any(|k| next["worktrees"][*k] != scripts(k))
        {
            return refuse(APPROVAL_FROM_SESSION);
        }
        if PERSON_ONLY_LOGS
            .iter()
            .any(|k| next["logs"].get(k) != before["logs"].get(k))
        {
            return refuse(CLOUD_LOGS_FROM_SESSION);
        }
        if next.get("slack") != before.get("slack") {
            return crate::profile::context::person_only("Changing Slack's settings");
        }
        Ok(())
    }
}

/// setPath under the lock: the document read, changed, checked and written.
fn write(
    file: &Path,
    keys: &[String],
    value: Option<Value>,
    guards: &Guards,
) -> Result<Value, Failure> {
    let (config, written) = change(file, keys, value)?;
    guards.check(&config)?;
    let shown = file.display().to_string();
    let meta = std::fs::metadata(file)
        .map_err(|e| Failure::internal(crate::shared::state::node_error(&e, "stat", &shown)))?;
    let mode = std::os::unix::fs::PermissionsExt::mode(&meta.permissions());
    crate::shared::state::written(file, written.as_bytes(), mode & 0o777)?;
    Ok(config)
}

/// setPath's change worked out, nothing written: the config it parses to and the file's new text
/// (the Document's, comments and styles kept), or what readFileSync, readDocument, setIn or
/// parseWith throws.
fn change(file: &Path, keys: &[String], value: Option<Value>) -> Result<(Value, String), Failure> {
    let shown = file.display().to_string();
    let text = crate::shared::state::read_text(file)?;
    let mut doc = crate::shared::formats::yaml::document(file, &text)?;
    // setIn through a list or a scalar throws.
    let through = || {
        let message = format!("{shown}: {} is not inside a map", keys.join("."));
        Failure::internal(message)
    };
    doc.set(keys, value.as_ref()).ok_or_else(through)?;
    let raw = doc.value().ok_or_else(through)?;
    let config = crate::profile::config::checked(&raw)
        .map_err(|issues| crate::shared::formats::schema::invalid_config(&shown, &issues))?;
    Ok((config, doc.text().ok_or_else(through)?))
}
