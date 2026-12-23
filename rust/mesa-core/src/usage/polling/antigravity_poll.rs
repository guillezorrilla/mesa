//! When Antigravity's Plan limits are read (usage/polling/antigravity_limits.rs) into the profile's
//! `usage-limits.json`: on the app's poll at most every 5 minutes, on a refresh, and by one call at
//! a time.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::usage::polling::antigravity_limits::READ_S;
use crate::usage::polling::provider_poll::{FRESH_MS, READ_RECENTLY, outcome};

const AGENT: &str = "antigravity";
/// A lock older than this belongs to a read that died; the next read takes it.
const LOCK_MS: i64 = (READ_S as i64 + 30) * 1000;

/// Why `config` keeps Antigravity from being read in the background, if it does.
pub fn off(config: &Value) -> Option<&'static str> {
    if config["usage"]["limits"][AGENT] == "off" {
        return Some("usage.limits.antigravity is off");
    }
    config["appearance"]["statusBarHidden"]
        .as_array()
        .is_some_and(|hidden| hidden.iter().any(|agent| agent == AGENT))
        .then_some("its status bar chip is hidden")
}

/// The lock a read holds beside `file` (usage-limits.json) while agy runs.
fn lock_of(file: &Path) -> PathBuf {
    file.with_extension("antigravity.lock")
}

/// True while another call reads Antigravity.
pub fn loading(file: &Path) -> bool {
    let age = std::fs::metadata(lock_of(file))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok());
    age.is_some_and(|age| (age.as_millis() as i64) < LOCK_MS)
}

/// Reads Antigravity into `file` when `forced` (`--refresh`), or when `on` and its newest
/// reading (or failed read) is 5 minutes old and did not ask to sign in, unless another call is
/// reading it. What happened.
pub fn keep_fresh(file: &Path, on: bool, forced: bool) -> Value {
    let readings = crate::shared::state::read_object(file);
    let last = readings.get(AGENT);
    let at = last
        .and_then(|r| r["triedAt"].as_str().or(r["at"].as_str()))
        .and_then(crate::shared::formats::schema::iso_ms);
    let due = at.is_none_or(|at| crate::shared::state::now_ms() - at >= FRESH_MS);
    let held =
        last.is_some_and(|r| r["status"] == "not-signed-in" || r["triedStatus"] == "not-signed-in");
    if !forced && held {
        return outcome(AGENT, Some("agy is not signed in; refresh to try again"));
    }
    if !(forced || on && due) {
        return outcome(AGENT, Some(READ_RECENTLY));
    }
    let lock = lock_of(file);
    if !loading(file) {
        let _ = std::fs::remove_file(&lock);
    }
    if crate::shared::state::create_atomic(&lock, b"", 0o600) != Some(true) {
        return outcome(AGENT, Some("another call is reading it"));
    }
    let result = crate::usage::polling::antigravity_limits::read(&std::env::temp_dir());
    let failed = result.as_ref().err().map(|(_, reason)| reason.clone());
    let reading =
        result.unwrap_or_else(|(status, reason)| json!({"status": status, "reason": reason}));
    crate::usage::limits::plan_limits::record(file, AGENT, reading, "agy /usage", None);
    let _ = std::fs::remove_file(&lock);
    outcome(AGENT, failed.as_deref())
}
