//! The profile a call runs in, as `createContext` finds its files: `--profile`, else MESA_PROFILE,
//! else `default`, under HOME (node's `homedir()`; an unset or empty HOME goes to the original).

use profile_paths::port;
use serde_json::{Value, json};

use crate::dispatch::Call;

/// The profile's name.
pub fn name(call: &Call) -> Option<String> {
    let env = match std::env::var_os("MESA_PROFILE") {
        None => json!({}),
        Some(name) => json!({ "MESA_PROFILE": name.into_string().ok()? }),
    };
    let flag = call.values.value("profile").map(str::to_owned);
    port::resolve_profile_name(flag, env).ok()
}

/// One of `profilePaths`' paths, by its key (`sessions`, `tasks`).
pub fn path(call: &Call, key: &str) -> Option<String> {
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let paths: Value = port::profile_paths(home, name(call)?).ok()?;
    Some(paths.get(key)?.as_str()?.to_owned())
}

/// `SESSION_ID_PATTERN` in core's sessions/record/id.ts: an 8-character Mesa session id.
pub fn is_session_id(id: &str) -> bool {
    id.len() == 8
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

/// `isForeignId` in core's sessions/record/record.ts: a foreign session's board row.
pub fn is_foreign_id(id: &str) -> bool {
    id.starts_with("ext-")
}

/// Whether session `id` has a record file to read (then the original reads it, or says why it
/// cannot); `None` when the profile cannot be found.
pub fn has_record(call: &Call, id: &str) -> Option<bool> {
    if is_foreign_id(id) || !is_session_id(id) {
        return Some(false);
    }
    let dir = path(call, "sessions")?;
    Some(
        std::path::Path::new(&dir)
            .join(format!("{id}.json"))
            .exists(),
    )
}

/// Whether the profile has no session record (`RECORD_FILE` in sessions/record/store.ts).
pub fn no_records(call: &Call) -> Option<bool> {
    let dir = path(call, "sessions")?;
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(true),
        Err(_) => return None,
    };
    for entry in entries {
        let entry = entry.ok()?;
        let name = entry.file_name();
        let name = name.to_str().unwrap_or_default();
        let record = name.strip_suffix(".json").is_some_and(is_session_id);
        if record && entry.file_type().ok()?.is_file() {
            return Some(false);
        }
    }
    Some(true)
}

/// The Mesa session id a window's environment names, if any (`windowId` in sessions/window/caller.ts).
pub fn window_id() -> Option<String> {
    std::env::var("MESA_SESSION_ID")
        .ok()
        .filter(|id| !id.is_empty())
}
