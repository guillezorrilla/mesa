//! sessions/input/reviews.ts `sendReview`: the one delivery owner for review feedback (a reply's
//! passage, a page element): the checked preview's id claimed as a pending `review` event, sent
//! through the guarded send (sessions/input/send.rs), then marked delivered, failed (nothing typed) or uncertain.
//! A pending or uncertain one is never sent again blindly.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::sessions::input::send::Refused;

const INSPECT: &str = "Inspect the session before another send";

/// The review events of record `r` with id `key`.
fn found<'a>(r: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    r.get("events")?
        .as_array()?
        .iter()
        .find(|e| e["type"] == "review" && e["id"] == key)
}

/// `setStatus`: the review's status (and reason) under the record's lock.
fn set_status(dir: &Path, id: &str, key: &str, status: &str, reason: Option<&str>) -> bool {
    crate::sessions::record::store::edit(dir, id, |record| {
        if let Some(events) = record.get_mut("events").and_then(Value::as_array_mut) {
            for e in events
                .iter_mut()
                .filter(|e| e["type"] == "review" && e["id"] == key)
            {
                e["status"] = json!(status);
                if let Some(reason) = reason {
                    e["reason"] = json!(reason);
                }
            }
        }
        true
    })
    .is_some()
}

/// sendReview of `checked` (a ReviewPreview) to session `id` as a `kind` review, printed with
/// `noun` (`response review`, `browser annotation`).
pub fn send(call: &Call, id: &str, kind: &str, checked: &Value, noun: &str) -> Option<ExitCode> {
    let data = match delivered(call, id, kind, checked) {
        Ok(data) => data,
        Err(code) => return Some(code),
    };
    let status = data["status"].as_str().unwrap_or_default();
    // `id.slice(0, 12)`.
    let short: String = checked["id"]
        .as_str()
        .unwrap_or_default()
        .chars()
        .take(12)
        .collect();
    let text = format!("{status} {noun} {short} to {id}");
    Some(say_data(call.json, &data, &text))
}

/// sendReview's ReviewDelivery, or the refusal it throws printed.
pub fn delivery(
    call: &Call,
    id: &str,
    kind: &str,
    checked: &Value,
) -> Option<Result<Value, ExitCode>> {
    Some(delivered(call, id, kind, checked))
}

/// `delivery` as a Result.
fn delivered(call: &Call, id: &str, kind: &str, checked: &Value) -> Result<Value, ExitCode> {
    let json = call.json;
    // A checked ReviewPreview always has its id.
    let key = checked["id"].as_str().unwrap_or_default();
    let dir = crate::profile::context::path_of(call, "sessions");
    let dir = Path::new(&dir);
    let file = dir.join(format!("{id}.json"));
    let answer = |data: Value| Ok(data);
    let uncertain =
        |reason: &str| json!({"id": key, "target": id, "status": "uncertain", "reason": reason});
    // The caller found the record, so one that is not got here does not read.
    let Some(record) = crate::sessions::record::store::get(dir, id) else {
        return Err(crate::profile::fresh::unread(&file).answer(json));
    };
    match found(&record, key).and_then(|e| e["status"].as_str()) {
        Some("delivered") => {
            return answer(
                json!({"id": key, "target": id, "status": "delivered", "already": true}),
            );
        }
        Some("pending" | "uncertain") => return answer(uncertain(INSPECT)),
        _ => {}
    }
    // The pending event, its keys in the schema's order as the store writes them.
    let mut pending = Map::new();
    pending.insert("type".into(), json!("review"));
    pending.insert("at".into(), json!(crate::shared::state::now_iso()));
    for k in ["id", "source", "revision", "passage", "comment"] {
        pending.insert(k.into(), checked[k].clone());
    }
    pending.insert("kind".into(), json!(kind));
    for k in [
        "notes", "path", "baseKind", "base", "staged", "url", "selector",
    ] {
        let v = &checked[k];
        let given = if k == "staged" || k == "notes" {
            !v.is_null()
        } else {
            crate::shared::formats::js_json::truthy(v)
        };
        if given {
            pending.insert(k.into(), v.clone());
        }
    }
    pending.insert("status".into(), json!("pending"));
    let mut claimed = false;
    let mut concurrent = None;
    crate::sessions::record::store::edit(dir, id, |record| {
        let Some(events) = record.get_mut("events").and_then(Value::as_array_mut) else {
            return false;
        };
        let index = events
            .iter()
            .position(|e| e["type"] == "review" && e["id"] == key);
        if let Some(found) = index
            .map(|i| &events[i])
            .filter(|e| e["status"] != "failed")
        {
            concurrent = Some(found["status"].clone());
            return true;
        }
        claimed = true;
        match index {
            Some(i) => events[i] = Value::Object(pending),
            None => events.push(Value::Object(pending)),
        }
        true
    })
    .ok_or_else(|| crate::profile::fresh::unchanged(&file).answer(json))?;
    if !claimed {
        if concurrent == Some(json!("delivered")) {
            return answer(
                json!({"id": key, "target": id, "status": "delivered", "already": true}),
            );
        }
        return answer(uncertain(INSPECT));
    }
    let notes = checked.get("notes").filter(|n| !n.is_null());
    let prompt = checked["prompt"].as_str().unwrap_or_default();
    let Some(sent) = crate::sessions::input::send::sent(call, id, prompt, notes) else {
        // A send this binary does not make types nothing: the claim is given back (failed),
        // so the review may be sent again.
        let reason = "the send did not start; nothing was typed";
        if !set_status(dir, id, key, "failed", Some(reason)) {
            return Err(crate::profile::fresh::unchanged(&file).answer(json));
        }
        return Err(crate::cli::output::fail(json, "internal", reason));
    };
    let done = match sent {
        Ok(done) => done,
        Err(Refused::Failed(failure)) => {
            let blocked = failure.code == "guardrail_blocked";
            let safe_no_send = failure
                .details
                .as_ref()
                .is_some_and(|d| d["safeNoSend"] == true);
            // typedNothing: refused before anything was typed.
            let safe =
                blocked || failure.code == "usage" || (failure.code == "not_found" && safe_no_send);
            let status = if safe { "failed" } else { "uncertain" };
            if !set_status(dir, id, key, status, Some(&failure.message)) {
                return Err(crate::profile::fresh::unchanged(&file).answer(json));
            }
            if blocked {
                return Err(failure.answer(json));
            }
            return answer(
                json!({"id": key, "target": id, "status": status, "reason": failure.message}),
            );
        }
    };
    if !set_status(dir, id, key, "delivered", None) {
        return Err(crate::profile::fresh::unchanged(&file).answer(json));
    }
    let mut data = json!({"id": key, "target": id, "status": "delivered", "sent": done.result,
        "receipt": done.receipt});
    if let Some(warning) = done.warning {
        data["warning"] = json!(warning);
    }
    answer(data)
}
