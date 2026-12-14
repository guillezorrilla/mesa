//! packages/core/src/phone/serve/queue.ts `phoneQueue`: the phone's replies to busy sessions,
//! held in the profile's `phone-queue.json` until each turn ends (CONTEXT.md, Queued message).

use std::path::Path;

use serde_json::{Map, Value};

/// `all`: every held message, oldest first, as QueueSchema reads it (unknown keys stripped,
/// `yes` false when absent); none without a file.
/// shortcut: a file that does not read gives one message, not zod's issue list; write it out
/// as schema.rs does if a broken queue file shows up.
pub fn all(file: &Path) -> Result<Vec<Value>, String> {
    let invalid = || format!("{}: phone queue is invalid", file.display());
    let Some(read) = crate::state::read_json(file) else {
        return Err(format!("{}: phone queue is not valid JSON", file.display()));
    };
    let Some(read) = read else {
        return Ok(Vec::new());
    };
    let held = read.as_array().ok_or_else(invalid)?;
    held.iter()
        .map(|m| {
            let mut out = Map::new();
            for k in ["id", "text", "at"] {
                out.insert(
                    k.into(),
                    Value::String(m[k].as_str().ok_or_else(invalid)?.into()),
                );
            }
            match &m["error"] {
                Value::Null if m.get("error").is_none() => {}
                Value::String(e) => {
                    out.insert("error".into(), Value::String(e.clone()));
                }
                _ => return Err(invalid()),
            }
            out.insert(
                "session".into(),
                Value::String(m["session"].as_str().ok_or_else(invalid)?.into()),
            );
            let yes = match m.get("yes") {
                None => false,
                Some(v) => v.as_bool().ok_or_else(invalid)?,
            };
            out.insert("yes".into(), Value::Bool(yes));
            Ok(Value::Object(out))
        })
        .collect()
}
