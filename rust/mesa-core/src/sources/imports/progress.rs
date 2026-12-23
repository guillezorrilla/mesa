//! sources/import-progress.ts: a project's running import, one file per project under the
//! profile's import-progress/, written as it moves and removed when it ends.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

fn file(dir: &Path, project: &str) -> PathBuf {
    dir.join(format!("{project}.json"))
}

/// `read`: a project's running import, or none (its file removed) when it does not read or
/// its process is gone.
pub fn read(dir: &Path, project: &str) -> Option<Option<Value>> {
    let file = file(dir, project);
    let Ok(text) = std::fs::read_to_string(&file) else {
        return (!file.exists()).then_some(None);
    };
    let parsed = crate::shared::formats::js_json::parse(&text)?;
    let whole = |v: &Value| {
        v.as_f64()
            .filter(|n| n.fract() == 0.0 && n.abs() <= 9_007_199_254_740_991.0)
    };
    let progress = parsed.filter(|p| {
        let Some(map) = p.as_object() else {
            return false;
        };
        let keys = ["pid", "startedAt", "phase", "done", "total"];
        map.keys().all(|k| keys.contains(&k.as_str()))
            && whole(&p["pid"]).is_some()
            && p["startedAt"].is_string()
            && (p["phase"] == "fetching" || p["phase"] == "notes")
            && whole(&p["done"]).is_some_and(|n| n >= 0.0)
            && whole(&p["total"]).is_some_and(|n| n >= 0.0)
    });
    if let Some(p) = progress
        && crate::shared::process::alive(whole(&p["pid"])?)
    {
        let n = |k: &str| json!(whole(&p[k]).map(|n| n as i64));
        return Some(Some(json!({
            "startedAt": p["startedAt"],
            "phase": p["phase"],
            "done": n("done"),
            "total": n("total"),
        })));
    }
    std::fs::remove_file(&file).ok()?;
    Some(None)
}

/// `track`'s `step`: where the import is, written whole with this process's pid.
pub fn write(
    dir: &Path,
    project: &str,
    started: &str,
    phase: &str,
    done: usize,
    total: usize,
) -> Option<()> {
    std::fs::create_dir_all(dir).ok()?;
    let step = json!({"pid": std::process::id(), "startedAt": started, "phase": phase, "done": done, "total": total});
    crate::shared::state::write_atomic(&file(dir, project), step.to_string().as_bytes(), 0o600)
}

/// `track`'s end: the file removed, whatever the import did.
pub fn clear(dir: &Path, project: &str) {
    let _ = std::fs::remove_file(file(dir, project));
}
