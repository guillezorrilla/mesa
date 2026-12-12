//! The profile's session records as doctor's `store.unreadable()` scans them (sessions/record/store.ts):
//! every `<id>.json` file in `sessions/`. A folder with none reads clean here; one with records is the
//! original's to read against its schema.

use std::path::Path;

use serde_json::{Value, json};

/// RECORD_FILE: `^[0-9a-z]{8}\.json$`.
fn is_record_file(name: &str) -> bool {
    name.len() == 13
        && name.ends_with(".json")
        && name[..8]
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

/// The record files in `dir` (none when it is absent); `None` when it does not list.
pub fn files(dir: &Path) -> Option<Vec<String>> {
    if !dir.exists() {
        return Some(Vec::new());
    }
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).ok()? {
        let entry = entry.ok()?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if entry.file_type().ok()?.is_file() && is_record_file(&name) {
            found.push(name);
        }
    }
    Some(found)
}

/// `sessionRecordsCheck`: none that fail to read.
pub fn check(dir: &str) -> Option<Value> {
    if !files(Path::new(dir))?.is_empty() {
        return None;
    }
    Some(json!({"name": "session records", "ok": true, "hint": ""}))
}
