//! A provider can keep a conversation after its Mesa record is removed. Empty markers
//! keep that conversation and its reports private without storing any decision text.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::store;

fn marker(dir: &Path, kind: &str, id: &str) -> PathBuf {
    let key = crate::shared::hash::sha256(format!("{kind}:{id}").as_bytes());
    dir.join("private").join(key)
}

pub(crate) fn protected(dir: &Path, id: &str) -> bool {
    if marker(dir, "session", id).try_exists().unwrap_or(true) {
        return true;
    }
    // A moved record may arrive before this profile has a marker.
    match store::find(dir, id) {
        Some(Ok(Some(record))) if private(dir, &record) => {
            let _ = remember(dir, &record);
            true
        }
        Some(Ok(_)) => false,
        _ => true,
    }
}

pub(crate) fn private(dir: &Path, record: &Map<String, Value>) -> bool {
    record.contains_key("pinContext")
        || native(dir, record).is_some_and(|path| path.try_exists().unwrap_or(true))
}

fn native(dir: &Path, record: &Map<String, Value>) -> Option<PathBuf> {
    let id = record
        .get("agentSessionId")?
        .as_str()
        .filter(|s| !s.is_empty())?;
    Some(marker(dir, record.get("agent")?.as_str()?, id))
}

/// The native identity can arrive after a private fork or handoff starts.
pub(crate) fn remember(dir: &Path, record: &Map<String, Value>) -> Option<()> {
    if record.contains_key("pinContext") {
        std::os::unix::fs::DirBuilderExt::mode(std::fs::DirBuilder::new().recursive(true), 0o700)
            .create(dir.join("private"))
            .ok()?;
        let session = marker(dir, "session", record["id"].as_str()?);
        for path in native(dir, record).into_iter().chain([session]) {
            if !path.exists() {
                crate::shared::state::create_atomic(&path, b"", 0o600)?;
            }
        }
    }
    Some(())
}

pub(crate) fn protect(dir: &Path, id: &str) -> Option<()> {
    protect_with_lock(dir, id, None)
}

pub(crate) fn protect_with_lock(
    dir: &Path,
    id: &str,
    expected: Option<&Map<String, Value>>,
) -> Option<()> {
    let current = store::edit_with_lock(dir, id, expected.is_some(), |record| {
        if let Some(verified) = expected
            && (record.contains_key("endedAt")
                || [
                    "agent",
                    "agentSessionId",
                    "project",
                    "kind",
                    "bot",
                    "resumedFrom",
                    "handoffFrom",
                    "parent",
                    "forkOf",
                ]
                .iter()
                .any(|k| record.get(*k) != verified.get(*k)))
        {
            return false;
        }
        if record.contains_key("fromShare")
            || record
                .get("permissionMode")
                .is_some_and(|m| m == crate::agents::permission_modes::SHARED)
        {
            return false;
        }
        record.entry("pinContext").or_insert(json!("private"));
        true
    })?;
    remember(dir, &current)
}
