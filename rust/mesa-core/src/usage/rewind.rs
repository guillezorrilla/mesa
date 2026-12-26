//! `mesa rewind`: usage/rewind.ts `rewindService(ctx, usage).week()`. The vault's receipts of the
//! last seven local days, the sessions that ended in them, and the usage synced as `mesa usage`
//! syncs it (usage/service.rs) within them.

use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

const DAY: i64 = 86_400_000;
use crate::shared::formats::schema::iso_ms;

/// `mesa rewind`.
pub fn rewind(call: &Call) -> Option<ExitCode> {
    Some(week(call).unwrap_or_else(|code| code))
}

fn week(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let broken = |what: String| Failure::internal(format!("{what} does not read")).answer(json);
    // ctx.vaultOf() opens the profile first.
    let config = crate::profile::config::loaded(call)?;
    let vault = PathBuf::from(config["vault"].as_str().unwrap_or_default());
    let now = crate::shared::state::now_ms();
    // A zone local_time cannot read is taken as UTC.
    let offset = |at: i64| crate::shared::local_time::offset_ms(at).unwrap_or(0);
    let today = (now + offset(now)).div_euclid(DAY);
    let start = crate::shared::local_time::midnight(today - 6)
        .unwrap_or_else(|| (today - 6) * DAY - offset((today - 6) * DAY));
    let within = |at: Option<i64>| at.is_some_and(|at| at >= start && at <= now);
    let timezone = crate::shared::local_time::zone_name().unwrap_or_else(|| {
        std::env::var("TZ").map_or_else(
            |_| "UTC".to_owned(),
            |tz| tz.trim_start_matches(':').to_owned(),
        )
    });
    let profile = crate::profile::context::current(call);
    let available = vault.exists();
    let mut notes = Vec::new();
    if available {
        let receipts = crate::receipts::store::list(&vault)
            .ok_or_else(|| broken(format!("a receipt in {}", vault.join("receipts").display())))?;
        for r in receipts {
            let Some(kind) = &r.kind else { continue };
            if r.fields.get("profile").and_then(Value::as_str) != Some(profile.as_str()) {
                continue;
            }
            if within(crate::receipts::store::started_ms(&r.started).flatten()) {
                notes.push(json!({"id": r.id, "kind": kind, "at": r.started, "summary": r.summary, "path": r.path}));
            }
        }
    }
    let listed = crate::usage::service::list(call, None).ok_or_else(|| {
        broken(format!(
            "usage in {}",
            crate::profile::context::path_of(call, "usage")
        ))
    })?;
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_owned();
    let mut sessions = Vec::new();
    for r in &listed.records {
        let Some(ended) = r.get("endedAt").and_then(Value::as_str) else {
            continue;
        };
        if within(iso_ms(ended)) {
            sessions.push(json!({
                "id": text(r, "id"),
                "name": r.get("name").cloned().unwrap_or_else(|| r["id"].clone()),
                "project": text(r, "project"),
                "agent": text(r, "agent"),
                "endedAt": ended,
                "state": r["lastState"]["state"],
            }));
        }
    }
    sessions.sort_by(|a, b| b["endedAt"].as_str().cmp(&a["endedAt"].as_str()));
    let mut recent = Vec::new();
    for r in &listed.records {
        // Date.parse: a time that does not parse is NaN, which no comparison passes.
        let started = iso_ms(&text(r, "startedAt"));
        let ended = r
            .get("endedAt")
            .filter(|e| crate::shared::formats::js_json::truthy(e));
        let after = |e: &Value| e.as_str().and_then(iso_ms).is_some_and(|e| e > start);
        if started.is_some_and(|s| s <= now) && ended.is_none_or(after) {
            recent.push(text(r, "id"));
        }
    }
    let unknown: Vec<&(String, String)> = listed
        .unknown
        .iter()
        .filter(|(s, _)| recent.contains(s))
        .collect();
    let mut rows = Vec::new();
    for row in &listed.rows {
        if within(iso_ms(&row.at)) {
            rows.push(row);
        }
    }
    let ids: Vec<&str> = unknown.iter().map(|(s, _)| s.as_str()).collect();
    let usage = crate::usage::summary::totals(&rows, &ids);
    let mut missing: Vec<String> = Vec::new();
    if !available {
        missing.push("Vault is not initialized".into());
    }
    missing.extend(unknown.iter().map(|(s, r)| format!("{s}: {r}")));
    let (from, through) = (
        crate::shared::local_time::day_of(today - 6),
        crate::shared::local_time::day_of(today),
    );
    let mut lines = vec![format!("{from} to {through} ({timezone})")];
    lines.extend(notes.iter().map(|n| {
        format!(
            "{}: {} [{}]",
            text(n, "kind"),
            text(n, "summary"),
            text(n, "path")
        )
    }));
    lines.extend(sessions.iter().map(|s| {
        format!(
            "{}: {} {}",
            text(s, "id"),
            text(s, "name"),
            text(s, "state")
        )
    }));
    let count = |k: &str| {
        usage[k]
            .as_f64()
            .map_or("?".to_owned(), cli_help::js::number_to_string)
    };
    let cost = usage["estimatedCostUsd"]
        .as_f64()
        .map_or("cost unknown".to_owned(), |c| {
            format!(
                "{} estimated cost",
                crate::shared::formats::js_json::usd(c, Some(4))
            )
        });
    lines.push(format!(
        "Usage: {} input, {} output, {cost}",
        count("input"),
        count("output")
    ));
    lines.extend(missing.iter().map(|m| format!("Missing: {m}")));
    let data = json!({"from": from, "through": through, "timezone": timezone, "notes": notes,
        "sessions": sessions, "usage": usage, "missing": missing});
    Ok(say_data(json, &data, &lines.join("\n")))
}
