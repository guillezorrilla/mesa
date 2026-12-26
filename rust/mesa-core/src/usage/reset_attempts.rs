//! Each attempt to spend a Codex reset credit (ADR-0038), in the profile's `usage-resets.json`:
//! written with a fresh id before the call and settled after. One whose outcome is unknown stays
//! open and is tried again with its own id, Codex's idempotency key, however late: a retry never
//! spends a second credit, and one whose first try did spend reads `already-applied`.

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::shared::state::{change_object, now_iso};

/// The profile's attempts, the newest per agent.
pub fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("usage-resets.json")
}

/// The attempt to make: the open one again, marked `retried`, else a new one written now. Its
/// id, and whether it is a retry.
pub fn open(file: &Path) -> Option<(String, bool)> {
    change_object(file, |all| {
        if let Some(open) = all.get_mut("codex").filter(|a| a.get("outcome").is_none())
            && let Some(id) = open["id"].as_str().map(str::to_owned)
        {
            open["retried"] = json!(true);
            return Some((id, true));
        }
        let id = crate::shared::state::uuid()?;
        all.insert("codex".into(), json!({"id": id, "at": now_iso()}));
        Some((id, false))
    })
}

/// Settles the attempt `id` as `failed`, its only try having spent nothing: whether it did. One
/// that was tried before stays open, as that try may have spent the credit.
pub fn settle_unspent(file: &Path, id: &str) -> bool {
    change_object(file, |all| {
        let only = all
            .get_mut("codex")
            .filter(|a| a["id"] == id && a.get("retried").is_none())?;
        only["outcome"] = json!("failed");
        only["settledAt"] = json!(now_iso());
        Some(())
    })
    .is_some()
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
