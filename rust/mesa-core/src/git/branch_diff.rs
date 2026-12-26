//! git/branch-diff.ts `readBranchDiff` from its base on: everything a checkout holds that the
//! base lacks (its commits since the merge-base, staged and unstaged edits, untracked files) as
//! one patch. `git pr-text` (git/text.rs) and the board's line counts (sessions/board/line_counts.rs) read it.

use serde_json::json;

use crate::git::command::{Look, git};
use crate::shared::formats::schema::js_trim;

/// MAX_UNTRACKED: untracked files past this many are left out of a branch's patch.
const MAX_UNTRACKED: usize = 200;

/// A checkout's diff against its base.
pub struct BranchDiff {
    /// The branch the checkout is on, `None` when its HEAD is detached.
    pub branch: Option<String>,
    pub merge_base: String,
    /// Commits on HEAD since the merge-base.
    pub ahead: f64,
    /// Untracked files past MAX_UNTRACKED, left out of the patch.
    pub omitted: usize,
    pub patch: String,
}

/// Why core throws: its usage message, or a git that did not answer.
pub enum Refusal {
    Usage(String),
    Failed(crate::sessions::window::tmux::Failed),
}

/// `readBranchDiff` of the resolved checkout `cwd` against `base` (given, never empty);
/// `None` for the original.
pub fn read(cwd: &str, base: &str, look: &Look) -> Option<Result<BranchDiff, Refusal>> {
    // commitOid, every failure caught as this one.
    let Ok(base_oid) = crate::git::command::commit_oid(cwd, base)? else {
        return Some(Err(Refusal::Usage(format!(
            "base branch {base} is not in this checkout"
        ))));
    };
    let Ok(merge_base) = git(cwd, &["merge-base", &base_oid, "HEAD"])? else {
        return Some(Err(Refusal::Usage(format!(
            "{base} shares no history with this checkout"
        ))));
    };
    let merge_base = js_trim(&merge_base).to_owned();
    let branch = crate::git::command::current_branch(cwd).ok()?;
    let range = format!("{merge_base}..HEAD");
    let ahead = match git(cwd, &["rev-list", "--count", &range])? {
        Ok(count) => crate::shared::formats::js_json::number_of(js_trim(&count)),
        Err(()) => 0.0,
    };
    let refs = [merge_base.as_str()];
    let mut patch = match crate::git::command::command(cwd, &look.args(&refs), 30) {
        Ok(ran) if ran.ok => ran.stdout,
        Ok(ran) => {
            return Some(Err(Refusal::Usage(format!(
                "cannot read changes: {}",
                ran.detail().unwrap_or_default()
            ))));
        }
        Err(failed) => return Some(Err(Refusal::Failed(failed))),
    };
    let (new, omitted) = untracked(cwd, look)?;
    patch.push_str(&new);
    Some(Ok(BranchDiff {
        branch,
        merge_base,
        ahead,
        omitted,
        patch,
    }))
}

/// The patch of the checkout's untracked files, and how many past MAX_UNTRACKED it leaves out.
pub fn untracked(cwd: &str, look: &Look) -> Option<(String, usize)> {
    let mut args = vec!["--literal-pathspecs", "ls-files"];
    args.extend(["--others", "--exclude-standard", "-z", "--"]);
    args.extend(look.paths.iter().map(String::as_str));
    let listed = git(cwd, &args)?.unwrap_or_default();
    let paths: Vec<&str> = listed.split('\0').filter(|p| !p.is_empty()).collect();
    let shown = paths.iter().take(MAX_UNTRACKED);
    Some((
        shown.map(|path| untracked_patch(cwd, path)).collect(),
        paths.len().saturating_sub(MAX_UNTRACKED),
    ))
}

/// `untrackedPatch`: an untracked file as Git would print it once added, every line new; one
/// that cannot be shown (binary, too big, behind a symlink) is listed with why.
fn untracked_patch(cwd: &str, path: &str) -> String {
    let header = format!(
        "diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n"
    );
    let read = crate::projects::files::read_for_diff(json!({"path": cwd}), path);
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
