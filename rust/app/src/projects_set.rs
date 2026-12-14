//! `projects set` (projects/projects.ts `overrideProject`, project-file.ts `setProjectOverride`,
//! lib/yaml-file.ts `setYamlPath`): one override in a project's mesa.yaml set to its value read as
//! YAML (a git recipe as written), or removed, under `mesa.yaml.lock`, the file written back as
//! the `yaml` package's Document writes it (yaml.rs), comments kept. A setup, teardown or check
//! (the profile approves it as written, trust.ts) and what projects.rs's ProjectSchema leaves out
//! go to the original.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{Failure, fail, say_data, usage_error};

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
    let json = call.json;
    let name = call.one("project")?;
    let dotted = call.one("path")?;
    // outsideSession(): a window's session record that does not read throws; the original words it.
    crate::cloud_agent::caller(call)?;
    if let Err(code) = crate::projects::opened(call, name)? {
        return Some(code);
    }
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let dir = registry.iter().find(|e| e["name"] == name)?["path"].as_str()?;
    let file = Path::new(dir).join("mesa.yaml");
    // readProjectFile: a mesa.yaml that is gone or does not load is refused before any write.
    if !file.exists() {
        let message = format!("no mesa.yaml in {dir}; add one or run mesa register {dir} --create");
        return Some(fail(json, "not_found", &message));
    }
    let text = String::from_utf8(std::fs::read(&file).ok()?).ok()?;
    let loaded = match crate::yaml::read(&file, &text)? {
        Ok(input) => checked(&file, input)?,
        Err(failure) => Err(failure),
    };
    if let Err(failure) = loaded {
        return Some(failure.answer(json));
    }
    if !OVERRIDES.contains(&dotted) {
        let message = format!(
            "{dotted} is not a project override: {}",
            OVERRIDES.join(", ")
        );
        return Some(usage_error(json, &message));
    }
    if ["worktrees.setup", "worktrees.teardown", "check"].contains(&dotted) {
        return None;
    }
    let value = match call.one("value") {
        Some(text) => Some(override_value(dotted, text)?),
        None => None,
    };
    let keys: Vec<String> = dotted.split('.').map(String::from).collect();
    let mut next = set(&file, &keys, value.as_ref())?;
    // The old name would otherwise outlive a carry set or unset under the new one.
    if dotted == "worktrees.carry" && next.is_ok() {
        let old = ["worktrees".into(), "carryIgnoredDirectories".into()];
        next = set(&file, &old, None)?;
    }
    let next = match next {
        Ok(next) => next,
        Err(failure) => return Some(failure.answer(json)),
    };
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
    let data = json!({"project": name, "path": dotted, "value": shown, "receipt": null});
    Some(say_data(json, &data, &text))
}

/// projects.ts `overrideValue`: YAML, except a git recipe, kept as written unless it is a JSON
/// string.
fn override_value(dotted: &str, text: &str) -> Option<Value> {
    if !dotted.starts_with("git.") {
        return crate::yaml::parse(text);
    }
    Some(match crate::js_json::parse(text)? {
        Some(Value::String(read)) => Value::String(read),
        _ => Value::String(text.to_owned()),
    })
}

/// `parseWith(ProjectSchema, value, file)`: the project or its invalid_config; `None` for an
/// issue the original words.
fn checked(file: &Path, value: Value) -> Option<Result<Value, Failure>> {
    Some(match crate::projects::checked(value) {
        Ok(project) => Ok(project),
        Err(issues) => Err(crate::schema::invalid_config(
            &file.display().to_string(),
            &issues,
        )?),
    })
}

/// `setYamlPath(file, ProjectSchema, keys, value)`: under the lock, the file read, changed,
/// checked and written; the project after, or core's error.
fn set(file: &Path, keys: &[String], value: Option<&Value>) -> Option<Result<Value, Failure>> {
    let lock = PathBuf::from(format!("{}.lock", file.display()));
    let done = crate::state::waited(&lock, 400, 5, || {
        let text = String::from_utf8(std::fs::read(file).ok()?).ok()?;
        let mut doc = match crate::yaml::document(file, &text)? {
            Ok(doc) => doc,
            Err(failure) => return Some(Err(failure)),
        };
        doc.set(keys, value)?;
        let next = match checked(file, doc.value()?)? {
            Ok(next) => next,
            Err(failure) => return Some(Err(failure)),
        };
        let mode =
            std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(file).ok()?.permissions());
        crate::state::write_atomic(file, doc.text()?.as_bytes(), mode & 0o777)?;
        Some(Ok(next))
    })?;
    // withFileLock: mesa.yaml held by another mesa through its wait.
    done.unwrap_or_else(|()| {
        Some(Err(crate::state::locked_by(
            "mesa.yaml",
            &lock,
            "mesa.yaml",
        )))
    })
}
