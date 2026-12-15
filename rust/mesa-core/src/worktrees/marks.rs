//! What Mesa keeps about a linked worktree that Git does not, by its path in the profile's
//! worktree-marks.json: whether the person pinned it (`mesa worktrees pin`, `unpin`), which keeps
//! it out of every cleanup.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};

fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("worktree-marks.json")
}

/// Every marked worktree's marks by path; a file that does not read is an error, as a pin it
/// holds must not be lost.
pub(crate) fn read(call: &Call) -> Result<Map<String, Value>, Failure> {
    let file = file(call);
    match crate::shared::state::read_json(&file) {
        Some(None) => Ok(Map::new()),
        Some(Some(Value::Object(marks))) => Ok(marks),
        _ => Err(Failure::new(
            "invalid_config",
            format!("{} does not read; fix or delete it", file.display()),
        )),
    }
}

/// `path`'s mark `key` set to `value`, or removed; a worktree with no marks left is dropped.
fn set(call: &Call, path: &str, key: &str, value: Option<Value>) -> Result<(), Failure> {
    read(call)?;
    let file = file(call);
    crate::shared::state::change_object(&file, |marks| {
        let mut own = marks
            .get(path)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        match value {
            Some(v) => own.insert(key.into(), v),
            None => own.remove(key),
        };
        if own.is_empty() {
            marks.remove(path);
        } else {
            marks.insert(path.into(), Value::Object(own));
        }
        Some(())
    })
    .ok_or_else(|| crate::profile::fresh::unchanged(&file))
}

/// The marks of a worktree that is gone, dropped: a new one at its path starts with none.
pub(crate) fn forget(call: &Call, path: &str) {
    if read(call).is_ok_and(|marks| marks.contains_key(path)) {
        let _ = crate::shared::state::change_object(&file(call), |marks| {
            marks.remove(path).map(|_| ())
        });
    }
}

/// `worktrees pin` and `unpin`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(mark(call).unwrap_or_else(|code| code))
}

fn mark(call: &Call) -> Result<ExitCode, ExitCode> {
    let (json, project) = (call.json, call.arg("project"));
    crate::profile::config::loaded(call)?;
    let registry = crate::receipts::record_scope::registry(call).map_err(|f| f.answer(json))?;
    let resolve = |selected| {
        crate::git::command::resolve_checkout(&registry, project, selected)
            .map_err(|failed| failed.print(json))
    };
    let path = resolve(Some(call.arg("checkout")))?;
    if path == resolve(None)? {
        return Err(usage_error(
            json,
            "the main checkout is never removed; name a linked worktree",
        ));
    }
    let pinned = call.name == "worktrees pin";
    set(call, &path, "pinned", pinned.then_some(json!(true))).map_err(|f| f.answer(json))?;
    let text = format!("{} {path}", if pinned { "pinned" } else { "unpinned" });
    Ok(say_data(
        json,
        &json!({"project": project, "path": path, "pinned": pinned}),
        &text,
    ))
}
