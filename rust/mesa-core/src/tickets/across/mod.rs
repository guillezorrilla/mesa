//! `mesa tickets` with no project: the tickets of every tracker in one list, a page of each read
//! at the same time. A tracker that is not connected, fails or does not answer in time says so in
//! its own entry, and the others still list.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{say_data, usage_error};
use crate::tickets::scope_id::ScopeId;
use crate::tickets::service;
use crate::tickets::together::{Reads, chosen};
use crate::tickets::views;

mod page;

use page::{Ask, Cursors, Sessions, blank, read};

/// `live`, each session with the state the Session Board shows now; null when the board does not
/// read. No session, no look.
fn with_states(call: &Call, mut live: Sessions) -> Sessions {
    if live.is_empty() {
        return live;
    }
    let rows = crate::sessions::board::look::states(call)
        .and_then(Result::ok)
        .unwrap_or_default();
    for (_, session) in &mut live {
        let row = rows.iter().find(|row| row["id"] == session["id"]);
        session["state"] = row.map_or(Value::Null, |row| row["lastState"]["state"].clone());
    }
    live
}

/// What each tracker the flags leave is asked for, or the usage error.
fn asks(call: &Call, live: &Sessions) -> Result<Vec<Ask>, ExitCode> {
    let json = call.json;
    let usage = |message: &str| usage_error(json, message);
    let flag = |name: &str| call.values.value(name).filter(|v| !v.is_empty());
    let mut tracker = match flag("tracker") {
        Some(id) => Some(views::provider_of(json, id)?),
        None => None,
    };
    let mut narrowed = |to: &'static str, what: &str| match tracker.replace(to) {
        Some(given) if given != to => Err(usage(&format!(
            "{what} is in {}, not {}",
            views::provider_name(to),
            views::provider_name(given)
        ))),
        _ => Ok(()),
    };
    let mut scope = None;
    if let Some(given) = flag("scope") {
        let Some(found) = ScopeId::parse(given) else {
            return Err(usage(&format!(
                "{given} is not a scope's id; see mesa tickets scopes"
            )));
        };
        narrowed(found.tracker, given)?;
        scope = Some(found);
    }
    let mut view = None;
    if let Some(name) = flag("view") {
        if scope.is_some() || call.values.given("mine") {
            return Err(usage(
                "a saved view says what it lists: leave out --scope and --mine",
            ));
        }
        let file = service::coded(json, views::read(call))?;
        let at = views::view_at(&file, name).ok_or_else(|| views::not_found_view(json, name))?;
        let found = file["views"][at].clone();
        let of = views::provider_of(json, found["provider"].as_str().unwrap_or("jira"))?;
        narrowed(of, name)?;
        view = Some(found);
    }
    let after = match flag("after") {
        None => None,
        Some(_) if tracker.is_none() => {
            return Err(usage(
                "--after goes on in one tracker: name it with --tracker, --scope or --view",
            ));
        }
        Some(cursor) => Some(
            serde_json::from_str::<Cursors>(cursor)
                .map_err(|_| usage("--after takes the next a tracker's entry gave"))?,
        ),
    };
    let alone = tracker.is_some();
    Ok(chosen(tracker)
        .into_iter()
        .map(|tracker| Ask {
            tracker,
            scope: scope.clone(),
            view: view.clone(),
            mine: call.values.given("mine"),
            alone,
            after: after.clone(),
            only: call.values.given("with-session").then(|| {
                let own = format!("{tracker}:");
                let mut live = live.clone();
                live.retain(|(item, _)| item.starts_with(&own));
                live
            }),
        })
        .collect())
}

/// `mesa tickets` with no project.
pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(list(call).unwrap_or_else(|code| code))
}

fn list(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    crate::profile::config::loaded(call)?;
    let live = service::live(call)?;
    let asks = asks(call, &live)?;
    let asks = asks.into_iter().map(|ask| (ask.tracker, ask)).collect();
    let reads = Reads::start(call, asks, read);
    let live = with_states(call, live);
    let mut entries = Vec::new();
    let mut tickets = Vec::new();
    let mut lines = Vec::new();
    for (tracker, page) in reads.finish() {
        let (entry, listed) = page.unwrap_or_else(|error| {
            let mut entry = blank(tracker);
            entry["error"] = json!(error);
            (entry, Vec::new())
        });
        let name = views::provider_name(tracker);
        for key in ["error", "note"] {
            if let Some(said) = entry[key].as_str() {
                lines.push(format!("{name}: {said}"));
            }
        }
        if entry["more"] == true {
            lines.push(format!("{name}: more tickets than these"));
        }
        entries.push(entry);
        tickets.extend(listed.into_iter().map(|mut ticket| {
            let key = ticket["key"].as_str().unwrap_or_default();
            ticket["sessions"] = json!(service::sessions_from(&live, tracker, key));
            ticket
        }));
    }
    if !lines.is_empty() {
        lines.push(String::new());
    }
    lines.push(service::ticket_lines(&tickets));
    let mut data = Map::new();
    data.insert("trackers".into(), json!(entries));
    data.insert("tickets".into(), json!(tickets));
    Ok(say_data(json, &Value::Object(data), &lines.join("\n")))
}
