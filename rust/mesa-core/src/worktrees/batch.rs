//! `mesa worktrees preview --action remove --stale` and its apply: a project's finished worktrees
//! (worktrees/stale.rs) removed under one token, each through the guarded remove
//! (worktrees/apply.rs) and with its merged branch, stopping at the first that changed or failed.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{last_failure, quietly, say_data, usage_error};
use crate::worktrees::apply::{Past, remove};
use crate::worktrees::list::{format_bytes, measure_sizes};
use crate::worktrees::stale::{Rule, Scan, changed, idle_days, scan, total};

/// One worktree the token covers: its path, its own remove preview's token, and when the scan found
/// it last active, as an ignored file's edit shows only there.
pub(crate) type Item = (String, String, String);

/// The batch's token: every item, so the apply knows what was shown and which one changed since.
fn token_of(items: &[Item]) -> String {
    crate::shared::base64url::encode(json!(items).to_string().as_bytes())
}

fn items_of(token: &str) -> Option<Vec<Item>> {
    let text = String::from_utf8(crate::shared::base64url::decode(token)?).ok()?;
    serde_json::from_str(&text).ok()
}

/// `f`'s value, or the message of the failure it would have said.
pub(crate) fn attempt<T>(f: impl FnOnce() -> Result<T, ExitCode>) -> Result<T, String> {
    quietly(f).map_err(|_| last_failure().map_or("it could not be read".into(), |(_, m)| m))
}

/// The worktrees of `scan` as the apply takes them: each one's remove preview must refuse nothing
/// but what a merged branch settles, at the commit the scan found merged. One that does not is moved
/// to `left_out` with why.
pub(crate) fn items(call: &Call, project: &str, scan: &mut Scan) -> Vec<Item> {
    let mut items = Vec::new();
    for row in std::mem::take(&mut scan.rows) {
        let path = row["path"].as_str().unwrap_or_default().to_owned();
        match removable(call, project, &path) {
            Ok((preview, _)) if scan.heads.get(&path) != Some(&preview["head"]) => {
                scan.left_out.push((path, "it has new commits".into()));
            }
            Ok((preview, _)) => {
                let s = |value: &Value| value.as_str().unwrap_or_default().to_owned();
                items.push((path, s(&preview["token"]), s(&row["lastActivity"])));
                scan.rows.push(row);
            }
            Err(why) => scan.left_out.push((path, why)),
        }
    }
    items
}

/// The remove preview of a finished worktree and the main checkout, or why it may not go.
fn removable(call: &Call, project: &str, path: &str) -> Result<(Value, String), String> {
    let (preview, root) =
        attempt(|| crate::worktrees::preview::preview(call, project, "remove", Some(path)))?;
    let changes = crate::worktrees::preview::words(&preview["changes"]).join("\0");
    if let Some(changed) = changed(&changes) {
        return Err(changed);
    }
    if preview["allowed"] != true && preview["forceable"] != true {
        return Err(crate::worktrees::preview::words(&preview["reasons"]).join("; "));
    }
    let marks = crate::worktrees::marks::read(call).map_err(|f| f.message)?;
    if marks.get(path).is_some_and(|m| m["pinned"] == true) {
        return Err("it is pinned".into());
    }
    Ok((preview, root))
}

pub(crate) fn preview(call: &Call) -> Result<ExitCode, ExitCode> {
    let project = call.arg("project");
    let rule = Rule {
        idle_days: idle_days(call)?,
        only: &call.values.values("only"),
        unattended: false,
    };
    let mut scan = scan(call, project, &rule, |_, _, _| {})?;
    let items = items(call, project, &mut scan);
    let left_out: Vec<Value> = scan
        .left_out
        .iter()
        .map(|(path, why)| json!({"path": path, "reason": why}))
        .collect();
    let data = json!({
        "action": "remove",
        "project": project,
        "token": token_of(&items),
        "rows": scan.rows,
        "totalBytes": scan.total_bytes(),
        "unknown": scan.unknown,
        "leftOut": left_out,
    });
    let text = crate::worktrees::stale::text(&scan);
    Ok(say_data(call.json, &data, &text))
}

/// What a batch removed, and where it stopped.
pub(crate) struct Removed {
    /// Each gone worktree's `path`, `branch`, `sizeBytes`, and `branchKept` when its branch stayed.
    pub rows: Vec<Value>,
    /// The one that stopped it: `path`, `branch` and `message`.
    pub failed: Option<Value>,
    /// The ones after it, untouched.
    pub left: Vec<String>,
}

/// Every one of `items` removed in turn until one changed since its token or fails; `step` hears
/// the one being removed and the rows gone before it.
pub(crate) fn remove_all(
    call: &Call,
    project: &str,
    items: &[Item],
    step: impl Fn(&str, &[Value]),
) -> Removed {
    let mut done = Removed {
        rows: Vec::new(),
        failed: None,
        left: Vec::new(),
    };
    for (i, item) in items.iter().enumerate() {
        step(&item.0, &done.rows);
        match remove_one(call, project, item) {
            Ok(row) => done.rows.push(row),
            Err(message) => {
                done.failed = Some(json!({"path": item.0, "message": message}));
                done.left = items[i + 1..]
                    .iter()
                    .map(|(path, ..)| path.clone())
                    .collect();
                break;
            }
        }
    }
    done
}

/// One finished worktree and its merged branch removed, its facts still those of its token.
fn remove_one(call: &Call, project: &str, item: &Item) -> Result<Value, String> {
    let (preview, root) = still(call, project, item)?;
    remove_still(call, project, &item.0, &preview, &root)
}

/// `removable` with the facts of the item's token, or what changed since.
pub(crate) fn still(
    call: &Call,
    project: &str,
    (path, token, active): &Item,
) -> Result<(Value, String), String> {
    let (preview, root) = removable(call, project, path)?;
    if preview["token"] != token.as_str() {
        return Err("it changed since the scan".into());
    }
    let last = crate::worktrees::stale::last_activity(path).map(crate::shared::state::iso);
    if last.as_ref() != Some(active) {
        return Err("it was active since the scan".into());
    }
    Ok((preview, root))
}

/// The worktree `still` found unchanged removed, with its merged branch.
pub(crate) fn remove_still(
    call: &Call,
    project: &str,
    path: &str,
    preview: &Value,
    root: &str,
) -> Result<Value, String> {
    let sizes = crate::profile::context::path_of(call, "worktreeSizes");
    let bytes = measure_sizes(Path::new(&sizes), &[path.to_owned()], false)
        .map_err(|f| f.message)?
        .first()
        .and_then(|(bytes, _)| *bytes);
    attempt(|| remove(call, project, root, preview, Past::Merged))?;
    let mut row = json!({
        "path": path,
        "branch": preview["branch"],
        "sizeBytes": bytes.map_or(Value::Null, crate::shared::js_json::number),
    });
    if let Err(why) = delete_branch(root, preview) {
        row["branchKept"] = json!(why);
    }
    Ok(row)
}

/// The removed worktree's branch deleted, if it still ends at the commit that is merged. Git's own
/// `-d` refuses a squash merge, so the scan's check stands for it.
fn delete_branch(root: &str, preview: &Value) -> Result<(), String> {
    let branch = preview["branch"].as_str().unwrap_or_default();
    let run = |args: &[&str]| {
        let ran = crate::git::command::command(root, args, 5).map_err(|f| f.message)?;
        if ran.ok {
            Ok(ran.stdout)
        } else {
            Err(ran.detail().unwrap_or_default().to_owned())
        }
    };
    let head = run(&["rev-parse", "--verify", &format!("refs/heads/{branch}")])?;
    if preview["head"] != crate::shared::schema::js_trim(&head) {
        return Err("it has new commits".into());
    }
    run(&["branch", "-D", "--", branch]).map(|_| ())
}

pub(crate) fn apply(call: &Call) -> Result<ExitCode, ExitCode> {
    let (json, project) = (call.json, call.arg("project"));
    crate::projects::registry::open_project(call, project)?;
    let Some(items) = items_of(call.flag("token")) else {
        return Err(usage_error(
            json,
            "not a token of worktrees preview --stale; preview again",
        ));
    };
    let progress = crate::worktrees::progress::Progress::start(call, project, "remove");
    let done = remove_all(call, project, &items, |path, rows| {
        progress.step(json!({
            "done": rows.len(), "total": items.len(), "rows": rows, "current": path,
        }));
    });
    let freed = total(&done.rows);
    let mut text = said(done.rows.len(), &freed);
    let mut data = json!({
        "action": "remove",
        "project": project,
        "rows": done.rows,
        "freedBytes": freed,
        "left": done.left,
    });
    let warning = done.failed.as_ref().map(|f| {
        let s = |key: &str| f[key].as_str().unwrap_or_default();
        format!("stopped at {}: {}", s("path"), s("message"))
    });
    for row in &done.rows {
        if let Some(why) = row["branchKept"].as_str() {
            text.push_str(&format!(
                "\nkept branch {}: {why}",
                row["branch"].as_str().unwrap_or_default()
            ));
        }
    }
    if let Some(failed) = done.failed {
        data["failed"] = failed;
    }
    Ok(crate::receipts::write::recorded(
        json,
        data,
        &text,
        (Value::Null, warning),
    ))
}

/// `removed 2 worktrees, freed 1.3 GB`.
fn said(n: usize, freed: &Value) -> String {
    format!(
        "removed {n} {}, freed {}",
        if n == 1 { "worktree" } else { "worktrees" },
        format_bytes(freed.as_f64().unwrap_or(0.0))
    )
}

#[cfg(test)]
mod tests {
    use super::{items_of, token_of};

    #[test]
    fn a_token_reads_back_as_the_worktrees_it_covers() {
        let items = vec![
            ["/code/tide pool", "ab12", "2026-01-02T03:04:05.000Z"]
                .map(str::to_owned)
                .into(),
        ];
        assert_eq!(items_of(&token_of(&items)), Some(items));
        assert_eq!(items_of("not a token"), None);
        assert_eq!(items_of("abc123"), None);
    }
}
