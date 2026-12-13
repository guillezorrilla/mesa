//! `mesa pr-events` (pr-events/pr-event-delivery.ts `prEventsService`). `--deliver` with
//! `sessions.prEvents` off is its usage error. The list answers while the board has nothing to
//! watch: no session records, so no gh reads; its look still runs the agent listing and keeps it
//! in `sessions/listing.json` (agents/kept-listing.ts), which this answers only while that listing
//! is provably empty (no `claude` on PATH, no Codex rollouts). The rest goes to the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use crate::dispatch::Call;
use crate::output::{say_data, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    if call.values.given("deliver") {
        return match crate::config::open(call)? {
            Err(code) => Some(code),
            Ok(config) if config["sessions"]["prEvents"] == false => Some(usage_error(
                call.json,
                "PR events are off; turn them on with mesa config set sessions.prEvents true",
            )),
            Ok(_) => None,
        };
    }
    let config = crate::config::load(Path::new(&crate::profile::path(call, "config")?))??;
    let enabled = config["sessions"]["prEvents"].as_bool()?;
    // The ledger is read on every scan; a file there is left to the original to judge.
    if Path::new(&crate::profile::path(call, "prEvents")?).exists() {
        return None;
    }
    if !empty_board(call)? {
        return None;
    }
    let gh = crate::cli_state::cli_state("gh", &["auth", "status"])?;
    keep_empty_listing(call)?;
    let line = match gh["state"].as_str()? {
        "ready" => format!("gh: ready ({})", gh["version"].as_str()?),
        "unauthenticated" => "gh: not logged in; run gh auth login".to_owned(),
        "missing" => "gh: not installed".to_owned(),
        _ => format!("gh: unavailable ({})", gh["reason"].as_str()?),
    };
    let on = if enabled {
        "on"
    } else {
        "off (sessions.prEvents)"
    };
    let data = json!({"enabled": enabled, "gh": gh, "events": [], "problems": []});
    Some(say_data(
        call.json,
        &data,
        &format!("{line}; forwarding {on}"),
    ))
}

/// Whether a look at the board (`sessions.list`) sees nothing: no session record and an agent
/// listing that is provably empty; `keep_empty_listing` then writes what the look keeps.
pub fn empty_board(call: &Call) -> Option<bool> {
    let sessions = crate::profile::path(call, "sessions")?;
    Some(!has_record(Path::new(&sessions))? && listing_empty()?)
}

/// keptListing of an empty look: into sessions/ only when it exists.
pub fn keep_empty_listing(call: &Call) -> Option<()> {
    if Path::new(&crate::profile::path(call, "sessions")?).is_dir() {
        let kept = json!({"at": crate::state::now_iso(), "processes": []});
        let listing = crate::profile::path(call, "listing")?;
        let _ =
            crate::state::write_atomic(Path::new(&listing), format!("{kept}\n").as_bytes(), 0o600);
    }
    Some(())
}

/// Whether the session store holds a record file (`RECORD_FILE`, `<8 of [0-9a-z]>.json`);
/// `None` when the folder cannot be read.
fn has_record(dir: &Path) -> Option<bool> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(false),
        Err(_) => return None,
    };
    for entry in entries {
        let entry = entry.ok()?;
        let name = entry.file_name();
        let name = name.to_str()?;
        let id = name.strip_suffix(".json").unwrap_or_default();
        let is_id = id.len() == 8
            && id
                .bytes()
                .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase());
        if is_id && entry.file_type().ok()?.is_file() {
            return Some(true);
        }
    }
    Some(false)
}

/// `listAgentProcesses` lists nothing: Claude Code's `claude agents` cannot start (not on PATH)
/// and Codex has no rollout under `$CODEX_HOME/sessions`; antigravity lists none.
fn listing_empty() -> Option<bool> {
    if crate::which::on_path("claude") {
        return Some(false);
    }
    let codex = match std::env::var("CODEX_HOME").ok().filter(|h| !h.is_empty()) {
        Some(home) => home,
        None => format!(
            "{}/.codex",
            std::env::var("HOME").ok().filter(|h| !h.is_empty())?
        ),
    };
    Some(!crate::fresh::has_files(
        &Path::new(&codex).join("sessions"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_record_files_count() {
        let dir = std::env::temp_dir().join(format!("mesa-pr-events-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("logs")).unwrap();
        std::fs::write(dir.join("listing.json"), "{}").unwrap();
        std::fs::write(dir.join("ABCDEFGH.json"), "{}").unwrap();
        assert_eq!(has_record(&dir), Some(false));
        std::fs::write(dir.join("ab12cd34.json"), "{}").unwrap();
        assert_eq!(has_record(&dir), Some(true));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(has_record(&dir), Some(false));
    }
}
