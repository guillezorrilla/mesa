//! The receipt a session's start wrote, marked as the session ends (sessions/record/session-receipt.ts
//! over receipts/store.ts `sessionReceipt` and `updateSessionReceipt`): ended, its status, and
//! what it did merged into its outputs, rewritten under the vault lock as `updateNote` writes it.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::receipts::Receipt;

/// ReceiptSchema's fields, in its order: a parsed receipt is written back in it.
const FIELDS: [&str; 16] = [
    "type",
    "kind",
    "id",
    "profile",
    "project",
    "session",
    "actor",
    "agent",
    "started",
    "ended",
    "status",
    "command",
    "decisions",
    "inputs",
    "outputs",
    "cost",
];

/// A session's opening receipt, found in the profile's vault.
pub struct Opening {
    pub vault: PathBuf,
    pub receipt: Receipt,
}

/// `sessionReceipt` from the profile's vault: `Some(None)` when the config, its vault, or the
/// receipt is not there (core's best-effort callers say nothing then); `None` for one this port
/// does not rewrite as core would.
pub fn opening(call: &Call, id: &str) -> Option<Option<Opening>> {
    let Some(config) = crate::config::load(Path::new(&crate::profile::path(call, "config")?))?
    else {
        return Some(None);
    };
    let vault = PathBuf::from(config["vault"].as_str()?);
    let receipts = crate::receipts::list(&vault)?;
    // The oldest: the receipt of the start, not a stop's or a send's own.
    let Some(receipt) = receipts.into_iter().rfind(|r| {
        r.fields.get("session").and_then(Value::as_str) == Some(id)
            && matches!(
                r.fields.get("type").and_then(Value::as_str),
                Some("session" | "skill")
            )
    }) else {
        return Some(None);
    };
    // shortcut: DecisionSchema would put a decision's keys in its own order; a receipt with
    // decisions is the original's to rewrite, until a session start keeps decisions.
    let decisions = receipt.fields.get("decisions");
    if decisions.is_some_and(|d| d.as_array().is_none_or(|d| !d.is_empty())) {
        return None;
    }
    Some(Some(Opening { vault, receipt }))
}

/// `endOf`: `failed` when the session failed, else `ok`, and its last state and event counts.
pub fn end_of(record: &Map<String, Value>) -> (&'static str, Map<String, Value>) {
    let status = if record["lastState"]["state"] == "failed" {
        "failed"
    } else {
        "ok"
    };
    let mut counts = Map::new();
    for e in record["events"].as_array().into_iter().flatten() {
        let kind = e["type"].as_str().unwrap_or_default().to_owned();
        let n = counts.get(&kind).and_then(Value::as_u64).unwrap_or(0);
        counts.insert(kind, json!(n + 1));
    }
    let mut outputs = Map::new();
    outputs.insert("lastState".into(), record["lastState"].clone());
    outputs.insert("events".into(), Value::Object(counts));
    (status, outputs)
}

/// `updateSessionReceipt` with the vault lock held: `ended` (an ISO time, written as the local
/// minute), `status`, `cost` when given, and `outputs` merged into the receipt's own. `None` when it does not
/// read or write here; core's callers only warn then, or say nothing.
pub fn update(
    opening: &Opening,
    ended: &str,
    status: &str,
    cost: Option<Value>,
    outputs: Map<String, Value>,
) -> Option<()> {
    let vault = &opening.vault;
    let path = &opening.receipt.path;
    let file = vault.join(path);
    // Read again under the lock: another end may have marked it.
    let text = std::fs::read_to_string(&file).ok()?;
    let receipt = crate::receipts::read(vault, path)?;
    let mut own = receipt.fields;
    own.insert(
        "ended".into(),
        json!(crate::local_time::at(crate::schema::iso_ms(ended)?)?.minute()),
    );
    own.insert("status".into(), json!(status));
    if let Some(cost) = cost {
        own.insert("cost".into(), cost);
    }
    let mut merged = match own.get("outputs") {
        Some(Value::Object(before)) => before.clone(),
        _ => Map::new(),
    };
    merged.extend(outputs);
    own.insert("outputs".into(), Value::Object(merged));
    own.entry("decisions").or_insert(json!([]));
    own.entry("inputs").or_insert(json!({}));
    let now = crate::local_time::at(crate::state::now_ms())?.minute();
    let before = crate::vault_list::frontmatter(&text)?;
    let mut fields = Map::new();
    fields.insert(
        "created".into(),
        before.get("created").cloned().unwrap_or(json!(now)),
    );
    fields.insert("updated".into(), json!(now));
    fields.insert("source".into(), json!("mesa"));
    for key in FIELDS {
        if let Some(value) = own.get(key) {
            fields.insert(key.into(), value.clone());
        }
    }
    let frontmatter =
        crate::yaml_out::document(&crate::js_json::as_js(&Value::Object(fields)), None)?;
    let next = format!("---\n{frontmatter}---\n{}", receipt.body);
    crate::state::write_atomic(&file, next.as_bytes(), 0o666)
}

/// `withVaultLock`: `f` holding the vault's `.mesa/lock`; `None` when it is held.
pub fn under_vault_lock<R>(vault: &Path, f: impl FnOnce() -> R) -> Option<R> {
    let mesa = vault.join(".mesa");
    std::fs::create_dir_all(&mesa).ok()?;
    crate::state::locked_at(&mesa.join("lock"), f)
}
