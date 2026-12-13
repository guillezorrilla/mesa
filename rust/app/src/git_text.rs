//! Git text (git/message.ts): `git message` (`writeCommitMessage`, the staged change) and
//! `git pr-text` (`writePullRequestText`, the branch's diff against its base, git/branch-diff.ts
//! `readBranchDiff`), each a `git-text` run (skill_run.rs) on the project's recipe filled with the
//! change, the run's answer handed back as the message, or the title and body.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::git::git;
use crate::output::{fail, fail_with, say_data, usage_error};
use crate::schema::js_trim;

/// MAX_UNTRACKED: untracked files past this many are left out of a branch's patch.
const MAX_UNTRACKED: usize = 200;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let project = call.one("project")?;
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    // findProject, then resolveCheckout.
    let Some(entry) = registry.iter().find(|e| e["name"] == project) else {
        let message = format!("no project named {project}; see mesa projects");
        return Some(fail(json, "not_found", &message));
    };
    let dir = entry["path"].as_str()?.to_owned();
    let checkout = match crate::git::selected_checkout(call, project)? {
        Ok(checkout) => checkout,
        Err(code) => return Some(code),
    };
    let cwd = checkout["path"].as_str()?.to_owned();
    let filled = if call.name == "git message" {
        message_input(json, &config, &dir, &cwd)
    } else {
        pr_input(call, &config, project, &dir, &cwd)
    };
    let input = match filled? {
        Ok(input) => input,
        Err(code) => return Some(code),
    };
    // textOf passes an agent only when one is named.
    let ask = crate::skill_run::Ask {
        skill: "git-text",
        project: Some(project),
        session: None,
        agent: call.values.value("agent").filter(|a| !a.is_empty()),
        args: Vec::new(),
        input: Some(input),
        timeout: 20 * 60,
        force: false,
        yes: false,
    };
    let result = match crate::skill_run::run(call, config, &ask)? {
        Ok(result) => result,
        Err(code) => return Some(code),
    };
    let (message, run) = match text_of(&result) {
        Ok(found) => found,
        Err(message) => {
            let details = json!({"run": run_info(&result)});
            return Some(fail_with(json, "internal", &message, Some(details)));
        }
    };
    if call.name == "git message" {
        let data = json!({"message": message, "run": run});
        return Some(say_data(json, &data, &message));
    }
    let (title, body) = crate::git_recipe::split_title(&message);
    let text = format!("{title}\n\n{body}");
    let text = text.trim_end_matches(crate::schema::is_js_space);
    let data = json!({"title": title, "body": body, "run": run});
    Some(say_data(json, &data, text))
}

/// GitTextRunInfo: the run's session, how long it took, and its cost when known.
fn run_info(result: &Map<String, Value>) -> Value {
    let mut run = Map::new();
    run.insert(
        "session".into(),
        result.get("session").unwrap_or(&Value::Null).clone(),
    );
    run.insert(
        "durationMs".into(),
        result.get("durationMs").unwrap_or(&Value::Null).clone(),
    );
    if let Some(cost) = result.get("costUsd") {
        run.insert("costUsd".into(), cost.clone());
    }
    Value::Object(run)
}

/// `textOf`'s answer: the output trimmed and the run, or why the run wrote no text.
fn text_of(result: &Map<String, Value>) -> Result<(String, Value), String> {
    let message = js_trim(
        result
            .get("output")
            .unwrap_or(&Value::Null)
            .as_str()
            .unwrap_or_default(),
    )
    .to_owned();
    if result.get("ok").unwrap_or(&Value::Null) != true || message.is_empty() {
        let reason = result
            .get("reason")
            .unwrap_or(&Value::Null)
            .as_str()
            .unwrap_or("its answer was empty");
        let session = result
            .get("session")
            .unwrap_or(&Value::Null)
            .as_str()
            .unwrap_or_default();
        return Err(format!(
            "the git-text run {session} wrote no text: {reason}"
        ));
    }
    Ok((message, run_info(result)))
}

/// The recipe a project's runs follow: its mesa.yaml's, else the profile's.
fn recipe(config: &Value, dir: &str, key: &str) -> Option<String> {
    let own = crate::projects::project(dir)?;
    let found = match own["git"][key].as_str() {
        Some(r) => r.to_owned(),
        None => config["git"][key].as_str()?.to_owned(),
    };
    Some(found)
}

/// `mustGit`'s output, or its refusal printed.
fn must(cwd: &str, args: &[&str], why: &str, json: bool) -> Result<String, ExitCode> {
    crate::git::must(cwd, args, why, 60).map_err(|f| f.print(json))
}

/// `writeCommitMessage`'s recipe filled with the staged change; refused when nothing is staged.
fn message_input(
    json: bool,
    config: &Value,
    dir: &str,
    cwd: &str,
) -> Option<Result<String, ExitCode>> {
    let staged = ["diff", "--cached", "--name-status"];
    let files = match must(cwd, &staged, "cannot read the staged files", json) {
        Ok(files) => files,
        Err(code) => return Some(Err(code)),
    };
    if js_trim(&files).is_empty() {
        let message = format!("nothing is staged in {cwd}; stage a change first");
        return Some(Err(usage_error(json, &message)));
    }
    let patch_args = ["diff", "--cached", "--no-color", "--no-ext-diff"];
    let patch = match must(cwd, &patch_args, "cannot read the staged patch", json) {
        Ok(patch) => patch,
        Err(code) => return Some(Err(code)),
    };
    let recipe = recipe(config, dir, "commitMessageRecipe")?;
    let branch = current_branch(cwd)?.unwrap_or_else(|| "(detached HEAD)".into());
    // recentSubjects: the last 10, or (none yet) before the first commit.
    let log = git(cwd, &["log", "-10", "--format=%s"])?.unwrap_or_default();
    let recent = Some(js_trim(&log))
        .filter(|l| !l.is_empty())
        .unwrap_or("(none yet)");
    let fence = crate::git_recipe::fence;
    let values = [
        (
            "stagedPatch",
            fence("diff", &crate::git_recipe::cut(&patch)),
        ),
        (
            "stagedFiles",
            fence("text", files.trim_end_matches(crate::schema::is_js_space)),
        ),
        ("branch", fence("text", &branch)),
        ("recentCommits", fence("text", recent)),
    ];
    Some(Ok(crate::git_recipe::fill(&recipe, &values)))
}

/// `currentBranch`: the branch HEAD is on, none when detached.
fn current_branch(cwd: &str) -> Option<Option<String>> {
    let found = git(cwd, &["symbolic-ref", "--quiet", "--short", "HEAD"])?;
    Some(found.ok().map(|b| js_trim(&b).to_owned()))
}

/// `writePullRequestText`'s recipe filled with the branch's diff against its base (readBranchDiff);
/// refused when the branch has no commits past its base and no changes.
fn pr_input(
    call: &Call,
    config: &Value,
    project: &str,
    dir: &str,
    cwd: &str,
) -> Option<Result<String, ExitCode>> {
    let json = call.json;
    let usage = |message: String| Some(Err(usage_error(json, &message)));
    let base = match call.values.value("base") {
        Some(base) => Some(base.to_owned()),
        None => crate::worktrees::default_branch(call, project, dir)?,
    };
    let Some(base) = base.filter(|b| !b.is_empty()) else {
        return usage(format!("{project} has no default branch to compare with"));
    };
    // commitOid, every failure caught as this one.
    let Ok(base_oid) = crate::git::commit_oid(cwd, &base)? else {
        return usage(format!("base branch {base} is not in this checkout"));
    };
    let Ok(merge_base) = git(cwd, &["merge-base", &base_oid, "HEAD"])? else {
        return usage(format!("{base} shares no history with this checkout"));
    };
    let merge_base = js_trim(&merge_base).to_owned();
    let branch = current_branch(cwd)?;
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
    let tracked = match crate::git::command(cwd, &diff, 30) {
        Ok(ran) if ran.ok => ran.stdout,
        Ok(ran) => {
            return usage(format!(
                "cannot read changes: {}",
                ran.detail().unwrap_or_default()
            ));
        }
        Err(failed) => return Some(Err(failed.print(json))),
    };
    let untracked = match git(cwd, &["ls-files", "--others", "--exclude-standard", "-z"])? {
        Ok(listed) => listed
            .split('\0')
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
            .collect(),
        Err(()) => Vec::new(),
    };
    let mut patch = tracked;
    for path in untracked.iter().take(MAX_UNTRACKED) {
        patch.push_str(&untracked_patch(cwd, path));
    }
    if ahead == 0.0 && js_trim(&patch).is_empty() {
        let on = branch.as_deref().unwrap_or("HEAD");
        return usage(format!(
            "{on} has no commits past {base} and no changes to describe"
        ));
    }
    let log_args = ["log", "--reverse", "--format=%s%n%n%b", &range];
    let commits = match must(cwd, &log_args, "cannot read the branch commits", json) {
        Ok(commits) => commits,
        Err(code) => return Some(Err(code)),
    };
    let recipe = recipe(config, dir, "pullRequestRecipe")?;
    let commits = Some(js_trim(&commits))
        .filter(|c| !c.is_empty())
        .unwrap_or("(none yet: the changes are not committed)");
    let fence = crate::git_recipe::fence;
    let values = [
        (
            "branchPatch",
            fence("diff", &crate::git_recipe::cut(&patch)),
        ),
        ("commits", fence("text", commits)),
        (
            "branch",
            fence("text", branch.as_deref().unwrap_or("(detached HEAD)")),
        ),
        ("base", fence("text", &base)),
    ];
    Some(Ok(crate::git_recipe::fill(&recipe, &values)))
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
