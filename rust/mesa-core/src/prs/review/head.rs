//! A pull request's head brought to the review branch, or to the worktree an earlier round held,
//! losing no commit or change made there.

use crate::cli::output::Failure;
use crate::prs::reach::Reached;
use crate::prs::review::rounds::Record;

/// FETCH_MS: a large pull request on a slow remote takes a while.
pub(crate) const FETCH_SECONDS: u64 = 120;

/// Whether git takes `name`, which the provider gave, as a branch: never an option or a refspec.
pub(super) fn is_branch(cwd: &str, name: &str) -> bool {
    let checked = crate::git::command::command(cwd, &["check-ref-format", "--branch", name], 60);
    let named = checked
        .as_ref()
        .is_ok_and(|r| r.ok && crate::shared::formats::schema::js_trim(&r.stdout) == name);
    !name.is_empty() && !name.contains('\0') && named
}

/// The commit `source` is at on origin, none when origin does not say.
pub(super) fn on_origin(cwd: &str, source: &str) -> Option<String> {
    let listed = crate::git::command::command(cwd, &["ls-remote", "origin", source], FETCH_SECONDS);
    listed.ok().filter(|r| r.ok).and_then(|r| {
        r.stdout
            .split_whitespace()
            .next()
            .map(str::to_owned)
            .filter(|h| !h.is_empty())
    })
}

/// `source` on `branch`, in the worktree an `earlier` round has it in when there is one: that worktree,
/// and the commit.
pub(super) fn brought(
    at: &Reached,
    earlier: &[Record],
    branch: &str,
    source: &str,
    n: &str,
) -> Option<Result<(Option<String>, String), Failure>> {
    // The project's own checkout is listed first: Mesa never moves it.
    let worktree = crate::git::command::worktrees(&at.path)?
        .into_iter()
        .skip(1)
        .find(|(_, b)| b.as_deref() == Some(branch))
        .map(|(path, _)| path);
    if let Some(path) = &worktree
        && !earlier
            .iter()
            .any(|r| r.get("worktree").and_then(|w| w["path"].as_str()) == Some(path))
    {
        return Some(Err(Failure::new(
            "usage",
            format!(
                "{branch} is checked out at {path}, which no review of #{n} holds: remove that worktree or rename its branch, then start the review again"
            ),
        )));
    }
    // The heads earlier rounds reviewed: commits they had are the author's, gone with a force-push.
    let reviewed: Vec<String> = earlier
        .iter()
        .filter_map(|r| {
            r.get("review")
                .and_then(|v| v["head"].as_str())
                .map(str::to_owned)
        })
        .collect();
    let moved = match &worktree {
        Some(path) => move_worktree(path, branch, source, &reviewed),
        None => fetch_branch(&at.path, branch, source, n, &reviewed),
    };
    if let Err(failure) = moved {
        return Some(Err(failure));
    }
    Some(match crate::git::command::commit_oid(&at.path, branch)? {
        Ok(head) => Ok((worktree, head)),
        Err(message) => Err(Failure::new("usage", message)),
    })
}

/// A git call that must succeed (`mustGit`), given a fetch's time.
fn must(cwd: &str, args: &[&str], why: &str) -> Result<String, Failure> {
    crate::git::command::must(cwd, args, why, FETCH_SECONDS)
        .map_err(|f| Failure::new(f.code, f.message))
}

/// `ownCommits`: whether `reference` has commits none of `bases` has; a missing base is skipped.
fn own_commits(cwd: &str, reference: &str, bases: &[String], why: &str) -> Result<bool, Failure> {
    let mut args = vec!["rev-list", "--ignore-missing", reference, "--not"];
    args.extend(bases.iter().map(String::as_str));
    Ok(!crate::shared::formats::schema::js_trim(&must(cwd, &args, why)?).is_empty())
}

/// `fetchBranch`: the local branch, checked out nowhere, pointed at `source`'s head on origin;
/// one already there moved only forward, unless every commit it has is in a reviewed head.
fn fetch_branch(
    cwd: &str,
    branch: &str,
    source: &str,
    n: &str,
    reviewed: &[String],
) -> Result<(), Failure> {
    let reset = !reviewed.is_empty()
        && !own_commits(
            cwd,
            &format!("refs/heads/{branch}"),
            reviewed,
            &format!("cannot compare {branch}"),
        )?;
    let refspec = format!("{}{source}:{branch}", if reset { "+" } else { "" });
    let fetched = crate::git::command::command(cwd, &["fetch", "origin", &refspec], FETCH_SECONDS)
        .map_err(|f| Failure::new(f.code, f.message))?;
    if fetched.ok {
        return Ok(());
    }
    let detail = fetched.detail().unwrap_or_default().to_owned();
    let message = if detail.contains("non-fast-forward") || detail.contains("rejected") {
        format!(
            "{branch} has commits that are not in #{n}'s head: rename or delete that branch, then start the review again"
        )
    } else {
        format!("cannot fetch pull request #{n}: {detail}")
    };
    Err(Failure::new("usage", message))
}

/// `moveWorktree`: the worktree on `branch` fetched to `source`'s head and reset there, once
/// it has no changes and no commits to lose.
fn move_worktree(
    path: &str,
    branch: &str,
    source: &str,
    reviewed: &[String],
) -> Result<(), Failure> {
    let status = must(
        path,
        &["status", "--porcelain=v1", "-z"],
        &format!("cannot check the review worktree {path}"),
    )?;
    if !status.is_empty() {
        return Err(Failure::new(
            "usage",
            format!(
                "the review worktree {path} has changes: commit or remove them, then start the review again"
            ),
        ));
    }
    must(
        path,
        &["fetch", "origin", source],
        &format!("cannot fetch {source}"),
    )?;
    let mut bases = vec!["FETCH_HEAD".to_owned()];
    bases.extend(reviewed.iter().cloned());
    if own_commits(path, "HEAD", &bases, &format!("cannot compare {path}"))? {
        return Err(Failure::new(
            "usage",
            format!(
                "the review worktree {path} has commits that are not in the new head: push or remove them, then start the review again"
            ),
        ));
    }
    must(
        path,
        &["switch", "--quiet", "-C", branch, "FETCH_HEAD"],
        &format!("cannot move {path} to the new head"),
    )?;
    Ok(())
}
