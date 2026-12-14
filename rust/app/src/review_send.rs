//! sessions/input/reviews.ts `sendReview`: the one delivery owner for review feedback (a reply's
//! passage, a page element): the checked preview's id claimed as a pending `review` event, sent
//! through the guarded send (send.rs), then marked delivered, failed (nothing typed) or uncertain.
//! A pending or uncertain one is never sent again blindly.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::say_data;
use crate::send::Refused;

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
    crate::records::edit(dir, id, |record| {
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
    let data = match delivery(call, id, kind, checked)? {
        Ok(data) => data,
        Err(code) => return Some(code),
    };
    let status = data["status"].as_str().unwrap_or_default();
    let text = format!("{status} {noun} {} to {id}", &checked["id"].as_str()?[..12]);
    Some(say_data(call.json, &data, &text))
}

/// sendReview's ReviewDelivery, or the refusal it throws printed.
pub fn delivery(
    call: &Call,
    id: &str,
    kind: &str,
    checked: &Value,
) -> Option<Result<Value, ExitCode>> {
    let json = call.json;
    let key = checked["id"].as_str()?;
    let dir = crate::profile::path_of(call, "sessions");
    let dir = Path::new(&dir);
    let answer = |data: Value| Some(Ok(data));
    let uncertain =
        |reason: &str| json!({"id": key, "target": id, "status": "uncertain", "reason": reason});
    let record = crate::records::get(dir, id)?;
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
    pending.insert("at".into(), json!(crate::state::now_iso()));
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
            crate::js_json::truthy(v)
        };
        if given {
            pending.insert(k.into(), v.clone());
        }
    }
    pending.insert("status".into(), json!("pending"));
    let mut claimed = false;
    let mut concurrent = None;
    crate::records::edit(dir, id, |record| {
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
    })?;
    if !claimed {
        if concurrent == Some(json!("delivered")) {
            return answer(
                json!({"id": key, "target": id, "status": "delivered", "already": true}),
            );
        }
        return answer(uncertain(INSPECT));
    }
    let notes = checked.get("notes").filter(|n| !n.is_null());
    let done = match crate::send::sent(call, id, checked["prompt"].as_str()?, notes)? {
        Ok(done) => done,
        Err(Refused::Printed(code)) => return Some(Err(code)),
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
            // shortcut: a status that cannot be saved is reported only when core's words for it are known; rare.
            if !set_status(dir, id, key, status, Some(&failure.message)) {
                return None;
            }
            if blocked {
                return Some(Err(failure.answer(json)));
            }
            return answer(
                json!({"id": key, "target": id, "status": status, "reason": failure.message}),
            );
        }
    };
    if !set_status(dir, id, key, "delivered", None) {
        return None;
    }
    let mut data = json!({"id": key, "target": id, "status": "delivered", "sent": done.result,
        "receipt": done.receipt});
    if let Some(warning) = done.warning {
        data["warning"] = json!(warning);
    }
    answer(data)
}
