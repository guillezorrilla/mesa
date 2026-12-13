//! What a run's end records (sessions/run/land.ts `finishRun`): its output as the vault note its
//! skill lands (none here: those runs are the original's from their start, skill_run.rs), then the
//! receipt its start kept, finished (session-receipt.ts `markRunEnded`).

use std::path::PathBuf;

use serde_json::{Map, Value, json};

use crate::launch::Ctx;
use crate::run_end::Ended;

/// The receipt a run's start kept (an override let it through), to finish at its end.
pub struct Kept {
    pub vault: PathBuf,
    pub path: String,
    pub fields: Map<String, Value>,
    pub summary: String,
}

/// `finishRun` of `run` with its result `read`.
pub fn finish(
    ctx: &Ctx,
    runs: &str,
    run: &Map<String, Value>,
    read: Map<String, Value>,
    kept: Option<&Kept>,
) -> Ended {
    let warning = kept.and_then(|k| {
        mark_ended(ctx, runs, run, &read, k).is_none().then(|| {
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
/// outputs the run's last state and event counts, conversation, duration, where its result is
/// (the home folder as ~), and why it is not ok.
fn mark_ended(
    ctx: &Ctx,
    runs: &str,
    run: &Map<String, Value>,
    r: &Map<String, Value>,
    k: &Kept,
) -> Option<()> {
    let secrets = crate::guardrail::secrets(Some(&ctx.config))?;
    let redact = |t: &str| crate::redact::whole(t, &ctx.home, &secrets);
    let mut fields = k.fields.clone();
    let ended = crate::schema::iso_ms(run.get("endedAt")?.as_str()?)?;
    fields.insert(
        "ended".into(),
        json!(crate::receipt_write::note_time(ended)?),
    );
    fields.insert(
        "status".into(),
        json!(if r["ok"] == true { "ok" } else { "failed" }),
    );
    if let Some(cost) = r.get("costUsd") {
        fields.insert("cost".into(), cost.clone());
    }
    let mut counts = Map::new();
    for e in run
        .get("events")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let kind = e["type"].as_str().unwrap_or_default();
        let n = counts.get(kind).and_then(Value::as_i64).unwrap_or(0);
        counts.insert(kind.to_owned(), json!(n + 1));
    }
    let mut outputs = fields.get("outputs")?.as_object()?.clone();
    outputs.insert("lastState".into(), run["lastState"].clone());
    outputs.insert("events".into(), Value::Object(counts));
    outputs.insert("agentSessionId".into(), r["agentSessionId"].clone());
    outputs.insert("durationMs".into(), r["durationMs"].clone());
    if let Some(usage) = r.get("usage") {
        outputs.insert("usage".into(), usage.clone());
    }
    let id = run["id"].as_str()?;
    outputs.insert(
        "output".into(),
        json!(redact(&crate::run_result::output_file(runs, id))),
    );
    if let Some(reason) = r.get("reason").and_then(Value::as_str) {
        outputs.insert("reason".into(), json!(redact(reason)));
    }
    fields.insert("outputs".into(), Value::Object(outputs));
    crate::receipt_write::rewrite(&k.vault, &k.path, fields, &k.summary)
}
