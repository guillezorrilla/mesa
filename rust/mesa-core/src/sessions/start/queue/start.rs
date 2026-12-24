//! end-signals.ts `startQueue` for one session over (`startAfter`): each queued session waiting on
//! it started (sessions/start/queue/force_start.rs `start_queued`), with its guardrail receipt; a start that fails is a
//! warning, never a failed caller.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::sessions::start::launch::{Ctx, Refusal};
use crate::sessions::start::queue::force_start::{Prepared, prepare, start_queued};

/// A queued session due to start, and what its start settled before anything was written.
pub struct Due {
    queued: Map<String, Value>,
    prepared: Result<Prepared, Refusal>,
}

/// `dueToStart` for `after == id`, each prepared: `None` when a record does not read, or a start
/// could not be prepared.
pub fn plan(call: &Call, ctx: &Ctx, id: &str) -> Option<Vec<Due>> {
    // They stay queued until somebody signs in.
    if crate::signin::may_work().is_err() {
        return Some(Vec::new());
    }
    let (records, unreadable) = crate::sessions::record::store::scan(Path::new(&ctx.sessions))?;
    if unreadable > 0 {
        return None;
    }
    let now = crate::shared::state::now_ms();
    let mut due = Vec::new();
    for queued in records {
        let startable = queued["lastState"]["state"] == "queued"
            && queued.get("pending").is_some()
            && match queued["pending"]["claimedAt"].as_str() {
                None => true,
                Some(at) => now - crate::shared::formats::schema::iso_ms(at)? >= 30_000,
            };
        if queued.get("after").and_then(Value::as_str) != Some(id) || !startable {
            continue;
        }
        let project = queued.get("project")?.as_str()?.to_owned();
        let agent = queued.get("agent")?.as_str()?.to_owned();
        let prepared = prepare(call, ctx, &queued, &project, &agent)?;
        due.push(Due { queued, prepared });
    }
    Some(due)
}

/// Starts what `plan` found due: whether one started, and the warnings.
pub fn start(call: &Call, ctx: &Ctx, due: Vec<Due>) -> (bool, Option<String>) {
    let mut started = false;
    let mut warning = None;
    for Due { queued, prepared } in due {
        let Some(id) = queued.get("id").and_then(Value::as_str).map(str::to_owned) else {
            continue;
        };
        let after = queued.get("after").and_then(Value::as_str);
        let said = match start_queued(ctx, &queued, after, prepared) {
            Some(Ok(Some((record, warned)))) => {
                started = true;
                let (_, unkept) = receipt(ctx, &queued, &record).unwrap_or((Value::Null, None));
                crate::sessions::start::launch::join_warnings(warned, unkept)
            }
            Some(Ok(None)) => None,
            Some(Err((code, message))) => {
                crate::profile::managed::receipt::unasked(call, code, &message);
                Some(format!("queued session {id} did not start: {message}"))
            }
            None => Some(format!(
                "queued session {id} did not start: could not start session {id}"
            )),
        };
        warning = crate::sessions::start::launch::join_warnings(warning, said);
    }
    (started, warning)
}

/// The started session's guardrail receipt (startedOutputs), kept for dangerous launch flags.
fn receipt(
    ctx: &Ctx,
    queued: &Map<String, Value>,
    record: &Map<String, Value>,
) -> Option<(Value, Option<String>)> {
    let id = queued.get("id")?.as_str()?;
    let after = queued.get("after").cloned().unwrap_or(Value::Null);
    let inputs = |_: Option<&str>| {
        let mut inputs = Map::new();
        inputs.insert("id".into(), json!(id));
        inputs.insert("after".into(), after.clone());
        inputs
    };
    let mut outputs = Map::new();
    outputs.insert("window".into(), record["tmux"]["window"].clone());
    if let Some(a) = record.get("agentSessionId") {
        outputs.insert("agentSessionId".into(), a.clone());
    }
    outputs.insert("lastState".into(), record["lastState"].clone());
    outputs.insert(
        "parent".into(),
        record.get("parent").cloned().unwrap_or(Value::Null),
    );
    if let Some(w) = record.get("worktree") {
        outputs.insert("worktree".into(), w.clone());
    }
    let project = record.get("project")?.as_str()?;
    let summary = format!("Started queued session {id} on {project}");
    let agent = queued.get("agent")?.as_str().filter(|a| *a != "terminal");
    crate::sessions::start::receipt::guardrail_receipt(
        ctx,
        record,
        Some(id),
        agent,
        None,
        &inputs,
        outputs,
        summary,
    )
}
