//! Each attempt to spend a Codex reset credit (ADR-0038), in the profile's `usage-resets.json`:
//! written with a fresh id before the call and settled after. One Codex never answered is tried
//! again with its own id, Codex's idempotency key, so a retry never spends a second credit.

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::shared::state::{change_object, now_iso, now_ms};

/// How long an unanswered attempt is retried with its key: an hour.
const RETRY_MS: i64 = 60 * 60 * 1000;

/// The profile's attempts, the newest per agent.
pub fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("usage-resets.json")
}

/// The attempt to make: the unsettled one again, else a new one written now. Its id, and
/// whether it is a retry.
pub fn open(file: &Path) -> Option<(String, bool)> {
    change_object(file, |all| {
        // An unanswered attempt is retried with its key only while it is recent, so a new reset
        // days later is not read as the old one already applied.
        let unanswered = all.get("codex").filter(|a| {
            let at = a["at"].as_str().and_then(crate::shared::schema::iso_ms);
            a.get("outcome").is_none() && at.is_some_and(|at| now_ms() - at < RETRY_MS)
        });
        if let Some(id) = unanswered.and_then(|a| a["id"].as_str()) {
            return Some((id.to_owned(), true));
        }
        let id = crate::shared::state::uuid()?;
        all.insert("codex".into(), json!({"id": id, "at": now_iso()}));
        Some((id, false))
    })
}

/// The attempt `id` settled with `outcome`.
pub fn settle(file: &Path, id: &str, outcome: &str) {
    let _ = change_object(file, |all| {
        if let Some(a) = all.get_mut("codex").filter(|a| a["id"] == id) {
            a["outcome"] = json!(outcome);
            a["settledAt"] = json!(now_iso());
        }
        Some(())
    });
}
