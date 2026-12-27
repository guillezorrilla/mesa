//! The profile a call runs in, as `createContext` finds its files: `--profile`, else MESA_PROFILE,
//! else `default`, under HOME (node's `homedir()`; an unset or empty HOME goes to the original).

use profile_paths::port;
use serde_json::json;

use crate::cli::dispatch::Call;

/// The profile's name: `resolveProfileName` (a MESA_PROFILE that is not UTF-8 read as node reads it).
pub fn current(call: &Call) -> String {
    let env = match std::env::var_os("MESA_PROFILE") {
        None => json!({}),
        Some(name) => json!({ "MESA_PROFILE": name.to_string_lossy() }),
    };
    let flag = call.values.value("profile").map(str::to_owned);
    port::resolve_profile_name(flag, env).unwrap_or_else(|_| "default".to_owned())
}

/// One of `profilePaths`' paths, by its key (`sessions`, `tasks`), under node's `homedir()`:
/// HOME, else the account's home.
pub fn path_of(call: &Call, key: &str) -> String {
    let paths = port::profile_paths(home(), current(call)).unwrap_or_default();
    // Every key profilePaths has is a string; a key it lacks is this binary's bug.
    paths[key].as_str().unwrap_or_default().to_owned()
}

/// `os.homedir()`: HOME when set, else the account's home folder.
pub fn home() -> String {
    std::env::var("HOME")
        .ok()
        .filter(|h| !h.is_empty())
        .or_else(|| std::env::home_dir().map(|h| h.to_string_lossy().into_owned()))
        .unwrap_or_default()
}

/// `current` for callers that still take an Option.
pub fn name(call: &Call) -> Option<String> {
    Some(current(call))
}

/// `path_of` for callers that still take an Option.
pub fn path(call: &Call, key: &str) -> Option<String> {
    Some(path_of(call, key))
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

/// Refuses what only a person may do when a Mesa window runs it.
pub(crate) fn person_only(what: &str) -> Result<(), crate::cli::output::Failure> {
    window_id().map_or(Ok(()), |_| {
        let message = format!(
            "{what} is a person's to do: from the app, or a terminal outside a Mesa session"
        );
        Err(crate::cli::output::Failure::usage(message))
    })
}

/// The agent this runs for: its Mesa session's id, or `claude` in Claude Code's own shell outside
/// Mesa. None for a person.
pub(crate) fn agent() -> Option<String> {
    let claude = || std::env::var_os("CLAUDECODE").is_some_and(|v| !v.is_empty());
    window_id().or_else(|| claude().then(|| "claude".to_owned()))
}

/// A local excerpt is for the person, including when no Mesa window is set.
pub(crate) fn agent_shell() -> bool {
    agent().is_some()
        || ["CODEX_SANDBOX", "CODEX_THREAD_ID"]
            .iter()
            .any(|name| std::env::var_os(name).is_some_and(|v| !v.is_empty()))
}

/// The Mesa session id a window's environment names, if any (`windowId` in sessions/window/caller.ts).
pub fn window_id() -> Option<String> {
    std::env::var("MESA_SESSION_ID")
        .ok()
        .filter(|id| !id.is_empty())
}
