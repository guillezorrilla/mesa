//! `mesa dependency` (start/dependencies.ts `changeDependencies`, the service's `dependencies`):
//! a session's visual parent set or cleared, or a queued session's wait target changed, under the
//! dependency lock with no cycle; a queued session whose new target is over starts at once
//! (force_start.rs `start_queued`).

use std::collections::HashMap;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::{Failure, say_data};

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(changed(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn changed(call: &Call) -> Result<ExitCode, Failure> {
    let id = call.arg("session");
    if let Some(failure) = crate::lookups::session_failure(call, id) {
        return Err(failure);
    }
    // --parent none clears it.
    let parent = call
        .values
        .value("parent")
        .map(|p| (p != "none").then(|| p.to_owned()));
    let after = call.values.value("after").map(str::to_owned);
    let dir = crate::profile::path_of(call, "sessions");
    let dir = Path::new(&dir);
    let lock = dir.join(".dependencies.lock");
    let record =
        crate::state::locked_at(&lock, || change(dir, id, parent.clone(), after.as_deref()))
            .unwrap_or_else(|| {
                Err(crate::state::locked_by(
                    "session dependencies",
                    &lock,
                    "session",
                ))
            })?;
    let mut data = record;
    let mut warning = None;
    let mut started = false;
    let over = after
        .as_deref()
        .and_then(|a| crate::records::get(dir, a))
        .is_some_and(|a| crate::open_session::is_over(&a));
    if let (Some(after), true) = (after.as_deref(), over) {
        let config = crate::config::opened(call)?;
        let ctx = crate::launch::Ctx::new(call, config)
            .ok_or_else(|| Failure::internal("cannot find mesa's own path or HOME"))?;
        let project = data["project"].as_str().unwrap_or_default().to_owned();
        let agent = data["agent"].as_str().unwrap_or_default().to_owned();
        let lost = || Failure::internal(format!("could not start session {id}"));
        let prepared =
            crate::force_start::prepare(call, &ctx, &data, &project, &agent).ok_or_else(lost)?;
        match crate::force_start::start_queued(&ctx, &data, Some(after), prepared)
            .ok_or_else(lost)?
        {
            Ok(Some((record, warned))) => {
                started = true;
                warning = warned;
                data = record;
            }
            Ok(None) => {
                data = crate::records::get(dir, id).unwrap_or(data);
            }
            Err((code, message)) => return Err(Failure::new(code, message)),
        }
    }
    let receipt = if started {
        let inputs = |_: Option<&str>| {
            let mut inputs = Map::new();
            inputs.insert("id".into(), json!(id));
            if let Some(p) = &parent {
                inputs.insert(
                    "parent".into(),
                    p.as_ref().map_or(Value::Null, |p| json!(p)),
                );
            }
            if let Some(a) = &after {
                inputs.insert("after".into(), json!(a));
            }
            inputs
        };
        let mut outputs = Map::new();
        outputs.insert(
            "parent".into(),
            data.get("parent").cloned().unwrap_or(Value::Null),
        );
        outputs.insert(
            "after".into(),
            data.get("after").cloned().unwrap_or(Value::Null),
        );
        let config = crate::config::opened(call)?;
        let ctx = crate::launch::Ctx::new(call, config)
            .ok_or_else(|| Failure::internal("cannot find mesa's own path or HOME"))?;
        let summary = format!("Updated dependencies of session {id}");
        let (receipt, unkept) = crate::open_session::guardrail_receipt(
            &ctx,
            &data,
            Some(id),
            None,
            None,
            &inputs,
            outputs,
            summary,
        )
        .unwrap_or((Value::Null, None));
        warning = crate::launch::join_warnings(warning, unkept);
        receipt
    } else {
        Value::Null
    };
    data.insert("receipt".into(), receipt);
    let mut text = id.to_owned();
    if let Some(w) = warning {
        text = format!("{text}\nwarning: {w}");
        data.insert("warning".into(), json!(w));
    }
    Ok(say_data(call.json, &Value::Object(data), &text))
}

/// `changeDependencies` under the lock: the new parent and wait target checked (a queued session
/// not yet claimed, targets that exist, no cycle), then written.
fn change(
    dir: &Path,
    id: &str,
    parent: Option<Option<String>>,
    after: Option<&str>,
) -> Result<Map<String, Value>, Failure> {
    let records: HashMap<String, Map<String, Value>> = crate::records::listed(dir)?
        .into_iter()
        .filter_map(|r| Some((r.get("id")?.as_str()?.to_owned(), r)))
        .collect();
    let current = records
        .get(id)
        .ok_or_else(|| Failure::new("not_found", format!("no session {id}")))?;
    if after.is_some() {
        if current["lastState"]["state"] != "queued" || current.get("pending").is_none() {
            return Err(Failure::new("usage", format!("session {id} is not queued")));
        }
        if current["pending"].get("claimedAt").is_some() {
            let message = format!("session {id} is starting; edit it after it starts");
            return Err(Failure::new("usage", message));
        }
    }
    let targets = [
        ("parent", parent.clone().flatten()),
        ("after", after.map(str::to_owned)),
    ];
    for (field, target) in targets {
        let Some(target) = target.filter(|t| !t.is_empty()) else {
            continue;
        };
        if !records.contains_key(&target) {
            return Err(Failure::new("not_found", format!("no session {target}")));
        }
        let mut seen = vec![id.to_owned()];
        let mut next = Some(target.clone());
        while let Some(n) = next {
            if seen.contains(&n) {
                let message = format!("{field} {target} would create a cycle");
                return Err(Failure::new("usage", message));
            }
            seen.push(n.clone());
            next = records
                .get(&n)
                .and_then(|r| r.get(field))
                .and_then(Value::as_str)
                .map(str::to_owned);
        }
    }
    let written = crate::records::update(dir, id, |_| {
        let mut patch: crate::records::Patch = Vec::new();
        if let Some(p) = &parent {
            patch.push(("parent", p.as_ref().map(|p| json!(p))));
        }
        if let Some(a) = after {
            patch.push(("after", Some(json!(a))));
        }
        patch
    });
    match written {
        Some(Ok(record)) => Ok(record),
        Some(Err(message)) => Err(Failure::new("not_found", message)),
        None => Err(crate::fresh::unchanged(&dir.join(format!("{id}.json")))),
    }
}
