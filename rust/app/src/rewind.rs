//! `mesa rewind`: usage/rewind.ts `rewindService(ctx, usage).week()`. The vault's receipts of the
//! last seven local days, the sessions that ended in them, and the usage synced as `mesa usage`
//! syncs it (usage.rs) within them.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::say_js_data;
use crate::usage::iso_ms;

/// `mesa rewind`.
pub fn rewind(call: &Call) -> Option<ExitCode> {
    // ctx.vaultOf() opens the profile first.
    let vault = match crate::daily::vault(call)? {
        Ok(vault) => vault,
        Err(code) => return Some(code),
    };
    let now = crate::state::now_ms();
    let today = crate::local_time::day_number(now)?;
    let start = crate::local_time::midnight(today - 6)?;
    let within = |at: i64| at >= start && at <= now;
    let timezone = crate::local_time::zone_name()?;
    let profile = crate::profile::name(call)?;
    let available = vault.exists();
    let mut notes = Vec::new();
    if available {
        for r in crate::receipts::list(&vault)? {
            let Some(kind) = &r.kind else { continue };
            if r.fields.get("profile").and_then(Value::as_str) != Some(profile.as_str()) {
                continue;
            }
            let Some(at) = crate::receipts::started_ms(&r.started)? else {
                continue;
            };
            if within(at) {
                notes.push(json!({"id": r.id, "kind": kind, "at": r.started, "summary": r.summary, "path": r.path}));
            }
        }
    }
    let listed = crate::usage::list(call, None)?;
    let text = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_owned();
    let mut sessions = Vec::new();
    for r in &listed.records {
        let Some(ended) = r.get("endedAt").and_then(Value::as_str) else {
            continue;
        };
        if within(iso_ms(ended)?) {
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
        let started = iso_ms(&text(r, "startedAt"))?;
        let ended = match r.get("endedAt") {
            None => None,
            Some(e) => Some(iso_ms(e.as_str()?)?),
        };
        if started <= now && ended.is_none_or(|e| e > start) {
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
        if within(iso_ms(row["at"].as_str()?)?) {
            rows.push(row);
        }
    }
    let ids: Vec<&str> = unknown.iter().map(|(s, _)| s.as_str()).collect();
    let usage = crate::usage::totals(&rows, &ids);
    let mut missing: Vec<String> = Vec::new();
    if !available {
        missing.push("Vault is not initialized".into());
    }
    missing.extend(unknown.iter().map(|(s, r)| format!("{s}: {r}")));
    let (from, through) = (
        crate::local_time::day_of(today - 6),
        crate::local_time::day_of(today),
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
            format!("{} estimated cost", crate::js_json::usd(c, Some(4)))
        });
    lines.push(format!(
        "Usage: {} input, {} output, {cost}",
        count("input"),
        count("output")
    ));
    lines.extend(missing.iter().map(|m| format!("Missing: {m}")));
    let data = json!({"from": from, "through": through, "timezone": timezone, "notes": notes,
        "sessions": sessions, "usage": usage, "missing": missing});
    Some(say_js_data(call.json, &data, &lines.join("\n")))
}
