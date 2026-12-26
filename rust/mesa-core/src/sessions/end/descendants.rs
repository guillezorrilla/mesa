//! A confirmed parent-linked subtree, one session at a time (sessions/end/descendants.ts
//! `applyDescendants` over `withParentsNow(store.list())`): what `stop` and `rm` do with
//! --descendants, children before parents, a parent skipped once a child of it failed.

use std::collections::HashSet;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::output::usage_error;
use crate::sessions::window::tmux::Failed;

/// A session of the subtree and where it reports now (`parentOf`).
pub type Linked = (Value, Option<String>);

/// --expect and --descendants as the CLI checks them: the confirmed ids with --descendants,
/// none without, or the usage error.
pub fn expected(call: &crate::cli::dispatch::Call) -> Result<Option<String>, ExitCode> {
    let expect = call.values.value("expect").filter(|v| !v.is_empty());
    match (expect, call.values.given("descendants")) {
        (Some(_), false) => Err(usage_error(call.json, "--expect requires --descendants")),
        (None, true) => Err(usage_error(
            call.json,
            "--descendants requires --expect with the confirmed IDs",
        )),
        (expect, _) => Ok(expect.map(str::to_owned)),
    }
}

/// `descendantOrder`: the subtree of `id` among every record, children (by id) before their
/// parent, empty when `id` is no session's; `None` when a record does not read (store.list
/// throws then, in the original's words).
pub fn order(dir: &Path, id: &str) -> Option<Vec<Linked>> {
    let (records, unreadable) = crate::sessions::record::store::scan(dir)?;
    if unreadable > 0 {
        return None;
    }
    let records: Vec<Value> = records.into_iter().map(Value::Object).collect();
    let now = crate::sessions::board::successors::parents_now(&records);
    let all: Vec<Linked> = records
        .into_iter()
        .map(|r| {
            let parent = now
                .iter()
                .find(|(child, _)| r["id"] == child.as_str())
                .and_then(|(_, p)| p.clone());
            (r, parent)
        })
        .collect();
    fn visit(at: &Linked, all: &[Linked], seen: &mut HashSet<String>, out: &mut Vec<Linked>) {
        let id = at.0["id"].as_str().unwrap_or_default();
        if !seen.insert(id.to_owned()) {
            return;
        }
        // Session ids are lowercase letters and digits: byte order is localeCompare's.
        let mut children: Vec<&Linked> = all
            .iter()
            .filter(|(_, p)| p.as_deref() == Some(id))
            .collect();
        children.sort_by(|a, b| a.0["id"].as_str().cmp(&b.0["id"].as_str()));
        for child in children {
            visit(child, all, seen, out);
        }
        out.push(at.clone());
    }
    let mut out = Vec::new();
    if let Some(root) = all.iter().find(|(r, _)| r["id"] == id) {
        visit(root, &all, &mut HashSet::new(), &mut out);
    }
    Some(out)
}

/// `applyDescendants` with the confirmed ids: every item through `step`, children first, the
/// bulk envelope printed, exit 2 when any item failed. `said` is an item's line from its result.
pub fn apply(
    json: bool,
    root: &str,
    ordered: &[Linked],
    expected: &str,
    mut step: impl FnMut(&Value) -> Result<Value, Failed>,
    said: impl Fn(&Value) -> String,
) -> ExitCode {
    let ids: Vec<&str> = ordered
        .iter()
        .filter_map(|(r, _)| r["id"].as_str())
        .collect();
    if ids.join(",") != expected {
        return usage_error(
            json,
            "session descendants changed; review and confirm them again",
        );
    }
    let mut failed: HashSet<&str> = HashSet::new();
    let mut items = Vec::new();
    let mut lines = Vec::new();
    for (r, _) in ordered {
        let id = r["id"].as_str().unwrap_or_default();
        let failed_child = ordered.iter().find(|(c, p)| {
            p.as_deref() == Some(id) && c["id"].as_str().is_some_and(|c| failed.contains(c))
        });
        let item = match failed_child {
            Some((child, _)) => {
                let message = format!(
                    "descendant {} did not complete",
                    child["id"].as_str().unwrap_or_default()
                );
                json!({"id": id, "ok": false, "skipped": true, "error": {"code": "usage", "message": message}})
            }
            None => match step(r) {
                Ok(result) => json!({"id": id, "ok": true, "result": result}),
                Err(f) => {
                    json!({"id": id, "ok": false, "error": {"code": f.code, "message": f.message}})
                }
            },
        };
        if item["ok"] == true {
            lines.push(format!("{id}: {}", said(&item["result"])));
        } else {
            failed.insert(id);
            let message = item["error"]["message"].as_str().unwrap_or_default();
            lines.push(format!("{id}: {message}"));
        }
        items.push(item);
    }
    let data = json!({"root": root, "items": items});
    let code = crate::cli::output::say_data(json, &data, &lines.join("\n"));
    if failed.is_empty() {
        code
    } else {
        ExitCode::from(2)
    }
}
