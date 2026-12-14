//! `projects set` (projects/projects.ts `overrideProject`, project-file.ts `setProjectOverride`,
//! lib/yaml-file.ts `setYamlPath`): one override in a project's mesa.yaml set to its value read as
//! YAML (a git recipe as written), or removed, under `mesa.yaml.lock`, the file written back as
//! the `yaml` package's Document writes it (yaml.rs), comments kept. A setup, teardown or check
//! written outside a Mesa window is approved as written (trust.ts `approveScripts`); one written
//! inside loses its approval.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{Failure, fail, usage_error};

/// project-file.ts `PROJECT_OVERRIDES`.
const OVERRIDES: [&str; 11] = [
    "worktrees.base",
    "worktrees.fetch",
    "worktrees.sparseDirectories",
    "worktrees.carry",
    "worktrees.setup",
    "worktrees.teardown",
    "git.commitMessageRecipe",
    "git.pullRequestRecipe",
    "terminal.theme",
    "logs.panel",
    "check",
];

/// `projects set <project> <path> [value] [--unset]`, its usage check made in checks.rs.
pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(set_override(call).unwrap_or_else(|code| code))
}

/// `overrideProject`: the answer, or the error that ends it.
fn set_override(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let name = call.arg("project");
    let dotted = call.arg("path");
    // outsideSession(): a window's session record that does not read throws.
    let Some(caller) = crate::cloud_agent::caller(call) else {
        let message = "the record of this window's session does not read";
        return Err(fail(json, "invalid_config", message));
    };
    let approve = !caller.in_window;
    let registry_file = crate::profile::path_of(call, "registry");
    let unread_registry = || {
        let message = format!("{registry_file} does not read as the project registry");
        fail(json, "invalid_config", &message)
    };
    crate::projects::opened(call, name).ok_or_else(unread_registry)??;
    let registry =
        crate::projects::registry(Path::new(&registry_file)).ok_or_else(unread_registry)?;
    // INFALLIBLE: opened found the project in this registry.
    let entry = registry
        .iter()
        .find(|e| e["name"] == name)
        .expect("a registered project");
    let dir = entry["path"].as_str().unwrap_or_default();
    let file = Path::new(dir).join("mesa.yaml");
    // readProjectFile: a mesa.yaml that is gone or does not load is refused before any write.
    if !file.exists() {
        let message = format!("no mesa.yaml in {dir}; add one or run mesa register {dir} --create");
        return Ok(fail(json, "not_found", &message));
    }
    let loaded = crate::projects::load(&file, true).unwrap_or_else(|| {
        Err(crate::state::read_text(&file).err().unwrap_or_else(|| {
            let message = format!("{}: does not read as a project", file.display());
            Failure::new("invalid_config", message)
        }))
    });
    loaded.map_err(|failure| failure.answer(json))?;
    if !OVERRIDES.contains(&dotted) {
        let message = format!(
            "{dotted} is not a project override: {}",
            OVERRIDES.join(", ")
        );
        return Ok(usage_error(json, &message));
    }
    let value = match call.one("value") {
        Some(text) => Some(override_value(dotted, text).map_err(|f| f.answer(json))?),
        None => None,
    };
    let keys: Vec<String> = dotted.split('.').map(String::from).collect();
    let mut next = set(&file, &keys, value.as_ref());
    // The old name would otherwise outlive a carry set or unset under the new one.
    if dotted == "worktrees.carry" && next.is_ok() {
        let old = ["worktrees".into(), "carryIgnoredDirectories".into()];
        next = set(&file, &old, None);
    }
    let next = next.map_err(|failure| failure.answer(json))?;
    // valueAt(next, dotted) ?? null
    let shown = keys
        .iter()
        .try_fold(&next, |node, k| node.get(k))
        .cloned()
        .unwrap_or(Value::Null);
    let text = if value.is_none() {
        format!("unset {dotted} in {name}")
    } else {
        format!("{dotted} = {} in {name}", crate::js_json::compact(&shown))
    };
    let script = dotted.strip_prefix("worktrees.").unwrap_or(dotted);
    if ["setup", "teardown", "check"].contains(&script) {
        let argv = crate::project_trust::argv(&next, script).filter(|_| approve);
        crate::project_trust::approve(call, name, script, argv).ok_or_else(|| {
            let message = format!("could not record the approval of {name}'s {script}");
            fail(json, "internal", &message)
        })?;
    }
    // A setup or teardown written as one command string (#1033).
    let mut warning = None;
    if matches!(script, "setup" | "teardown") && shown.is_array() {
        let mut scripts = serde_json::Map::new();
        scripts.insert(script.to_owned(), shown.clone());
        warning = crate::project_trust::hints(&scripts);
    }
    let data = json!({"project": name, "path": dotted, "value": shown});
    Ok(crate::receipt_write::recorded(
        json,
        data,
        &text,
        (Value::Null, warning),
    ))
}

/// projects.ts `overrideValue`: YAML (what `parse` throws, as the CLI reports it), except a git
/// recipe, kept as written unless it is a JSON string.
fn override_value(dotted: &str, text: &str) -> Result<Value, Failure> {
    if !dotted.starts_with("git.") {
        return crate::yaml::caught(text).map_err(Failure::internal);
    }
    Ok(match crate::js_json::parse(text) {
        Some(Some(Value::String(read))) => Value::String(read),
        _ => Value::String(text.to_owned()),
    })
}

/// `setYamlPath(file, ProjectSchema, keys, value)`: under the lock, the file read, changed,
/// checked and written; the project after, or core's error.
fn set(file: &Path, keys: &[String], value: Option<&Value>) -> Result<Value, Failure> {
    let lock = PathBuf::from(format!("{}.lock", file.display()));
    let shown = file.display().to_string();
    let unset = || Failure::internal(format!("{shown}: could not set {}", keys.join(".")));
    let done = crate::state::waited(&lock, 400, 5, || {
        let text = crate::state::read_text(file)?;
        let mut doc = crate::yaml::document(file, &text)?;
        doc.set(keys, value).ok_or_else(unset)?;
        let changed = doc.value().ok_or_else(unset)?;
        let next = crate::projects::parsed(file, changed, true).ok_or_else(unset)??;
        let meta = std::fs::metadata(file)
            .map_err(|e| Failure::internal(crate::state::node_error(&e, "stat", &shown)))?;
        let mode = std::os::unix::fs::PermissionsExt::mode(&meta.permissions());
        let written = doc.text().ok_or_else(unset)?;
        crate::state::written(file, written.as_bytes(), mode & 0o777)?;
        Ok(next)
    });
    match done {
        Some(Ok(result)) => result,
        // withFileLock: mesa.yaml held by another mesa through its wait.
        Some(Err(())) => Err(crate::state::locked_by("mesa.yaml", &lock, "mesa.yaml")),
        None => Err(Failure::internal(format!("could not lock {shown}"))),
    }
}
