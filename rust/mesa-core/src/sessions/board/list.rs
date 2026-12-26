//! A board look (sessions/service/board.ts's boardLook, board/board.ts's listSessions) of a
//! profile with no session record: no window or record to merge, so its rows would be the agent
//! listing's foreign sessions alone. Answered only when that listing is empty as well, and then it
//! keeps the listing in `sessions/listing.json` as agents/kept-listing.ts does. A record file, a
//! listed session (Claude Code's `claude agents`, a Codex rollout written lately), or a registry,
//! `tasks.json` or `reports.json` the look could refuse is `None`, for the original.

use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::cli::dispatch::Call;

/// listSessions' rows when they are none: `Some(())` after the look's own write, `None` when
/// the original must look.
pub fn empty(call: &Call) -> Option<()> {
    // boardLook reads the registry before it looks; one that does not read fails the look.
    crate::projects::registry::registry(Path::new(&crate::profile::context::path(
        call, "registry",
    )?))?;
    let sessions = crate::profile::context::path(call, "sessions")?;
    if has_record_file(Path::new(&sessions))? || !nothing_listed()? {
        return None;
    }
    // withCrewNews reads both files eagerly (taskStore.peek, latestReports, askingChildren), and
    // either one that does not validate fails the look.
    let tasks = crate::profile::context::path(call, "tasks")?;
    crate::tasks::file::valid(crate::shared::state::read_json(Path::new(&tasks))?.as_ref())?;
    crate::sessions::board::crew_news::crew_reports(call)?.ok()?;
    // keptListing: the listing kept for the next look, only where sessions/ exists; a write that
    // fails costs that look a listing, not this one.
    let file = Path::new(&sessions).join("listing.json");
    if Path::new(&sessions).is_dir() {
        let text = format!(
            "{{\"at\":\"{}\",\"processes\":[]}}\n",
            crate::shared::state::now_iso()
        );
        let _ = crate::shared::state::write_atomic(&file, text.as_bytes(), 0o600);
    }
    Some(())
}

/// Whether `dir` holds a file the store would read as a record (`RECORD_FILE` in
/// sessions/record/store.ts); `None` when it cannot be listed.
fn has_record_file(dir: &Path) -> Option<bool> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(false),
        Err(_) => return None,
    };
    for entry in entries {
        let name = entry.ok()?.file_name();
        let name = name.to_str()?;
        if let Some(id) = name.strip_suffix(".json")
            && crate::profile::context::is_session_id(id)
        {
            return Some(true);
        }
    }
    Some(false)
}

/// listAgentProcesses for every agent, when it lists nothing: `Some(true)`; `Some(false)` or
/// `None` when a session may be listed.
pub(crate) fn nothing_listed() -> Option<bool> {
    Some(claude_lists_none()? && !codex_wrote_lately()?)
}

/// listClaudeProcesses: `claude agents --json --all`, 2 s at most; a run that fails, or output
/// that is not JSON, lists none. A list with anything in it, or a run that does not end or start
/// as node's would, is `false` or `None`.
fn claude_lists_none() -> Option<bool> {
    if !crate::shared::programs::which::on_path("claude") {
        return Some(true);
    }
    let ran = crate::shared::process::run("claude", &["agents", "--json", "--all"], 2)?;
    if !ran.ok {
        return Some(true);
    }
    Some(
        match serde_json::from_str::<serde_json::Value>(&ran.stdout) {
            Err(_) => true,
            Ok(serde_json::Value::Array(list)) => list.is_empty(),
            // Not a list: ListingSchema refuses it, which lists none.
            Ok(_) => true,
        },
    )
}

/// Whether `$CODEX_HOME/sessions` (else `~/.codex/sessions`) holds a rollout written in the
/// last 10 minutes (codex/listing.ts's RECENT_MS), which listCodexSessions may list. A folder that
/// cannot be read, or one nested past any Codex's, is `None`.
pub(crate) fn codex_wrote_lately() -> Option<bool> {
    let home = std::env::var("CODEX_HOME")
        .ok()
        .filter(|h| !h.is_empty())
        .or_else(|| {
            let home = std::env::var("HOME").ok()?;
            Some(format!("{home}/.codex"))
        })?;
    let since = SystemTime::now().checked_sub(Duration::from_secs(10 * 60))?;
    recent_rollout(&Path::new(&home).join("sessions"), since, 0)
}

fn recent_rollout(dir: &Path, since: SystemTime, depth: usize) -> Option<bool> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if depth == 0 && e.kind() == std::io::ErrorKind::NotFound => return Some(false),
        Err(_) => return None,
    };
    // Rollouts sit at <YYYY>/<MM>/<DD>/; deeper is not Codex's layout.
    if depth > 6 {
        return None;
    }
    for entry in entries {
        let path = entry.ok()?.path();
        let meta = std::fs::metadata(&path).ok()?;
        if meta.is_dir() {
            if recent_rollout(&path, since, depth + 1)? {
                return Some(true);
            }
            continue;
        }
        let name = path.file_name()?.to_str()?;
        if name.starts_with("rollout-")
            && name.ends_with(".jsonl")
            && meta.modified().ok()? >= since
        {
            return Some(true);
        }
    }
    Some(false)
}
