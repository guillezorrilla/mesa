//! What a run's end records (sessions/run/land.ts `finishRun`): its output as the vault note its
//! skill lands (none here: those runs are the original's from their start, skill_run.rs), then the
//! receipt its start wrote, finished (session-receipt.ts `markRunEnded`, session_receipt.rs).

use serde_json::{Map, Value, json};

use crate::launch::Ctx;
use crate::run_end::Ended;
use crate::session_receipt::Opening;

/// `finishRun` of `run` with its result `read`: its `opening` receipt finished, under the vault
/// lock unless the caller holds it (`locked`).
pub fn finish(
    ctx: &Ctx,
    runs: &str,
    run: &Map<String, Value>,
    read: Map<String, Value>,
    opening: Option<&Opening>,
    locked: bool,
) -> Ended {
    let warning = opening.and_then(|o| {
        let mark = || mark_ended(ctx, runs, run, &read, o);
        let marked = if locked {
            mark()
        } else {
            crate::daily::under_lock(&o.vault, mark)
        };
        marked.is_none().then(|| {
            let id = run["id"].as_str().unwrap_or_default();
            format!("run {id}'s receipt not finished: the receipt could not be written")
        })
    });
    Ended {
        result: read,
        receipt: None,
        warning,
    }
}

/// `markRunEnded`: the receipt ended, `ok` or `failed` as the result is, its list price, and as
/// outputs the run's last state and event counts (`endOf`), conversation, duration, where its
/// result is (the home folder as ~), and why it is not ok.
fn mark_ended(
    ctx: &Ctx,
    runs: &str,
    run: &Map<String, Value>,
    r: &Map<String, Value>,
    o: &Opening,
) -> Option<()> {
    let secrets = crate::guardrail::secrets(Some(&ctx.config))?;
    let redact = |t: &str| json!(crate::redact::whole(t, &ctx.home, &secrets));
    let (_, mut outputs) = crate::session_receipt::end_of(run);
    outputs.insert("agentSessionId".into(), r["agentSessionId"].clone());
    outputs.insert("durationMs".into(), r["durationMs"].clone());
    if let Some(usage) = r.get("usage") {
        outputs.insert("usage".into(), usage.clone());
    }
    let id = run["id"].as_str()?;
    outputs.insert(
        "output".into(),
        redact(&crate::run_result::output_file(runs, id)),
    );
    if let Some(reason) = r
        .get("reason")
        .filter(|v| crate::js_json::units(v).is_some())
    {
        let redacted = crate::redact::whole_js(reason, &ctx.home, &secrets);
        outputs.insert("reason".into(), redacted);
    }
    let status = if r["ok"] == true { "ok" } else { "failed" };
    let ended = run.get("endedAt")?.as_str()?;
    crate::session_receipt::update(o, ended, status, r.get("costUsd").cloned(), outputs)
}
