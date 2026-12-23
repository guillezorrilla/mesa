//! `mesa worktrees preview` (worktrees/preview.ts `previewWorktreeAction`, facts.ts
//! `checkoutFacts` and `cleanupFacts`, reasons.ts `worktreeReasons`): what a remove, recycle,
//! trash or cleanup would change, whether it may, and the token over every fact it read that
//! `worktrees apply` (worktrees/apply.rs) checks again.

use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::worktrees::list::Inventory;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let (project, action) = (call.arg("project"), call.flag("action"));
    if call.values.given("stale") {
        return Some(crate::worktrees::cleanup::batch::preview(call).unwrap_or_else(|code| code));
    }
    Some(match preview(call, project, action, call.one("checkout")) {
        Ok((data, _)) => {
            let reasons = words(&data["reasons"]);
            let head = if data["allowed"] == true {
                "ready".to_owned()
            } else {
                reasons.join("; ")
            };
            let text = format!("{head}: {}", words(&data["paths"]).join(", "));
            say_data(call.json, &data, &text)
        }
        Err(code) => code,
    })
}

/// A JSON list of strings, as strings.
pub(crate) fn words(list: &Value) -> Vec<String> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|w| w.as_str().map(str::to_owned))
        .collect()
}

/// facts.ts `present`: anything at `path`, a broken link included.
pub(crate) fn present(path: &str) -> bool {
    Path::new(path).symlink_metadata().is_ok()
}

/// `fingerprint`: the sha256 of the facts as JSON.stringify writes them.
fn fingerprint(facts: &Value) -> String {
    Sha256::digest(crate::shared::formats::js_json::compact(facts).as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `previewWorktreeAction`: the preview, and the project's main checkout; or core's answer.
pub(crate) fn preview(
    call: &Call,
    project: &str,
    action: &str,
    selected: Option<&str>,
) -> Result<(Value, String), ExitCode> {
    let json = call.json;
    let inventory = crate::worktrees::list::inventory(call, project)?;
    // projectWorktrees: the main checkout among the rows.
    let root = inventory
        .rows
        .iter()
        .find(|r| r["main"] == true)
        .and_then(|r| r["path"].as_str())
        .map(str::to_owned)
        .ok_or_else(|| {
            Failure::new("usage", format!("{project} has no main checkout")).answer(json)
        })?;
    let data = if action == "cleanup" {
        cleanup(&inventory, project, &root)
    } else {
        checkout(call, &inventory, project, &root, action, selected).map_err(|f| f.answer(json))?
    };
    Ok((data, root))
}

/// `cleanupFacts` and the cleanup's preview: the stale registrations whose folder is gone.
fn cleanup(inventory: &Inventory, project: &str, root: &str) -> Value {
    let stale: Vec<&str> = inventory
        .rows
        .iter()
        .filter(|r| r["state"] == "stale")
        .filter_map(|r| r["path"].as_str())
        .collect();
    let mut missing: Vec<&str> = stale.iter().copied().filter(|p| !present(p)).collect();
    missing.sort_unstable();
    let holders: Vec<String> = missing
        .iter()
        .flat_map(|p| references(&inventory.records, project, root, p))
        .collect();
    // `git worktree prune` takes every prunable registration, not only the missing ones shown.
    let on_disk = stale.iter().filter(|p| present(p));
    let mut blocked = Vec::new();
    if missing.is_empty() {
        blocked.push("no missing worktrees to clean".to_owned());
    }
    if !holders.is_empty() {
        blocked.push("a session still references a missing worktree".to_owned());
    }
    blocked.extend(
        on_disk.map(|p| format!("{p} is prunable but still on disk; repair or remove it first")),
    );
    let rows: Vec<Value> = inventory
        .rows
        .iter()
        .map(|r| {
            let mut row = Map::new();
            for key in ["path", "head", "branch", "state"] {
                if let Some(v) = r.get(key) {
                    row.insert(key.into(), v.clone());
                }
            }
            Value::Object(row)
        })
        .collect();
    let token = fingerprint(&json!({
        "action": "cleanup", "project": project, "rows": rows, "paths": missing, "holders": holders,
    }));
    json!({
        "action": "cleanup", "project": project, "token": token, "paths": missing,
        "holders": holders, "changes": [], "ignored": [], "unpublished": false,
        "allowed": blocked.is_empty(), "reasons": blocked, "forceable": false,
    })
}

/// `checkoutFacts` of the selected linked worktree, then its preview.
fn checkout(
    call: &Call,
    inventory: &Inventory,
    project: &str,
    root: &str,
    action: &str,
    selected: Option<&str>,
) -> Result<Value, Failure> {
    let selected = selected
        .filter(|s| s.starts_with('/'))
        .ok_or_else(|| Failure::new("usage", "select an absolute linked worktree path"))?;
    let path = std::fs::canonicalize(selected)
        .ok()
        .and_then(|p| p.into_os_string().into_string().ok())
        .ok_or_else(|| Failure::new("not_found", format!("worktree {selected} is unavailable")))?;
    let row = inventory
        .rows
        .iter()
        .find(|r| r["path"] == path.as_str() && r["main"] != true)
        .ok_or_else(|| Failure::new("usage", format!("{path} is not a linked project worktree")))?;
    let stat = std::fs::symlink_metadata(&path)
        .map_err(|e| Failure::internal(crate::shared::state::node_error(&e, "lstat", &path)))?;
    let records = &inventory.records;
    let holders = references(records, project, root, &path);
    let live: Vec<String> =
        crate::sessions::record::holders::checkout_holders(records, project, root, &path)
            .into_iter()
            .filter_map(|r| r["id"].as_str().map(str::to_owned))
            .collect();
    let base = if action == "recycle" {
        crate::worktrees::list::default_ref(call, project, root)?
    } else {
        None
    };
    let git = |cwd: &str, args: &[&str]| -> Result<String, Failure> {
        // requireGit: mustGit's minute, its failure a usage error.
        Ok(crate::git::command::must(
            cwd,
            args,
            &format!("git {} failed", args[0]),
            60,
        )?)
    };
    let status = git(
        &path,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )?;
    // One row per ignored folder, not per file: node_modules alone can list 100k paths.
    let ignored_output = git(
        &path,
        &[
            "ls-files",
            "--others",
            "--ignored",
            "--exclude-standard",
            "--directory",
            "-z",
        ],
    )?;
    let branch = row["branch"].as_str();
    let head = row["head"].as_str();
    let (tracked, track) = match branch {
        Some(b) => {
            let refname = format!("refs/heads/{b}");
            let out = git(
                root,
                &[
                    "for-each-ref",
                    "--format=%(upstream:short)%00%(upstream:track)",
                    &refname,
                ],
            )?;
            let mut parts = crate::shared::formats::schema::js_trim(&out).split('\0');
            let tracked = parts.next().unwrap_or_default().to_owned();
            (tracked, parts.next().unwrap_or_default().to_owned())
        }
        None => (String::new(), String::new()),
    };
    // A deleted remote branch (a merged PR) is no upstream; `containing` decides then.
    let upstream = if track == "[gone]" {
        String::new()
    } else {
        tracked
    };
    let ahead = match branch.filter(|_| !upstream.is_empty()) {
        Some(b) => {
            let range = format!("{upstream}..{b}");
            let out = git(root, &["rev-list", "--count", &range])?;
            Some(crate::shared::formats::js_json::number_of(
                crate::shared::formats::schema::js_trim(&out),
            ))
        }
        None => None,
    };
    let containing = match head {
        Some(h) => {
            let contains = format!("--contains={h}");
            let out = git(
                root,
                &[
                    "for-each-ref",
                    &contains,
                    "--format=%(refname)",
                    "refs/remotes",
                ],
            )?;
            out.split('\n').filter(|l| !l.is_empty()).count()
        }
        None => 0,
    };
    let unpublished = ahead.unwrap_or(0.0) > 0.0 || branch.is_none() || containing == 0;
    let teardown = if action == "remove" {
        Some(teardown_script(call, project)?)
    } else {
        None
    };
    let changes: Vec<&str> = status.split('\0').filter(|s| !s.is_empty()).collect();
    let ignored: Vec<&str> = ignored_output
        .split('\0')
        .filter(|s| !s.is_empty())
        .collect();
    let state = row["state"].as_str().unwrap_or_default();
    // The token covers every fact the decision and the apply rely on.
    let mut facts = Map::new();
    let mut put = |key: &str, v: Value| {
        facts.insert(key.into(), v);
    };
    put("action", json!(action));
    put("project", json!(project));
    put("path", json!(path));
    if let Some(b) = branch {
        put("branch", json!(b));
    }
    if let Some(h) = head {
        put("head", json!(h));
    }
    put("state", json!(state));
    put(
        "inode",
        crate::shared::formats::js_json::number(stat.ino() as f64),
    );
    put(
        "device",
        crate::shared::formats::js_json::number(stat.dev() as f64),
    );
    put("holders", json!(holders));
    put("status", json!(status));
    put("ignoredOutput", json!(ignored_output));
    put("upstream", json!(upstream));
    if let Some(a) = ahead {
        put("ahead", crate::shared::formats::js_json::number(a));
    }
    put("unpublished", json!(unpublished));
    if let Some(t) = teardown.as_ref() {
        put("teardown", json!(t));
    }
    if let Some(b) = base.as_ref() {
        put("base", json!(b));
    }
    let token = fingerprint(&Value::Object(facts));
    let destination = (action == "trash").then(|| {
        let name = Path::new(&path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let recycle = crate::profile::context::path_of(call, "root");
        format!("{recycle}/recycle/{project}/{name}-{}", &token[..12])
    });
    let decision = Decision {
        state,
        branch: branch.is_some(),
        live: &live,
        holders: holders.len(),
        changes: changes.len(),
        ignored: ignored.len(),
        unpublished,
        base: base.is_some(),
        destination_taken: destination.as_deref().is_some_and(present),
    };
    let (blocked, work) = reasons(&decision, action);
    let forceable = blocked.is_empty() && !work.is_empty();
    let reasons: Vec<String> = blocked.into_iter().chain(work).collect();
    let mut data = Map::new();
    let mut put = |key: &str, v: Value| {
        data.insert(key.into(), v);
    };
    put("action", json!(action));
    put("project", json!(project));
    put("token", json!(token));
    put("paths", json!([path]));
    if let Some(b) = branch {
        put("branch", json!(b));
    }
    if let Some(h) = head {
        put("head", json!(h));
    }
    put("state", json!(state));
    put("holders", json!(holders));
    put("changes", json!(changes));
    put("ignored", json!(ignored));
    if !upstream.is_empty() {
        put("upstream", json!(upstream));
    }
    if let Some(a) = ahead {
        put("ahead", crate::shared::formats::js_json::number(a));
    }
    put("unpublished", json!(unpublished));
    if let Some(t) = teardown {
        put("teardown", json!(t));
    }
    if let Some(d) = destination {
        put("destination", json!(d));
    }
    if let Some(b) = base {
        put("base", json!(b));
    }
    put("allowed", json!(reasons.is_empty()));
    put("reasons", json!(reasons));
    put("forceable", json!(forceable));
    Ok(Value::Object(data))
}

/// settings.ts `worktreeScript(profile, findProject(profile, project), 'teardown')`.
fn teardown_script(call: &Call, project: &str) -> Result<Vec<String>, Failure> {
    let config =
        crate::profile::config::read(Path::new(&crate::profile::context::path_of(call, "config")))?
            .unwrap_or_default();
    let registry = crate::projects::registry::registry_read(Path::new(
        &crate::profile::context::path_of(call, "registry"),
    ))?;
    let entry = registry
        .iter()
        .find(|e| e["name"] == project)
        .ok_or_else(|| {
            Failure::new(
                "not_found",
                format!("no project named {project}; see mesa projects"),
            )
        })?;
    let own = crate::projects::registry::project_full(entry["path"].as_str().unwrap_or_default())?;
    crate::worktrees::create::script(&config, &own, entry, "teardown")
}

/// facts.ts `references`: every session that references the worktree, running or retaining it.
fn references(records: &[Value], project: &str, root: &str, path: &str) -> Vec<String> {
    let live = crate::sessions::record::holders::checkout_holders(records, project, root, path);
    let retained = records.iter().filter(|r| {
        crate::sessions::record::holders::held(r)
            .iter()
            .any(|(of, worktree)| {
                of == project
                    && worktree["path"]
                        .as_str()
                        .is_some_and(|w| crate::sessions::record::holders::real(w) == path)
            })
    });
    let mut ids: Vec<String> = live
        .into_iter()
        .chain(retained)
        .filter_map(|r| r["id"].as_str().map(str::to_owned))
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// reasons.ts `CheckoutDecision`: what decides an action on one linked worktree.
struct Decision<'a> {
    state: &'a str,
    branch: bool,
    live: &'a [String],
    holders: usize,
    changes: usize,
    ignored: usize,
    unpublished: bool,
    base: bool,
    destination_taken: bool,
}

/// `worktreeReasons` for a checkout: `blocked` is what no force passes, `work` the local work a
/// remove would lose, which a confirmed force removes anyway.
fn reasons(d: &Decision, action: &str) -> (Vec<String>, Vec<String>) {
    let mut blocked = Vec::new();
    let mut add = |on: bool, why: String| {
        if on {
            blocked.push(why);
        }
    };
    let state_ok = d.state == "ready"
        || d.state == "detached"
        || (action == "remove" && d.state == "recycled");
    add(!state_ok, format!("worktree is {}", d.state));
    add(
        !d.live.is_empty(),
        format!(
            "session {} runs in this worktree; stop it first",
            d.live.join(", ")
        ),
    );
    let referenced = d.holders > d.live.len();
    add(
        action == "trash" && referenced,
        "a session still references this worktree".into(),
    );
    add(
        action == "recycle" && d.changes > 0,
        "worktree has uncommitted changes; commit, stash, or trash it".into(),
    );
    add(
        action == "recycle" && !d.base,
        "no default branch to reset to".into(),
    );
    // A branch keeps its commits through a recycle; a detached HEAD's would be left to the reflog.
    add(
        action == "recycle" && !d.branch && d.unpublished,
        "detached HEAD has commits no branch holds; make a branch or trash it".into(),
    );
    add(
        d.destination_taken,
        "recycle destination already exists".into(),
    );
    let mut work = Vec::new();
    if action == "remove" {
        let lost = [
            (referenced, "a session still references this worktree"),
            (d.changes > 0, "worktree has changed or untracked files"),
            (d.ignored > 0, "worktree has ignored files"),
            (
                d.unpublished,
                "branch has unpublished commits or is detached",
            ),
        ];
        work.extend(
            lost.iter()
                .filter(|(on, _)| *on)
                .map(|(_, why)| (*why).to_owned()),
        );
    }
    (blocked, work)
}

#[cfg(test)]
mod tests {
    use super::{Decision, fingerprint, reasons};
    use serde_json::json;

    fn decision(state: &str) -> Decision<'_> {
        Decision {
            state,
            branch: true,
            live: &[],
            holders: 0,
            changes: 1,
            ignored: 0,
            unpublished: true,
            base: true,
            destination_taken: false,
        }
    }

    #[test]
    fn a_remove_past_local_work_is_forceable_a_recycle_with_changes_is_not() {
        let (blocked, work) = reasons(&decision("ready"), "remove");
        assert!(blocked.is_empty());
        assert_eq!(
            work,
            [
                "worktree has changed or untracked files",
                "branch has unpublished commits or is detached"
            ]
        );
        let (blocked, work) = reasons(&decision("recycled"), "recycle");
        assert_eq!(
            blocked,
            [
                "worktree is recycled",
                "worktree has uncommitted changes; commit, stash, or trash it"
            ]
        );
        assert!(work.is_empty());
    }

    #[test]
    fn fingerprints_the_facts_as_json_stringify_writes_them() {
        // createHash('sha256').update('{"a":1}').digest('hex')
        assert_eq!(
            fingerprint(&json!({"a": 1})),
            "015abd7f5cc57a2dd94b7590f04ad8084273905ee33ec5cebeae62276a97f862"
        );
    }
}
