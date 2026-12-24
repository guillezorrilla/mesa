//! Git text (git/message.ts): `git message` (`writeCommitMessage`, the staged change) and
//! `git pr-text` (`writePullRequestText`, the branch's diff against its base, git/branch-diff.ts
//! `readBranchDiff`), each a `git-text` run (sessions/run/skill.rs) on the project's recipe filled with the
//! change, the run's answer handed back as the message, or the title and body.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, fail_with, say_data, usage_error};
use crate::git::branch_diff::{BranchDiff, Refusal};
use crate::git::command::git;
use crate::shared::formats::schema::js_trim;

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(write_text(call).unwrap_or_else(|code| code))
}

/// An internal failure naming the step a shared helper could not take.
fn lost(json: bool, what: &str) -> ExitCode {
    fail(
        json,
        "internal",
        &format!("could not write the git text: {what}"),
    )
}

/// `writeCommitMessage` / `writePullRequestText`: the answer, or the error that ends it.
fn write_text(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let config = crate::profile::config::loaded(call)?;
    let project = call.arg("project");
    let file = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry(Path::new(&file)).ok_or_else(|| {
        let message = format!("{file} does not read as the project registry");
        fail(json, "invalid_config", &message)
    })?;
    // findProject, then resolveCheckout.
    let Some(entry) = registry.iter().find(|e| e["name"] == project) else {
        let message = format!("no project named {project}; see mesa projects");
        return Err(fail(json, "not_found", &message));
    };
    let dir = entry["path"].as_str().unwrap_or_default().to_owned();
    let checkout = crate::git::command::selected_checkout(call, project)
        .ok_or_else(|| lost(json, "its checkout does not read"))??;
    let cwd = checkout["path"].as_str().unwrap_or_default().to_owned();
    let input = if call.name == "git message" {
        message_input(json, &config, &dir, &cwd)?
    } else {
        pr_input(call, &config, project, &dir, &cwd)?
    };
    // textOf passes an agent only when one is named.
    let run = crate::sessions::run::skill::RunInput {
        skill: "git-text",
        project: Some(project),
        session: None,
        agent: call.values.value("agent").filter(|a| !a.is_empty()),
        args: &[],
        input: Some(input),
        code: None,
        model: None,
        flags: false,
        detached: false,
        yes: false,
        automation: None,
    };
    let result = crate::sessions::run::skill::run_text(call, config, &run, &|_| Some(()))
        .ok_or_else(|| lost(json, "the git-text run did not start"))?
        .map_err(|failure| failure.answer(json))?;
    let (message, run) = match text_of(&result) {
        Ok(found) => found,
        Err(message) => {
            let details = json!({"run": crate::sessions::run::skill::run_info(&result)});
            return Ok(fail_with(json, "internal", &message, Some(details)));
        }
    };
    if call.name == "git message" {
        let data = json!({"message": message, "run": run});
        return Ok(say_data(json, &data, &message));
    }
    let (title, body) = crate::git::recipes::split_title(&message);
    let text = format!("{title}\n\n{body}");
    let text = text.trim_end_matches(crate::shared::formats::schema::is_js_space);
    let data = json!({"title": title, "body": body, "run": run});
    Ok(say_data(json, &data, text))
}

/// `textOf`'s answer: the output trimmed and out of any fence around it, with the run, or why the
/// run wrote no text.
fn text_of(result: &Map<String, Value>) -> Result<(String, Value), String> {
    let message = crate::git::recipes::unfenced(
        result
            .get("output")
            .unwrap_or(&Value::Null)
            .as_str()
            .unwrap_or_default(),
    );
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
    Ok((
        message,
        Value::Object(crate::sessions::run::skill::run_info(result)),
    ))
}

/// The recipe a project's runs follow: its mesa.yaml's, else the profile's; a mesa.yaml that
/// does not load is its error.
fn recipe(json: bool, config: &Value, dir: &str, key: &str) -> Result<String, ExitCode> {
    let file = Path::new(dir).join("mesa.yaml");
    let own = match file.exists() {
        true => crate::projects::registry::load(&file, true).map_err(|f| f.answer(json))?,
        false => Value::Null,
    };
    let found = own["git"][key].as_str().or(config["git"][key].as_str());
    Ok(found.unwrap_or_default().to_owned())
}

/// `mustGit`'s output, or its refusal printed.
fn must(cwd: &str, args: &[&str], why: &str, json: bool) -> Result<String, ExitCode> {
    crate::git::command::must(cwd, args, why, 60).map_err(|f| f.print(json))
}

/// `writeCommitMessage`'s recipe filled with the staged change; refused when nothing is staged.
fn message_input(json: bool, config: &Value, dir: &str, cwd: &str) -> Result<String, ExitCode> {
    let staged = ["diff", "--cached", "--name-status"];
    let files = must(cwd, &staged, "cannot read the staged files", json)?;
    if js_trim(&files).is_empty() {
        let message = format!("nothing is staged in {cwd}; stage a change first");
        return Err(usage_error(json, &message));
    }
    let patch_args = ["diff", "--cached", "--no-color", "--no-ext-diff"];
    let patch = must(cwd, &patch_args, "cannot read the staged patch", json)?;
    let recipe = recipe(json, config, dir, "commitMessageRecipe")?;
    let branch = crate::git::command::current_branch(cwd)
        .map_err(|failed| failed.print(json))?
        .unwrap_or_else(|| "(detached HEAD)".into());
    // recentSubjects: the last 10, or (none yet) before the first commit or when git fails.
    let log = git(cwd, &["log", "-10", "--format=%s"])
        .and_then(Result::ok)
        .unwrap_or_default();
    let recent = Some(js_trim(&log))
        .filter(|l| !l.is_empty())
        .unwrap_or("(none yet)");
    let fence = crate::git::recipes::data_fence;
    let values = [
        (
            "stagedPatch",
            fence("diff", &crate::git::recipes::cut(&patch)),
        ),
        (
            "stagedFiles",
            fence(
                "text",
                files.trim_end_matches(crate::shared::formats::schema::is_js_space),
            ),
        ),
        ("branch", fence("text", &branch)),
        ("recentCommits", fence("text", recent)),
    ];
    Ok(crate::git::recipes::fill(&recipe, &values))
}

/// `writePullRequestText`'s recipe filled with the branch's diff against its base (readBranchDiff);
/// refused when the branch has no commits past its base and no changes.
fn pr_input(
    call: &Call,
    config: &Value,
    project: &str,
    dir: &str,
    cwd: &str,
) -> Result<String, ExitCode> {
    let json = call.json;
    let usage = |message: String| Err(usage_error(json, &message));
    let base = match call.values.value("base") {
        Some(base) => Some(base.to_owned()),
        None => crate::worktrees::list::default_branch(call, project, dir)
            .ok_or_else(|| lost(json, "the default branch does not read"))?,
    };
    let Some(base) = base.filter(|b| !b.is_empty()) else {
        return usage(format!("{project} has no default branch to compare with"));
    };
    let read = crate::git::branch_diff::read(cwd, &base, &Default::default())
        .ok_or_else(|| lost(json, "the branch's diff does not read"))?;
    let diff = match read {
        Ok(diff) => diff,
        Err(Refusal::Usage(message)) => return usage(message),
        Err(Refusal::Failed(failed)) => return Err(failed.print(json)),
    };
    let BranchDiff {
        branch,
        merge_base,
        ahead,
        patch,
        ..
    } = diff;
    let range = format!("{merge_base}..HEAD");
    if ahead == 0.0 && js_trim(&patch).is_empty() {
        let on = branch.as_deref().unwrap_or("HEAD");
        return usage(format!(
            "{on} has no commits past {base} and no changes to describe"
        ));
    }
    let log_args = ["log", "--reverse", "--format=%s%n%n%b", &range];
    let commits = must(cwd, &log_args, "cannot read the branch commits", json)?;
    let recipe = recipe(json, config, dir, "pullRequestRecipe")?;
    let commits = Some(js_trim(&commits))
        .filter(|c| !c.is_empty())
        .unwrap_or("(none yet: the changes are not committed)");
    let fence = crate::git::recipes::data_fence;
    let values = [
        (
            "branchPatch",
            fence("diff", &crate::git::recipes::cut(&patch)),
        ),
        ("commits", fence("text", commits)),
        (
            "branch",
            fence("text", branch.as_deref().unwrap_or("(detached HEAD)")),
        ),
        ("base", fence("text", &base)),
    ];
    Ok(crate::git::recipes::fill(&recipe, &values))
}
