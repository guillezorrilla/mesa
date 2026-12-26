//! `mesa sessions continue-limited` (#1314): with `sessions.continueAfterLimit` on, each session
//! whose turn ended on a usage limit (its record's `limited`, usage/limits/message.rs) is told
//! "Continue." once its limit's reset time has passed, as Mesa types its other news: only while
//! idle, through the guardrail, with a decision receipt of the board's Faro placement. The mark is
//! cleared once anything was typed, so it is sent once; a prompt a person typed since cleared it
//! already (hooks/plan.rs), so that session is skipped.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};
use crate::sessions::input::idle_delivery::{What, deliver_idle, idle_placement};

/// What a limited session is told once its limit resets.
const CONTINUE: &str = "Continue.";

/// A limited session's reset, when it is due at `now`: `Ok` its reset, `Err` why it waits.
fn due(row: &Value, now: i64) -> Result<i64, String> {
    let resets = row["limited"]["resets"].as_str();
    match resets.and_then(crate::shared::formats::schema::iso_ms) {
        None => Err("its limit message named no reset time".into()),
        Some(at) if at > now => Err(format!(
            "its limit resets at {}",
            resets.unwrap_or_default()
        )),
        Some(at) => Ok(at),
    }
}

/// The rows the pass looks at: live sessions marked limited.
fn limited(rows: Vec<Value>) -> Vec<Value> {
    rows.into_iter()
        .filter(|r| r["limited"].is_object() && r.get("endedAt").is_none_or(Value::is_null))
        .collect()
}

/// What the pass did with one limited session: none when its row takes no news, else `{session,
/// status, reason?}`. `Err` when its mark could not be cleared.
fn continued(call: &Call, row: &Value, threshold: f64, now: i64) -> Result<Option<Value>, Failure> {
    let id = row["id"].as_str().unwrap_or_default();
    if let Err(reason) = due(row, now) {
        return Ok(Some(
            json!({"session": id, "status": "waiting", "reason": reason}),
        ));
    }
    let placement = match idle_placement(row, threshold) {
        None => return Ok(None),
        Some(Err(waiting)) => return Ok(Some(Value::Object(waiting))),
        Some(Ok(placement)) => placement,
    };
    let what = What {
        summary: format!("Continued session {id} after its usage limit reset"),
        inputs: json!({"session": id, "limited": row["limited"]}),
        prompt: CONTINUE.into(),
        outputs: Map::new(),
    };
    let delivered = crate::cli::output::quietly(|| deliver_idle(call, row, &placement, what));
    let delivery = delivered.map_or_else(
        || {
            let reason = crate::cli::output::last_failure()
                .map_or_else(|| "the session could not be sent to".to_owned(), |(_, m)| m);
            json!({"session": id, "status": "failed", "reason": reason})
        },
        Value::Object,
    );
    // Typed, or refused for good: the mark goes, so "Continue." is sent once. A send that
    // typed nothing keeps it for the next pass, and a mark set since (the turn it started hit a
    // limit at once) is a new one to wait for.
    if delivery["status"] != "failed" {
        let dir = crate::profile::context::path_of(call, "sessions");
        let cleared = crate::sessions::record::store::update(std::path::Path::new(&dir), id, |r| {
            clear_mark(r, &row["limited"])
        });
        if !matches!(cleared, Some(Ok(_))) {
            return Err(Failure::internal(format!(
                "session {id}'s record was not written"
            )));
        }
    }
    Ok(Some(delivery))
}

/// The patch that drops a record's `limited` mark while it is still `mark`.
fn clear_mark(record: &Map<String, Value>, mark: &Value) -> crate::sessions::record::store::Patch {
    match record.get("limited") == Some(mark) {
        true => vec![("limited", None)],
        false => Vec::new(),
    }
}

/// The pass as text: a line per session, `<id>: <status> (<reason>)`.
fn text(sessions: &[Value]) -> String {
    if sessions.is_empty() {
        return "No session waits on a usage limit.".to_owned();
    }
    let line = |s: &Value| {
        let reason = s["reason"]
            .as_str()
            .map(|r| format!(" ({r})"))
            .unwrap_or_default();
        format!(
            "{}: {}{reason}",
            s["session"].as_str().unwrap_or_default(),
            s["status"].as_str().unwrap_or_default()
        )
    };
    sessions.iter().map(line).collect::<Vec<_>>().join("\n")
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    if config["sessions"]["continueAfterLimit"] != true {
        return Some(usage_error(
            json,
            "Continue after limit is off; turn it on with mesa config set sessions.continueAfterLimit true",
        ));
    }
    let threshold = config["decisions"]["threshold"]
        .as_f64()
        .unwrap_or_default();
    let rows = match crate::sessions::board::list::empty(call) {
        Some(()) => Vec::new(),
        None => match crate::sessions::board::look::rows(call, "delivery") {
            Some(Ok(rows)) => rows,
            Some(Err(failed)) => return Some(failed.print(json)),
            None => return Some(Failure::internal("the board does not read").answer(json)),
        },
    };
    let now = crate::shared::state::now_ms();
    let mut sessions = Vec::new();
    for row in limited(rows) {
        match continued(call, &row, threshold, now) {
            Ok(done) => sessions.extend(done),
            Err(failed) => return Some(failed.answer(json)),
        }
    }
    let text = text(&sessions);
    Some(say_data(json, &json!({"sessions": sessions}), &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_mark_that_was_continued_is_cleared() {
        let mark = json!({"at": "2026-11-16T12:00:00.000Z", "resets": "2026-11-16T16:00:00.000Z"});
        let newer = json!({"at": "2026-11-16T16:00:05.000Z", "resets": "2026-11-18T16:00:00.000Z"});
        let record = |limited: &Value| json!({"limited": limited}).as_object().unwrap().clone();
        assert_eq!(clear_mark(&record(&mark), &mark), [("limited", None)]);
        assert!(clear_mark(&record(&newer), &mark).is_empty());
    }

    #[test]
    fn a_limited_session_is_due_once_its_reset_has_passed() {
        let now = crate::shared::formats::schema::iso_ms("2026-11-16T16:00:00.000Z").unwrap();
        let row = |resets: Option<&str>| {
            let mut limited = json!({"at": "2026-11-16T12:00:00.000Z"});
            if let Some(r) = resets {
                limited["resets"] = json!(r);
            }
            json!({"id": "ab12cd34", "limited": limited})
        };
        // A reset a minute ahead waits; once the clock passes it, it is due.
        let ahead = row(Some("2026-11-16T16:01:00.000Z"));
        assert_eq!(
            due(&ahead, now),
            Err("its limit resets at 2026-11-16T16:01:00.000Z".into())
        );
        assert!(due(&ahead, now + 60_000).is_ok());
        assert!(due(&row(None), now).is_err());
        let ended = json!({"id": "cd34ef56", "limited": {"at": "x"}, "endedAt": "2026-11-16T13:00:00.000Z"});
        let rows = limited(vec![ahead, ended, json!({"id": "ef56ab12"})]);
        assert_eq!(rows.len(), 1);
    }
}
