//! `git pr-text` (git/message.ts `writePullRequestText`) up to its run: the branch's diff against
//! its base (git/branch-diff.ts `readBranchDiff`) and its refusals, a branch with nothing to
//! describe, then the `git-text` run's own refusals (skill_run.rs). The run itself, and a selected
//! worktree, are the original's.

use std::path::Path;
use std::process::ExitCode;

use crate::dispatch::Call;
use crate::git::{git, git_within};
use crate::output::{fail, usage_error};
use crate::schema::js_trim;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let project = call.one("project")?;
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let checkout = match crate::git::root_checkout(&registry, project)? {
        Ok(checkout) => checkout,
        Err((code, message)) => return Some(fail(json, code, &message)),
    };
    let cwd = checkout["path"].as_str()?.to_owned();
    let dir = registry.iter().find(|e| e["name"] == project)?["path"].as_str()?;
    let base = match call.values.value("base") {
        Some(base) => Some(base.to_owned()),
        None => crate::worktrees::default_branch(call, project, dir)?,
    };
    let Some(base) = base.filter(|b| !b.is_empty()) else {
        let message = format!("{project} has no default branch to compare with");
        return Some(usage_error(json, &message));
    };
    // commitOid, every failure caught as this one.
    let Ok(base_oid) = crate::git::commit_oid(&cwd, &base)? else {
        let message = format!("base branch {base} is not in this checkout");
        return Some(usage_error(json, &message));
    };
    let Ok(merge_base) = git(&cwd, &["merge-base", &base_oid, "HEAD"])? else {
        let message = format!("{base} shares no history with this checkout");
        return Some(usage_error(json, &message));
    };
    let merge_base = js_trim(&merge_base).to_owned();
    let branch = git(&cwd, &["symbolic-ref", "--quiet", "--short", "HEAD"])?
        .ok()
        .map(|b| js_trim(&b).to_owned());
    let ahead = match git(
        &cwd,
        &["rev-list", "--count", &format!("{merge_base}..HEAD")],
    )? {
        Ok(count) => js_trim(&count).parse::<u64>().ok()?,
        Err(()) => 0,
    };
    let tracked = git_within(
        &cwd,
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--find-renames",
            &merge_base,
            "--",
        ],
        30,
    )?
    .ok()?;
    let untracked = match git(&cwd, &["ls-files", "--others", "--exclude-standard", "-z"])? {
        Ok(listed) => listed.split('\0').any(|p| !p.is_empty()),
        Err(()) => false,
    };
    // An untracked file adds its header to the patch at least.
    if ahead == 0 && js_trim(&tracked).is_empty() && !untracked {
        let message = format!(
            "{} has no commits past {base} and no changes to describe",
            branch.as_deref().unwrap_or("HEAD")
        );
        return Some(usage_error(json, &message));
    }
    // mustGit's commit log, which the recipe is filled with.
    let range = format!("{merge_base}..HEAD");
    git_within(&cwd, &["log", "--reverse", "--format=%s%n%n%b", &range], 60)?.ok()?;
    // textOf passes an agent only when one is named.
    let agent = call.values.value("agent").filter(|a| !a.is_empty());
    crate::skill_run::refusal(call, &config, project, "git-text", agent)
}
