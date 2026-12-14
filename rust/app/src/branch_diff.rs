//! git/branch-diff.ts: everything a checkout holds that a base lacks, as one patch
//! (readBranchDiff), and a session's own diff (readSessionDiff over worktrees/base.ts
//! sessionDiffBase).

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::git::git;
use crate::schema::js_trim;
use crate::tmux::Failed;

/// MAX_UNTRACKED: untracked files past this many are left out of a branch's patch.
const MAX_UNTRACKED: usize = 200;

/// A checkout's diff against its base.
pub struct Diff {
    /// The branch the checkout is on, none when its HEAD is detached.
    pub branch: Option<String>,
    pub merge_base: String,
    /// Commits on HEAD since the merge-base.
    pub ahead: f64,
    pub patch: String,
}

/// readBranchDiff's reads in the checkout `cwd` against `base`, with core's errors; `None` where
/// this port is unsure.
pub fn read(cwd: &str, base: &str) -> Option<Result<Diff, Failed>> {
    let usage = |message: String| Some(Err(Failed::new("usage", message)));
    // commitOid, every failure caught as this one.
    let Ok(base_oid) = crate::git::commit_oid(cwd, base)? else {
        return usage(format!("base branch {base} is not in this checkout"));
    };
    let Ok(merge_base) = git(cwd, &["merge-base", &base_oid, "HEAD"])? else {
        return usage(format!("{base} shares no history with this checkout"));
    };
    let merge_base = js_trim(&merge_base).to_owned();
    let branch = crate::git::current_branch(cwd).ok()?;
    let range = format!("{merge_base}..HEAD");
    let ahead = match git(cwd, &["rev-list", "--count", &range])? {
        Ok(count) => crate::js_json::number_of(js_trim(&count)),
        Err(()) => 0.0,
    };
    let diff = [
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--find-renames",
        &merge_base,
        "--",
    ];
    let mut patch = match crate::git::command(cwd, &diff, 30) {
        Ok(ran) if ran.ok => ran.stdout,
        Ok(ran) => {
            return usage(format!(
                "cannot read changes: {}",
                ran.detail().unwrap_or_default()
            ));
        }
        Err(failed) => return Some(Err(failed)),
    };
    let untracked: Vec<String> =
        match git(cwd, &["ls-files", "--others", "--exclude-standard", "-z"])? {
            Ok(listed) => listed
                .split('\0')
                .filter(|p| !p.is_empty())
                .map(str::to_owned)
                .collect(),
            Err(()) => Vec::new(),
        };
    for path in untracked.iter().take(MAX_UNTRACKED) {
        patch.push_str(&untracked_patch(cwd, path));
    }
    Some(Ok(Diff {
        branch,
        merge_base,
        ahead,
        patch,
    }))
}

/// readSessionDiff with no base given, for a session `row` of `project` working in `folder`:
/// from the top of that folder, against its worktree's recorded base while it works there
/// (recordedBase), else the project's default (defaultBranchRef).
pub fn session(
    call: &Call,
    registry: &[Value],
    row: &Value,
    project: &str,
    folder: &str,
) -> Option<Result<Diff, Failed>> {
    let folder = match git(folder, &["rev-parse", "--show-toplevel"])? {
        Ok(top) => js_trim(&top).to_owned(),
        Err(()) => folder.to_owned(),
    };
    let worktree = &row["worktree"];
    let recorded = match worktree["path"].as_str() {
        Some(path) if path == folder => {
            let on = crate::git::current_branch(path).ok()?;
            (on.as_deref() == worktree["branch"].as_str())
                .then(|| worktree["base"].as_str().map(str::to_owned))
                .flatten()
        }
        _ => None,
    };
    let Some(root) = registry
        .iter()
        .find(|e| e["name"] == project)
        .and_then(|e| e["path"].as_str())
    else {
        return Some(Err(Failed::new(
            "not_found",
            format!("no project named {project}; see mesa projects"),
        )));
    };
    let base = match recorded {
        Some(base) => Some(base),
        None => crate::worktrees::default_branch(call, project, root)?,
    };
    let cwd = match crate::git::resolve_checkout(registry, project, Some(&folder)) {
        Ok(cwd) => cwd,
        Err(failed) => return Some(Err(failed)),
    };
    let Some(base) = base.filter(|b| !b.is_empty()) else {
        return Some(Err(Failed::new(
            "usage",
            format!("{project} has no default branch to compare with"),
        )));
    };
    read(&cwd, &base)
}

/// diff.ts `diffCounts` over `diffRows`: how many lines a patch adds and removes.
pub fn counts(patch: &str) -> Option<(usize, usize)> {
    let rows = crate::git::diff_rows(patch)?;
    let changed = |side: &str| {
        rows.iter()
            .filter(|r| r["kind"] == "change" && r.get(side).is_some())
            .count()
    };
    Some((changed("newLine"), changed("oldLine")))
}

/// `untrackedPatch`: an untracked file as Git would print it once added, every line new; one
/// that cannot be shown (binary, too big, behind a symlink) is listed with why.
fn untracked_patch(cwd: &str, path: &str) -> String {
    let header = format!(
        "diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n"
    );
    let read = crate::files::read(json!({"path": cwd}), path, None);
    let text = match read {
        Some(Ok(file)) => file["text"].as_str().unwrap_or_default().to_owned(),
        Some(Err((_, why))) => return format!("{header}{why}\n"),
        None => return format!("{header}{path} cannot be read\n"),
    };
    if text.is_empty() {
        return header;
    }
    let lines: Vec<String> = text
        .strip_suffix('\n')
        .unwrap_or(&text)
        .split('\n')
        .map(|l| format!("+{l}"))
        .collect();
    format!(
        "{header}@@ -0,0 +1,{} @@\n{}\n",
        lines.len(),
        lines.join("\n")
    )
}
