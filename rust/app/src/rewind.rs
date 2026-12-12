//! `mesa rewind` as usage/rewind.ts `week` answers for a profile with no session records: the
//! vault's receipts of the last seven local days, no sessions, and usage synced as `mesa usage`
//! syncs it (usage.rs), which leaves no rows.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::say_data;

/// `mesa rewind`: `rewindService(ctx, usage).week()`.
pub fn rewind(call: &Call) -> Option<ExitCode> {
    // ctx.vaultOf() opens the profile first.
    let vault = match crate::daily::vault(call)? {
        Ok(vault) => vault,
        Err(code) => return Some(code),
    };
    if crate::lookups::has_records(call)? {
        return None;
    }
    let now = crate::state::now_ms();
    let today = crate::local_time::day_number(now)?;
    let timezone = crate::local_time::zone_name()?;
    let profile = crate::profile::name(call)?;
    let available = vault.exists();
    let mut notes = Vec::new();
    if available {
        let mut start = None;
        for r in crate::receipts::list(&vault)? {
            let Some(kind) = &r.kind else { continue };
            if r.fields.get("profile").and_then(Value::as_str) != Some(profile.as_str()) {
                continue;
            }
            let Some(at) = crate::receipts::started_ms(&r.started)? else {
                continue;
            };
            let from = match start {
                Some(from) => from,
                None => *start.insert(crate::local_time::midnight(today - 6)?),
            };
            if at >= from && at <= now {
                notes.push(json!({"id": r.id, "kind": kind, "at": r.started, "summary": r.summary, "path": r.path}));
            }
        }
    }
    let missing: Vec<&str> = if available {
        vec![]
    } else {
        vec!["Vault is not initialized"]
    };
    let (from, through) = (
        crate::local_time::day_of(today - 6),
        crate::local_time::day_of(today),
    );
    crate::usage::sync(call)?;
    let mut lines = vec![format!("{from} to {through} ({timezone})")];
    lines.extend(notes.iter().map(|n| {
        let text = |k: &str| n[k].as_str().unwrap_or_default().to_owned();
        format!("{}: {} [{}]", text("kind"), text("summary"), text("path"))
    }));
    lines.push("Usage: 0 input, 0 output, $0.0000 estimated cost".into());
    lines.extend(missing.iter().map(|m| format!("Missing: {m}")));
    let data = json!({"from": from, "through": through, "timezone": timezone, "notes": notes,
        "sessions": [], "usage": crate::usage::no_totals(), "missing": missing});
    Some(say_data(call.json, &data, &lines.join("\n")))
}
