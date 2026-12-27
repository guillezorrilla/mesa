//! A reply can quote private context. All records of the same transcript must stay private.

use std::path::Path;

use serde_json::{Map, Value, json};

use super::store;
use crate::cli::output::Failure;

fn aliases(dir: &Path, record: &Map<String, Value>) -> Result<Vec<Map<String, Value>>, Failure> {
    let Some(native) = record
        .get("agentSessionId")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    else {
        return Ok(Vec::new());
    };
    Ok(store::listed(dir)?
        .into_iter()
        .filter(|r| {
            r["id"] != record["id"]
                && r["agent"] == record["agent"]
                && r.get("agentSessionId").is_some_and(|id| id == native)
        })
        .collect())
}

pub(crate) fn private(dir: &Path, record: &Map<String, Value>) -> Result<bool, Failure> {
    Ok(record.contains_key("pinContext")
        || aliases(dir, record)?
            .iter()
            .any(|r| r.contains_key("pinContext")))
}

/// Mark each alias before disclosure, so removing a later resume cannot make an earlier one shareable.
pub(crate) fn protect(dir: &Path, id: &str) -> Option<()> {
    let record = store::get(dir, id)?;
    if record.contains_key("fromShare")
        || record
            .get("permissionMode")
            .is_some_and(|m| m == crate::agents::permission_modes::SHARED)
    {
        return None;
    }
    for r in aliases(dir, &record).ok()?.iter().chain([&record]) {
        if !r.contains_key("pinContext") {
            store::edit(dir, r["id"].as_str()?, |current| {
                current.entry("pinContext").or_insert(json!("private"));
                true
            })?;
        }
    }
    Some(())
}
