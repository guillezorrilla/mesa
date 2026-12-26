//! The lines a session's diff adds and removes, on its board row (sessions/line-counts.ts): counted
//! again only when its checkout changed.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::sessions::start::launch::GENERAL;

/// withLineCounts: a General or terminal session has none; an ended or resting one keeps its
/// cached count; any other is counted again when its checkout's state key changed (measure), the
/// new counts kept in the cache. A cache that does not read is removed and counts start again.
pub(super) fn line_counts(
    call: &Call,
    root: &Path,
    registry: &[Value],
    config: bool,
    rows: Vec<Value>,
) -> Option<(Vec<Value>, Map<String, Value>)> {
    let file = root.join("sessions").join("line-counts.json");
    // readCache: a file that is not JSON, or not the schema's, is removed and read as empty.
    let text = match std::fs::read(&file) {
        Ok(bytes) => Some(String::from_utf8(bytes).ok()?),
        Err(_) if !file.exists() => None,
        Err(_) => return None,
    };
    let read = match text {
        None => None,
        Some(text) => crate::shared::formats::js_json::parse(&text)?,
    };
    let cache = match read {
        None => {
            if file.exists() {
                std::fs::remove_file(&file).ok()?;
            }
            Value::Object(Map::new())
        }
        Some(cache) => match crate::shared::formats::schema::check(&line_cache(), Some(&cache)) {
            Ok(Some(cache)) => cache,
            _ => {
                std::fs::remove_file(&file).ok()?;
                Value::Object(Map::new())
            }
        },
    };
    let mut fresh = Map::new();
    let mut out = Vec::new();
    for mut row in rows {
        if row["managed"] != true {
            out.push(row);
            continue;
        }
        let project = row["project"].as_str()?;
        if project == GENERAL || row["agent"] == "terminal" {
            out.push(row);
            continue;
        }
        let folder = row["cwd"].as_str().or(row["worktree"]["path"].as_str());
        // findProject: an unregistered project, or a config that does not load, counts none.
        if folder.is_none() && (!config || !registry.iter().any(|e| e["name"] == project)) {
            out.push(row);
            continue;
        }
        let kept = cache.get(row["id"].as_str()?);
        let resting = row["lastState"]["state"] != "working"
            && kept.is_some_and(|k| k["at"] == row["lastState"]["at"]);
        if row.get("endedAt").is_none() && !resting {
            let folder = match folder {
                Some(folder) => folder.to_owned(),
                None => registry.iter().find(|e| e["name"] == project)?["path"]
                    .as_str()?
                    .to_owned(),
            };
            // stateKey: a checkout git cannot read counts none, and one git was too slow for keeps its
            // last count.
            let args = ["rev-parse", "HEAD", "--git-path", "index"];
            let read = match crate::git::command::git(&folder, &args) {
                Some(Ok(read)) => read,
                Some(Err(())) => {
                    out.push(row);
                    continue;
                }
                None => {
                    if let Some(kept) = kept {
                        row["lines"] = json!({"added": kept["added"], "removed": kept["removed"]});
                    }
                    out.push(row);
                    continue;
                }
            };
            let mut lines = read.trim().split('\n');
            let head = lines.next().unwrap_or_default();
            if head.is_empty() {
                out.push(row);
                continue;
            }
            let index = Path::new(&folder).join(lines.next().unwrap_or_default());
            let mtime = std::fs::metadata(index)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0.0, |d| {
                    d.as_secs() as f64 * 1000.0 + f64::from(d.subsec_nanos()) / 1e6
                });
            let key = format!(
                "{head}:{}:{}",
                cli_help::js::number_to_string(mtime),
                row["lastState"]["at"].as_str()?
            );
            if kept.is_none_or(|k| k["key"] != key.as_str()) {
                if let Some(lines) = measure(call, registry, &row, project, &folder).flatten() {
                    let mut entry = json!({"key": key, "at": row["lastState"]["at"]});
                    entry["added"] = lines["added"].clone();
                    entry["removed"] = lines["removed"].clone();
                    fresh.insert(row["id"].as_str()?.to_owned(), entry);
                    row["lines"] = lines;
                }
                out.push(row);
                continue;
            }
        }
        if let Some(kept) = kept {
            row["lines"] = json!({"added": kept["added"], "removed": kept["removed"]});
        }
        out.push(row);
    }
    Some((out, fresh))
}

/// withLineCounts' changeJson of the counts just measured over the cache as it is then; a cache
/// that does not read, or a busy lock, keeps none, as core's catch does.
pub(super) fn keep_line_counts(root: &Path, fresh: Map<String, Value>) {
    if fresh.is_empty() {
        return;
    }
    let file = root.join("sessions").join("line-counts.json");
    let _ = crate::shared::state::change_json_now::<(), ()>(&file, |current| {
        let mut next = match current {
            None => Map::new(),
            Some(current) => {
                match crate::shared::formats::schema::check(&line_cache(), Some(current)) {
                    Ok(Some(Value::Object(current))) => current,
                    _ => return crate::shared::state::Change::Fail(()),
                }
            }
        };
        next.extend(fresh);
        crate::shared::state::Change::Next(Value::Object(next), ())
    });
}

/// line-counts.ts `Cache`: each session's counts and the key and state time they were read at.
fn line_cache() -> crate::shared::formats::schema::S {
    let entry = crate::shared::formats::schema::obj(vec![
        ("key", crate::shared::formats::schema::text()),
        ("at", crate::shared::formats::schema::text()),
        (
            "added",
            crate::shared::formats::schema::num(f64::NEG_INFINITY, f64::INFINITY),
        ),
        (
            "removed",
            crate::shared::formats::schema::num(f64::NEG_INFINITY, f64::INFINITY),
        ),
    ]);
    crate::shared::formats::schema::record(entry)
}

/// line-counts.ts `measure`: the session's diff as `mesa diff` reads it (readSessionDiff)
/// counted; `Some(None)` where core throws, which leaves the row without counts.
fn measure(
    call: &Call,
    registry: &[Value],
    row: &Value,
    project: &str,
    folder: &str,
) -> Option<Option<Value>> {
    // readSessionDiff: from the top of the folder its agent works in.
    let top = match crate::git::command::git(folder, &["rev-parse", "--show-toplevel"]) {
        Some(Ok(out)) => crate::shared::formats::schema::js_trim(&out).to_owned(),
        _ => folder.to_owned(),
    };
    // sessionDiffBase: a worktree's recorded base while it is on its branch, else the default.
    let worktree = &row["worktree"];
    let mut base = None;
    if worktree.is_object() && worktree["path"].as_str() == Some(top.as_str()) {
        let Ok(on) = crate::git::command::current_branch(worktree["path"].as_str()?) else {
            return Some(None);
        };
        if on.as_deref() == worktree["branch"].as_str() {
            base = worktree["base"].as_str().map(str::to_owned);
        }
    }
    let Some(root) = registry.iter().find(|e| e["name"] == project) else {
        return Some(None);
    };
    let base = match base {
        Some(base) => Some(base),
        None => crate::worktrees::list::default_branch(call, project, root["path"].as_str()?)?,
    };
    // readBranchDiff: the checkout resolved, then a base that is there.
    let Ok(checkout) = crate::git::command::resolve_checkout(registry, project, Some(&top)) else {
        return Some(None);
    };
    let Some(base) = base.filter(|b| !b.is_empty()) else {
        return Some(None);
    };
    Some(
        match crate::git::branch_diff::read(&checkout, &base, &Default::default())? {
            Ok(diff) => Some(crate::git::command::diff_counts(&diff.patch)?),
            Err(_) => None,
        },
    )
}
