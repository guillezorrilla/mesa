//! What Mesa keeps about a linked worktree that Git does not, by its path in the profile's
//! worktree-marks.json: whether the person pinned it (`mesa worktrees pin`, `unpin`), which keeps
//! it out of every cleanup; and when it was last opened in the app (`mesa worktrees visit`) and
//! when a sweep last failed to remove it, each of which keeps a sweep away for a day.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};
use crate::shared::state::{iso, now_iso, now_ms};

pub(crate) const DAY_MS: i64 = 86_400_000;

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

/// Whether the person pinned `path`.
pub(crate) fn is_pinned(marks: &Map<String, Value>, path: &str) -> bool {
    marks.get(path).is_some_and(|mark| mark["pinned"] == true)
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
        // One removed outside Mesa leaves its marks behind; a pin waits for an unmounted disk.
        marks.retain(|path, own| own["pinned"] == true || Path::new(path).exists());
        Some(())
    })
    .ok_or_else(|| crate::profile::fresh::unchanged(&file))
}

/// Why a sweep leaves a worktree with these marks alone at `now`.
pub(crate) fn resting_at(mark: &Value, now: i64) -> Option<String> {
    let within = |key: &str| {
        crate::shared::formats::schema::iso_ms(mark[key].as_str()?).filter(|at| now - at < DAY_MS)
    };
    if let Some(at) = within("openedAt") {
        return Some(format!("it was opened at {}", iso(at)));
    }
    within("failedAt").map(|at| format!("removing it failed at {}", iso(at)))
}

/// `resting_at` now, of the marks as they are; marks that do not read keep it.
pub(crate) fn resting(call: &Call, path: &str) -> Option<String> {
    match read(call) {
        Ok(marks) => resting_at(marks.get(path)?, now_ms()),
        Err(f) => Some(f.message),
    }
}

/// A sweep could not remove `path`: it is left alone for a day, so a teardown that fails does
/// not run every hour.
pub(crate) fn failed(call: &Call, path: &str) {
    let _ = set(call, path, "failedAt", Some(json!(now_iso())));
}

/// The marks of a worktree that is gone, dropped: a new one at its path starts with none.
pub(crate) fn forget(call: &Call, path: &str) {
    if read(call).is_ok_and(|marks| marks.contains_key(path)) {
        let _ = crate::shared::state::change_object(&file(call), |marks| {
            marks.remove(path).map(|_| ())
        });
    }
}

/// `worktrees pin`, `unpin` and `visit`.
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
    if call.name == "worktrees visit" {
        let at = now_iso();
        set(call, &path, "openedAt", Some(json!(at))).map_err(|f| f.answer(json))?;
        return Ok(say_data(
            json,
            &json!({"project": project, "path": path, "openedAt": at}),
            &format!("opened {path}"),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worktree_opened_or_failed_within_a_day_rests() {
        let now = 1_800_000_000_000;
        let at = |key: &str, ago: i64| json!({key: iso(now - ago)});
        assert!(resting_at(&at("openedAt", DAY_MS - 1), now).is_some());
        assert_eq!(resting_at(&at("openedAt", DAY_MS), now), None);
        assert!(resting_at(&at("failedAt", 0), now).is_some());
        assert_eq!(resting_at(&at("failedAt", DAY_MS), now), None);
        assert_eq!(resting_at(&json!({"pinned": true}), now), None);
    }
}
