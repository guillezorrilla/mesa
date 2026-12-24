//! The pull request of a session's branch, on its board row (sessions/pull-requests.ts).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::sessions::board::faro::ms;
use crate::sessions::start::launch::GENERAL;

/// sessionBranch: the branch a Mesa session works on.
pub(super) fn branch_of(row: &Value) -> Option<&str> {
    [
        &row["gitBranch"],
        &row["worktree"]["branch"],
        &row["pending"]["branch"],
    ]
    .into_iter()
    .filter_map(Value::as_str)
    .find(|b| !b.is_empty())
}

/// withPullRequests: each managed row on a branch with a pull request in its project's
/// repository gets the newest one. One `gh pr list` per stale project (kept 60 s), the branches a
/// list cut at gh's limit misses asked one by one (at most 5 a look); gh missing or logged out
/// lists none. The rows, and the cache to write; anything that fails gives the rows none.
pub(super) fn pull_requests(
    root: &Path,
    registry: &[Value],
    rows: Vec<Value>,
    now_ms: i64,
) -> (Vec<Value>, Option<Value>) {
    // A pull request is never worth failing the board over.
    match with_pull_requests(root, registry, &rows, now_ms) {
        Some((pr_of, write)) => {
            let rows = rows
                .into_iter()
                .map(|mut row| {
                    if let Some(pr) = row["id"].as_str().and_then(|id| pr_of.get(id)) {
                        row["pr"] = pr.clone();
                    }
                    row
                })
                .collect();
            (rows, write)
        }
        None => (rows, None),
    }
}

/// How old a project's list may be before gh is asked again (pull-requests.ts FRESH_MS).
const FRESH_MS: i64 = 60_000;
/// How long a pull request cache entry is kept at all (pull-requests.ts KEEP_MS).
const KEEP_MS: i64 = 24 * 60 * 60_000;

/// At most this many branches are asked one by one per look (ASK_AT_ONCE).
const ASK_AT_ONCE: usize = 5;

/// `withPullRequests`' body: each session's pull request by id, and the cache to write.
fn with_pull_requests(
    root: &Path,
    registry: &[Value],
    rows: &[Value],
    now_ms: i64,
) -> Option<(HashMap<String, Value>, Option<Value>)> {
    let mut branches: Vec<(String, Branches)> = Vec::new();
    for row in rows.iter().filter(|r| r["managed"] == true) {
        let (Some(branch), Some(project)) = (
            branch_of(row),
            row["project"].as_str().filter(|p| *p != GENERAL),
        ) else {
            continue;
        };
        let at = match branches.iter().position(|(p, _)| p == project) {
            Some(at) => at,
            None => {
                branches.push((project.to_owned(), Vec::new()));
                branches.len() - 1
            }
        };
        let own = &mut branches[at].1;
        let id = row["id"].as_str().unwrap_or_default().to_owned();
        match own.iter_mut().find(|(b, _)| b == branch) {
            Some((_, ids)) => ids.push(id),
            None => own.push((branch.to_owned(), vec![id])),
        }
    }
    if branches.is_empty() {
        return Some((HashMap::new(), None));
    }
    let file = root.join("pr-branches.json");
    // readCache: a cache that does not read or validate is removed and read as none.
    let cached = crate::shared::state::read_json(&file)
        .and_then(|c| crate::shared::formats::schema::parse(&pr_cache(), c.as_ref())?)
        .and_then(|c| c.as_object().cloned());
    let mut known = match cached {
        Some(known) => known,
        None => {
            if file.exists() {
                let _ = std::fs::remove_file(&file);
            }
            Map::new()
        }
    };
    // `now - Date.parse(at)`: a date that does not parse is NaN, never stale and never kept.
    let age = |entry: &Value| ms(entry["at"].as_str()?).map(|t| now_ms - t);
    let names: HashSet<&str> = registry.iter().filter_map(|e| e["name"].as_str()).collect();
    // saveCache: projects no longer registered and entries a day old are dropped at each write.
    let prune = |known: &mut Map<String, Value>| {
        known.retain(|project, entry| {
            names.contains(project.as_str()) && age(entry).is_some_and(|a| a < KEEP_MS)
        });
    };
    let path_of = |project: &str| {
        registry
            .iter()
            .find(|e| e["name"] == project)
            .and_then(|e| e["path"].as_str())
            .map(str::to_owned)
    };
    // ghState, asked once a look and only once the look has gh work of its own.
    let mut ready: Option<bool> = None;
    let mut gh_ready = || {
        *ready.get_or_insert_with(|| {
            crate::shared::programs::cli_state::cli_state("gh", &["auth", "status"])
                .is_some_and(|s| s["state"] == "ready")
        })
    };
    let stale: Vec<String> = branches
        .iter()
        .map(|(p, _)| p.clone())
        .filter(|p| {
            known
                .get(p)
                .is_none_or(|e| age(e).is_some_and(|a| a >= FRESH_MS))
        })
        .collect();
    let mut write = false;
    if !stale.is_empty() {
        prune(&mut known);
        let at = crate::shared::state::iso(now_ms);
        // claimStale dates each entry now, keeping the rest of it, before gh is asked; each write
        // is in the schema's key order.
        for project in &stale {
            let mut entry = Map::new();
            entry.insert("at".into(), json!(at));
            entry.insert("pullRequests".into(), json!([]));
            if let Some(Value::Object(old)) = known.get(project) {
                for key in ["pullRequests", "limited", "asked"] {
                    if let Some(v) = old.get(key) {
                        entry.insert(key.into(), v.clone());
                    }
                }
            }
            known.insert(project.clone(), Value::Object(entry));
        }
        let ready = gh_ready();
        for project in &stale {
            let listed = match (ready, path_of(project)) {
                (true, Some(path)) => crate::git::pull_requests::list(&path).ok(),
                _ => None,
            };
            let entry = match listed {
                Some((prs, limited)) => {
                    let mut entry = json!({"at": at, "pullRequests": prs.iter().map(listed_of).collect::<Vec<_>>()});
                    if limited {
                        entry["limited"] = json!(true);
                    }
                    entry
                }
                // A list that failed (or no checkout to list in) keeps the last good one.
                None if ready => known
                    .get(project)
                    .cloned()
                    .unwrap_or_else(|| json!({"at": at, "pullRequests": []})),
                None => json!({"at": at, "pullRequests": []}),
            };
            known.insert(project.clone(), entry);
        }
        write = true;
    }
    // A list cut at gh's limit: the branches it misses, asked one by one (askMissed), each
    // claimed in its project's `asked` first.
    let asks: Vec<(String, String)> = branches
        .iter()
        .flat_map(|(project, by_branch)| {
            let entry = known.get(project).filter(|e| e.get("limited").is_some());
            let listed: Vec<&str> = entry
                .and_then(|e| e["pullRequests"].as_array())
                .into_iter()
                .flatten()
                .filter(|pr| pr["isCrossRepository"] != true)
                .filter_map(|pr| pr["headRefName"].as_str())
                .collect();
            let asked = entry.and_then(|e| e["asked"].as_array());
            by_branch
                .iter()
                .filter(|(b, _)| {
                    entry.is_some()
                        && !listed.contains(&b.as_str())
                        && !asked.is_some_and(|a| a.contains(&json!(b)))
                })
                .map(|(b, _)| (project.clone(), b.clone()))
                .collect::<Vec<_>>()
        })
        .take(ASK_AT_ONCE)
        .collect();
    if !asks.is_empty() {
        prune(&mut known);
        let mut claimed = Vec::new();
        for (project, branch) in asks {
            let Some(Value::Object(entry)) = known.get_mut(&project) else {
                continue;
            };
            let asked = entry.entry("asked").or_insert_with(|| json!([]));
            if asked.as_array().is_some_and(|a| a.contains(&json!(branch))) {
                continue;
            }
            if let Value::Array(asked) = asked {
                asked.push(json!(branch));
            }
            claimed.push((project, branch));
            write = true;
        }
        if !claimed.is_empty() && gh_ready() {
            for (project, branch) in claimed {
                let prs = path_of(&project)
                    .and_then(|path| crate::git::pull_requests::of_branch(&path, &branch).ok())
                    .unwrap_or_default();
                if let Some(list) = known
                    .get_mut(&project)
                    .and_then(|e| e["pullRequests"].as_array_mut())
                {
                    list.extend(prs.iter().map(listed_of));
                }
            }
        }
    }
    let mut pr_of: HashMap<String, Value> = HashMap::new();
    for (project, by_branch) in &branches {
        for pr in known
            .get(project)
            .and_then(|e| e["pullRequests"].as_array())
            .into_iter()
            .flatten()
        {
            if pr["isCrossRepository"] == true {
                continue;
            }
            let Some((_, ids)) = by_branch
                .iter()
                .find(|(b, _)| pr["headRefName"] == b.as_str())
            else {
                continue;
            };
            for id in ids {
                pr_of.entry(id.clone()).or_insert_with(
                    || json!({"number": pr["number"], "state": pr["state"], "url": pr["url"]}),
                );
            }
        }
    }
    Some((pr_of, write.then(|| Value::Object(known))))
}

/// `listedOf`: a pull request as the cache keeps it.
fn listed_of(pr: &Value) -> Value {
    json!({
        "number": pr["number"],
        "state": crate::git::pull_requests::card_state(pr),
        "url": pr["url"],
        "headRefName": pr["headRefName"],
        "isCrossRepository": pr["isCrossRepository"],
    })
}

/// A project's branches, each with the sessions on it, in the order rows name them.
type Branches = Vec<(String, Vec<String>)>;

/// The pull request cache's schema (pull-requests.ts `Cache`), its URLs read as `HttpsUrl`.
fn pr_cache() -> crate::shared::formats::schema::S {
    use crate::shared::formats::schema::*;
    let url = Matches(crate::prs::list::https_url);
    record(obj(vec![
        ("at", text()),
        (
            "pullRequests",
            list(obj(vec![
                ("number", num(f64::NEG_INFINITY, f64::INFINITY)),
                ("state", Enum(&["open", "draft", "merged", "closed"])),
                ("url", url),
                ("headRefName", text()),
                ("isCrossRepository", Bool),
            ])),
        ),
        ("limited", opt(Only(json!(true)))),
        ("asked", opt(list(text()))),
    ]))
}
