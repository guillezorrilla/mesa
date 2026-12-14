//! Typing Mesa's own news into a session only while it is idle, with a decision receipt holding
//! Faro's placement (sessions/input/idle-delivery.ts `idlePlacement`, `deliverIdle`).

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::send::Refused;

/// The board's Faro placement of a row: its state answer's probabilities, and the Decision.
pub struct Placement {
    pub probabilities: Value,
    pub decision: Value,
}

/// What a delivery's receipt says (`deliverIdle`'s `what`).
pub struct What {
    pub summary: String,
    pub inputs: Value,
    pub prompt: String,
}

/// `{session, state, confidence}` of a row as the board placed it.
fn placed(row: &Value) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("session".into(), row["id"].clone());
    m.insert("state".into(), row["lastState"]["state"].clone());
    m.insert("confidence".into(), row["lastState"]["confidence"].clone());
    m
}

/// `idlePlacement`: the placement to type into `row` with, or the `waiting` delivery to report:
/// a session not idle, idle under `threshold`, or idle with no Faro placement is never typed into.
pub fn idle_placement(
    row: &Value,
    threshold: f64,
) -> Option<Result<Placement, Map<String, Value>>> {
    let answer = row["decision"]["answers"]
        .as_array()
        .and_then(|a| a.iter().find(|a| a["id"] == "state"));
    let placement = match answer {
        Some(a) if a["kind"] == "Choice" && row["decision"].is_object() => Some(Placement {
            probabilities: a["probabilities"].clone(),
            decision: row["decision"].clone(),
        }),
        _ => None,
    };
    let state = row["lastState"]["state"].as_str()?;
    let confidence = row["lastState"]["confidence"].as_f64()?;
    if let Some(p) = placement
        .as_ref()
        .filter(|_| state == "idle" && confidence >= threshold)
    {
        return Some(Ok(Placement {
            probabilities: p.probabilities.clone(),
            decision: p.decision.clone(),
        }));
    }
    let mut waiting = Map::new();
    waiting.insert("session".into(), row["id"].clone());
    waiting.insert("status".into(), json!("waiting"));
    waiting.insert("state".into(), json!(state));
    waiting.insert("confidence".into(), row["lastState"]["confidence"].clone());
    if state == "idle" {
        let reason = match placement {
            Some(_) => format!(
                "idle at confidence {}, under decisions.threshold {}",
                crate::js_json::number_text(confidence),
                crate::js_json::number_text(threshold)
            ),
            None => "idle with no Faro placement".to_owned(),
        };
        waiting.insert("reason".into(), json!(reason));
    }
    Some(Err(waiting))
}

/// `deliverIdle`: `what.prompt` typed into an idle session as from Mesa (no sender header), with a
/// decision receipt of the placement's state, confidence and probabilities; `failed` is the only
/// outcome that typed nothing.
pub fn deliver_idle(
    call: &Call,
    row: &Value,
    placement: &Placement,
    what: What,
) -> Option<Map<String, Value>> {
    let id = row["id"].as_str()?;
    let flags = crate::send::Flags {
        force: false,
        yes: false,
        from: None,
        no_from: true,
        asks: true,
    };
    let mut out = placed(row);
    match crate::send::sent_with(call, id, &what.prompt, None, flags)? {
        Ok(sent) => {
            let outputs = json!({
                "chars": sent.result["chars"],
                "state": row["lastState"]["state"],
                "confidence": row["lastState"]["confidence"],
                "probabilities": placement.probabilities,
            });
            let action = crate::receipt_write::Action {
                kind_type: "action",
                kind: "decision",
                summary: what.summary,
                project: row["project"].as_str().map(str::to_owned),
                session: Some(id.to_owned()),
                decisions: crate::receipt_write::decision_entries(&placement.decision),
                inputs: what.inputs,
                outputs,
                ..Default::default()
            };
            let (receipt, written) = crate::receipt_write::record(call, action)?;
            let warning = crate::launch::join_warnings(sent.warning, written);
            out.insert("status".into(), json!("delivered"));
            out.insert("receipt".into(), receipt);
            if let Some(w) = warning {
                out.insert("warning".into(), json!(w));
            }
        }
        // A view that could not open has answered already: the original's, which is never reached
        // for a session in a live window (the caller sends only to those).
        Err(Refused::Printed(_)) => return None,
        Err(Refused::Failed(f)) => {
            let typed_nothing = f.code == "usage"
                || (f.code == "not_found"
                    && f.details.as_ref().is_some_and(|d| d["safeNoSend"] == true));
            let status = match f.code {
                "guardrail_blocked" => "blocked",
                _ if typed_nothing => "failed",
                _ => "uncertain",
            };
            out.insert("status".into(), json!(status));
            out.insert("reason".into(), json!(f.message));
        }
    }
    Some(out)
}
