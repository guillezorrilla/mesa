//! A finished worktree (worktrees/cleanup/finished.rs) removed with its merged branch through the guarded
//! remove (worktrees/apply.rs), only while its facts are those of the scan that found it: what the
//! batch (worktrees/cleanup/batch.rs) and the sweep (worktrees/cleanup/sweep.rs) share.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{last_failure, quietly};
use crate::shared::state::iso;
use crate::worktrees::apply::{Past, remove};
use crate::worktrees::cleanup::finished::{changed, last_activity};
use crate::worktrees::cleanup::scan::Scan;
use crate::worktrees::marks::is_pinned;
use crate::worktrees::preview;
use crate::worktrees::sizes::sizes_of;

/// A finished worktree to remove, and the facts it is removed under.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item {
    pub path: String,
    /// Its own remove preview's token.
    pub token: String,
    /// When the scan found it last active, as an ignored file's edit shows only there.
    pub last_activity: String,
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
                items.push(Item {
                    path,
                    token: s(&preview["token"]),
                    last_activity: s(&row["lastActivity"]),
                });
                scan.rows.push(row);
            }
            Err(why) => scan.left_out.push((path, why)),
        }
    }
    items
}

/// The remove preview of a finished worktree and the main checkout, or why it may not go.
fn removable(call: &Call, project: &str, path: &str) -> Result<(Value, String), String> {
    let (preview, root) = attempt(|| preview::preview(call, project, "remove", Some(path)))?;
    let changes = preview::words(&preview["changes"]).join("\0");
    if let Some(changed) = changed(&changes) {
        return Err(changed);
    }
    if preview["allowed"] != true && preview["forceable"] != true {
        return Err(preview::words(&preview["reasons"]).join("; "));
    }
    if is_pinned(
        &crate::worktrees::marks::read(call).map_err(|f| f.message)?,
        path,
    ) {
        return Err("it is pinned".into());
    }
    Ok((preview, root))
}

/// `removable` with the facts of the item's token, or what changed since.
pub(crate) fn still(call: &Call, project: &str, item: &Item) -> Result<(Value, String), String> {
    let (preview, root) = removable(call, project, &item.path)?;
    if preview["token"] != item.token.as_str() {
        return Err("it changed since the scan".into());
    }
    let last = last_activity(&item.path).map(iso);
    if last.as_ref() != Some(&item.last_activity) {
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
    let sizes = sizes_of(call, &[path.to_owned()], false).map_err(|f| f.message)?;
    let bytes = sizes
        .into_iter()
        .next()
        .map_or(Value::Null, |(bytes, _)| bytes);
    attempt(|| remove(call, project, root, preview, Past::Merged))?;
    let mut row = json!({
        "path": path,
        "branch": preview["branch"],
        "sizeBytes": bytes,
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
    if preview["head"] != crate::shared::formats::schema::js_trim(&head) {
        return Err("it has new commits".into());
    }
    run(&["branch", "-D", "--", branch]).map(|_| ())
}
