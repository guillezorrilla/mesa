//! A worker that reported goes to sleep by itself (sessions.workerSleepMinutes, default 5, 0 off):
//! the rule the one sleep pass (end/stop.rs `sleep`) adds for a session with the Worker brief whose
//! newest explicit report is done or failed, read or unread, with no open question; and
//! `mesa worker --keep-awake <worker>`, which exempts one. Its sleep only marks it `sleeping`, never
//! `endedAt`, so its parent gets no `ended` news.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::js_json::truthy;

/// WORKER_SLEEP_MINUTES: the default of `sessions.workerSleepMinutes`.
pub const WORKER_SLEEP_MINUTES: f64 = 5.0;

/// Whether worker `r` has reported and may sleep after `minutes` idle, by the `reports` ledger;
/// the pass's other blockers (a window shown, a child awake, its state) are its own.
pub fn reported(r: &Value, ledger: &Value, minutes: f64, idle_ms: i64) -> bool {
    let id = &r["id"];
    let kind = &ledger["explicit"][id.as_str().unwrap_or_default()]["kind"];
    let asking = ledger["questions"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|q| q["child"] == *id && !truthy(&q["answeredAt"]));
    minutes > 0.0
        && truthy(&r["brief"])
        && !truthy(&r["keepAwake"])
        && (kind == "done" || kind == "failed")
        && !asking
        && idle_ms as f64 >= minutes * 60_000.0
}

/// `mesa worker --keep-awake <worker>`: the worker kept awake after it reports.
pub fn keep_awake(call: &Call) -> Option<ExitCode> {
    let id = call.values.value("keep-awake")?;
    let dir = crate::profile::context::path_of(call, "sessions");
    let kept = crate::sessions::record::store::edit(Path::new(&dir), id, |r| {
        r.insert("keepAwake".into(), json!(true));
        true
    });
    Some(match kept {
        Some(_) => say_data(
            call.json,
            &json!({"session": id, "keepAwake": true}),
            &format!("{id} stays awake"),
        ),
        None => Failure::new("not_found", format!("no session {id}; see mesa sessions"))
            .answer(call.json),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worker() -> Value {
        json!({"id": "a1b2c3d4", "brief": true, "unread": true})
    }

    #[test]
    fn a_worker_that_reported_sleeps_read_or_unread() {
        let ledger = json!({"explicit": {"a1b2c3d4": {"kind": "done"}}, "questions": []});
        assert!(reported(&worker(), &ledger, 5.0, 5 * 60_000));
        assert!(!reported(&worker(), &ledger, 5.0, 4 * 60_000));
        let failed = json!({"explicit": {"a1b2c3d4": {"kind": "failed"}}});
        assert!(reported(&worker(), &failed, 1.0, 60_000));
    }

    #[test]
    fn a_worker_stays_awake_off_blocked_asking_or_kept() {
        let ledger = json!({"explicit": {"a1b2c3d4": {"kind": "done"}}});
        assert!(!reported(&worker(), &ledger, 0.0, 60 * 60_000));
        let blocked = json!({"explicit": {"a1b2c3d4": {"kind": "blocked"}}});
        assert!(!reported(&worker(), &blocked, 5.0, 60 * 60_000));
        let asking = json!({"explicit": {"a1b2c3d4": {"kind": "done"}},
            "questions": [{"child": "a1b2c3d4", "id": "q-1"}]});
        assert!(!reported(&worker(), &asking, 5.0, 60 * 60_000));
        let mut kept = worker();
        kept["keepAwake"] = json!(true);
        assert!(!reported(&kept, &ledger, 5.0, 60 * 60_000));
        let mut plain = worker();
        plain["brief"] = Value::Null;
        assert!(!reported(&plain, &ledger, 5.0, 60 * 60_000));
    }
}
