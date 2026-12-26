//! The pull request of a session's branch, on its board row (sessions/pull-requests.ts).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::sessions::board::faro::ms;
use crate::sessions::start::launch::GENERAL;
use crate::shared::state::{self, Change};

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
/// lists none. Concurrent looks use the last saved list without waiting.
pub(super) fn pull_requests(
    root: &Path,
    registry: &[Value],
    mut rows: Vec<Value>,
    now_ms: i64,
) -> Vec<Value> {
    let pr_of = with_pull_requests(root, registry, &rows, now_ms);
    for row in &mut rows {
        if let Some(pr) = row["id"].as_str().and_then(|id| pr_of.get(id)) {
            row["pr"] = pr.clone();
        }
    }
    rows
}

/// How old a project's list may be before gh is asked again (pull-requests.ts FRESH_MS).
const FRESH_MS: i64 = 60_000;
/// How long a pull request cache entry is kept at all (pull-requests.ts KEEP_MS).
const KEEP_MS: i64 = 24 * 60 * 60_000;

/// At most this many branches are asked one by one per look (ASK_AT_ONCE).
const ASK_AT_ONCE: usize = 5;

/// Each session's pull request by id.
fn with_pull_requests(
    root: &Path,
    registry: &[Value],
    rows: &[Value],
    now_ms: i64,
) -> HashMap<String, Value> {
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
        return HashMap::new();
    }
    let file = root.join("pr-branches.json");
    let cached = state::read_json(&file);
    let snapshot = cached.as_ref().and_then(Option::as_ref);
    let mut known = match crate::shared::formats::schema::parse(&pr_cache(), snapshot) {
        Some(Some(Value::Object(entries))) => entries,
        _ => Map::new(),
    };
    let stale: Vec<_> = branches
        .iter()
        .map(|(p, _)| p.as_str())
        .filter(|p| {
            known
                .get(*p)
                .is_none_or(|e| age(e, now_ms).is_some_and(|a| a >= FRESH_MS))
        })
        .collect();
    if !stale.is_empty() || !missed(&branches, &known).is_empty() {
        // A broken JSON file cannot be changed by change_json_now.
        if cached.is_none()
            && let Some(Ok(_lock)) = state::Lock::wait_file(&file, 0)
            && state::read_json(&file).is_none()
        {
            let _ = std::fs::remove_file(&file);
        }
        // Claim before gh. A busy cache or a newer snapshot leaves the refresh to that look.
        let _ = state::change_json_now::<(), ()>(&file, |current| {
            if current != snapshot {
                return Change::Fail(());
            }
            refresh(&mut known, registry, &branches, &stale, now_ms);
            Change::Next(Value::Object(known.clone()), ())
        });
    }
    match_sessions(&branches, &known)
}

fn age(entry: &Value, now_ms: i64) -> Option<i64> {
    Some(now_ms - ms(entry["at"].as_str()?)?)
}

fn refresh(
    known: &mut Map<String, Value>,
    registry: &[Value],
    branches: &[(String, Branches)],
    stale: &[&str],
    now_ms: i64,
) {
    let names: HashSet<&str> = registry.iter().filter_map(|e| e["name"].as_str()).collect();
    known.retain(|project, entry| {
        names.contains(project.as_str()) && age(entry, now_ms).is_some_and(|a| a < KEEP_MS)
    });
    let path_of = |project: &str| {
        registry
            .iter()
            .find(|e| e["name"] == project)
            .and_then(|e| e["path"].as_str())
    };
    let ready =
        crate::prs::reach::provider::state_of("github").is_some_and(|s| s["state"] == "ready");
    let at = state::iso(now_ms);
    for &project in stale {
        let Some(path) = path_of(project) else {
            continue;
        };
        let listed = ready
            .then(|| crate::git::pull_requests::list(path))
            .and_then(Result::ok);
        let entry = match listed {
            Some((prs, limited)) => {
                let mut entry = json!({"at": at, "pullRequests": prs.iter().map(listed_of).collect::<Vec<_>>()});
                if limited {
                    entry["limited"] = json!(true);
                }
                entry
            }
            // A failed list keeps the last good one, including its branch answers.
            None if ready && known.contains_key(project) => {
                known[project]["at"] = json!(at);
                continue;
            }
            None => json!({"at": at, "pullRequests": []}),
        };
        known.insert(project.to_owned(), entry);
    }
    for (project, branch) in missed(branches, known) {
        let Some(Value::Object(entry)) = known.get_mut(&project) else {
            continue;
        };
        let asked = entry.entry("asked").or_insert_with(|| json!([]));
        if let Value::Array(asked) = asked {
            asked.push(json!(branch));
        }
        if ready
            && let Some(path) = path_of(&project)
            && let Ok(prs) = crate::git::pull_requests::of_branch(path, &branch)
            && let Some(list) = entry.get_mut("pullRequests").and_then(Value::as_array_mut)
        {
            list.extend(prs.iter().map(listed_of));
        }
    }
}

fn missed(branches: &[(String, Branches)], known: &Map<String, Value>) -> Vec<(String, String)> {
    branches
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
        .collect()
}

fn match_sessions(
    branches: &[(String, Branches)],
    known: &Map<String, Value>,
) -> HashMap<String, Value> {
    let mut pr_of: HashMap<String, Value> = HashMap::new();
    for (project, by_branch) in branches {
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
    pr_of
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
    let url = Matches(crate::shared::formats::https_url::https_url);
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
