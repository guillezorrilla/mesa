//! `mesa diagnostics` (cli diagnostics.ts over diagnostics/service.ts `list`): bounded local hook
//! event metadata for Doctor, newest first, each event name redacted; provider content never
//! enters it.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{say_data, usage_error};

/// The last bytes of each hook log read.
const TAIL_BYTES: u64 = 256 * 1024;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    if let Some(code) = crate::sessions::record::lookups::whole_flag(call, "limit") {
        return Some(code);
    }
    let limit = call
        .values
        .value("limit")
        .and_then(crate::sessions::record::lookups::whole)
        .unwrap_or(100);
    if !(1..=200).contains(&limit) {
        return Some(usage_error(json, "diagnostics limit must be 1-200"));
    }
    let sessions = crate::profile::context::path_of(call, "sessions");
    let records = match call.values.value("session") {
        Some(id) => match crate::sessions::record::store::record(Path::new(&sessions), id) {
            Ok(record) => vec![record],
            Err(failure) => return Some(failure.answer(json)),
        },
        None => crate::sessions::record::store::readable(Path::new(&sessions)).unwrap_or_default(),
    };
    // ctx.secrets(): a config that does not read hides nothing.
    let config =
        crate::profile::config::load(Path::new(&crate::profile::context::path_of(call, "config")))
            .flatten();
    let secrets = config
        .as_ref()
        .map(crate::profile::config::secrets)
        .unwrap_or_default();
    let home = crate::profile::context::home();
    let events_dir = crate::profile::context::path_of(call, "events");
    let agent = call.values.value("agent").filter(|a| !a.is_empty());
    let wanted = call
        .values
        .value("event")
        .filter(|e| !e.is_empty())
        .map(str::to_lowercase);
    let mut events: Vec<Value> = Vec::new();
    for record in &records {
        let id = record["id"].as_str().unwrap_or_default();
        let read = crate::hooks::events::read_tail(Path::new(&events_dir), id, Some(TAIL_BYTES))
            .unwrap_or_default();
        for (index, entry) in read.iter().enumerate() {
            let at = entry["at"].as_str().unwrap_or_default();
            let ok_agent = entry
                .get("agent")
                .and_then(Value::as_str)
                .filter(|a| crate::profile::config::AGENTS.contains(a));
            // Number.isFinite(Date.parse(at)).
            let (Some(_), Some(entry_agent)) =
                (crate::logs::cloud::query::date_parse(at), ok_agent)
            else {
                continue;
            };
            let event =
                crate::shared::text::redact::payload(&entry["event"], &home, &secrets, Some(80));
            let event = event.as_str().unwrap_or_default().to_owned();
            if agent.is_some_and(|a| a != entry_agent)
                || wanted
                    .as_ref()
                    .is_some_and(|w| !event.to_lowercase().contains(w.as_str()))
            {
                continue;
            }
            events.push(json!({"id": format!("{id}:{index}"), "at": at, "session": id, "agent": entry_agent, "event": event}));
        }
    }
    // b.at.localeCompare(a.at), stable.
    events.sort_by(|a, b| {
        crate::shared::text::collate::locale_cmp(
            b["at"].as_str().unwrap_or_default(),
            a["at"].as_str().unwrap_or_default(),
        )
    });
    let total = events.len();
    events.truncate(limit as usize);
    let rows: Vec<Vec<&str>> = events
        .iter()
        .map(|e| {
            ["at", "session", "agent", "event"]
                .iter()
                .map(|k| e[*k].as_str().unwrap_or_default())
                .collect()
        })
        .collect();
    let text = crate::cli::columns::columns(&rows).join("\n");
    let text = if text.is_empty() {
        "no local hook events match".to_owned()
    } else {
        text
    };
    let data = json!({"events": events, "total": total, "limit": limit});
    Some(say_data(json, &data, &text))
}
