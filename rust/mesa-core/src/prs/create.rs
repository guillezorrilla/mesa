//! `mesa prs create`: a checkout's branch pushed to origin under its own name, then a pull request
//! from it into a base, through `gh` or `twg`. The push and the words pass the guardrail first, and
//! the pull request keeps a receipt.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail_with};
use crate::decisions::guardrail::gate::{Gate, pass};
use crate::git::command::{checked_branch, command, current_branch};
use crate::prs::reach::Reached;
use crate::prs::reach::bitbucket::twg;
use crate::prs::reach::failure::{brief, unwrap};
use crate::receipts::write::{Action, kept, recorded, vault_for};
use crate::shared::formats::https_url::https_url;
use crate::shared::formats::schema::js_trim;

/// What is asked for, once checked.
struct Asked {
    title: String,
    body: String,
    base: String,
    draft: bool,
    /// The branch the checkout is on, and its folder.
    branch: String,
    cwd: String,
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let project = call.arg("project");
    let checkout = match crate::git::command::selected_checkout(call, project) {
        Ok(checkout) => checkout,
        Err(code) => return Some(code),
    };
    let cwd = checkout["path"].as_str().unwrap_or_default().to_owned();
    let ready = crate::prs::reach::reach(call, project)?
        .and_then(|at| asked(call, &at, cwd).map(|asked| (at, asked)));
    let (at, asked) = match ready {
        Ok(ready) => ready,
        Err(failure) => return Some(failure.answer(json)),
    };
    let vault = vault_for(call)?;
    let Asked {
        title,
        body,
        base,
        draft,
        branch,
        ..
    } = &asked;
    let (check, gate) = pass(
        call,
        "create",
        &format!("{} {branch}", at.repo),
        &format!("git push origin {branch}\n{title}\n{body}"),
        Some(project),
        true,
    )?;
    let override_ = match gate {
        Gate::Through(how) => how,
        Gate::Blocked(message) => {
            // There is no --force here: the words are what to change.
            let message = if check.verdict == "block" {
                format!(
                    "blocked: {}; change the title or the description",
                    check.reason
                )
            } else {
                message
            };
            let details = Some(check.value());
            return Some(fail_with(json, "guardrail_blocked", &message, details));
        }
    };
    let made = push(&asked).and_then(|()| match at.provider {
        "github" => on_github(&at, &asked),
        _ => on_bitbucket(&at, &asked),
    });
    let (number, url) = match made {
        Ok(made) => made,
        Err(failure) => return Some(failure.answer(json)),
    };
    let mut inputs = json!({"project": project, "branch": branch, "base": base, "draft": draft});
    if let Some(how) = override_ {
        inputs["override"] = json!(how);
    }
    let action = Action {
        kind_type: "action",
        kind: "connection",
        summary: format!("Created {project} #{number}"),
        project: Some(project.to_owned()),
        decisions: crate::receipts::decision_entries::decision_entries(&check.decision),
        inputs,
        outputs: json!({"provider": at.provider, "repo": at.repo, "number": number, "url": url}),
        ..Default::default()
    };
    let profile = crate::profile::context::current(call);
    let argv = crate::cli::dispatch::argv().unwrap_or_default();
    let receipt = kept(vault, &profile, &argv, action);
    let data = json!({"project": project, "provider": at.provider, "number": number, "url": url,
        "branch": branch, "base": base, "draft": draft});
    let text = format!("Created {project} #{number}: {url}");
    Some(recorded(json, data, &text, receipt))
}

/// The words, the branch and the base, refused before anything is pushed.
fn asked(call: &Call, at: &Reached, cwd: String) -> Result<Asked, Failure> {
    let value = |flag: &str| call.values.value(flag).unwrap_or_default().to_owned();
    let title = js_trim(&value("title")).to_owned();
    if title.is_empty() {
        return Err(Failure::usage("a pull request needs a title"));
    }
    let Some(branch) = current_branch(&cwd)? else {
        return Err(Failure::usage(
            "the checkout is on no branch; make one before a pull request",
        ));
    };
    let base = match value("base") {
        base if !base.is_empty() => base,
        _ => crate::worktrees::list::default_ref(call, &at.project, &at.path)?.unwrap_or_default(),
    };
    let base = base.strip_prefix("origin/").unwrap_or(&base).to_owned();
    if base.is_empty() {
        let message = format!("{} has no default branch; pass --base", at.project);
        return Err(Failure::usage(message));
    }
    let base = checked_branch(&cwd, &base)?.map_err(Failure::usage)?;
    if base == branch {
        let message = format!(
            "{branch} is the base itself; pass another --base, or make a branch for the changes first"
        );
        return Err(Failure::usage(message));
    }
    let range = format!("refs/remotes/origin/{base}..HEAD");
    let ahead = command(&cwd, &["rev-list", "--count", &range], 30)?;
    // A base never fetched here is the provider's to judge.
    if ahead.ok && js_trim(&ahead.stdout) == "0" {
        let message = format!("{branch} has no commits past {base}; commit the changes first");
        return Err(Failure::usage(message));
    }
    Ok(Asked {
        title,
        body: value("body"),
        base,
        draft: call.values.given("draft"),
        branch,
        cwd,
    })
}

/// Pushes the branch under its own name, whatever upstream it has: a worktree's can be the base.
fn push(asked: &Asked) -> Result<(), Failure> {
    let to = format!("HEAD:refs/heads/{}", asked.branch);
    let args = ["push", "--porcelain", "--set-upstream", "origin", &to];
    let ran = command(&asked.cwd, &args, 120)?;
    if ran.ok {
        return Ok(());
    }
    let detail = ran.detail().unwrap_or_default();
    let message = format!("cannot push {} to origin: {detail}", asked.branch);
    Err(Failure::usage(message))
}

/// The number and the link of the pull request made; gh prints its link alone.
fn on_github(at: &Reached, asked: &Asked) -> Result<(u64, String), Failure> {
    // Joined with `=`, so words that start with a dash are never read as a flag.
    let (title, body) = (
        format!("--title={}", asked.title),
        format!("--body={}", asked.body),
    );
    let (head, base) = (
        format!("--head={}", asked.branch),
        format!("--base={}", asked.base),
    );
    let mut args = vec![
        "pr", "create", "--repo", &at.repo, &head, &base, &title, &body,
    ];
    if asked.draft {
        args.push("--draft");
    }
    let Some(ran) = crate::code::programs::gh(&at.repo, &args, 60) else {
        return Err(Failure::internal(
            "gh did not answer within 60 s; the pull request may exist",
        ));
    };
    if !ran.ok {
        let detail = brief(ran.detail().map(str::to_owned));
        let detail = detail.unwrap_or_else(|| "it said nothing".into());
        return Err(Failure::internal(format!("gh failed: {detail}")));
    }
    let url = ran.stdout.lines().map(js_trim).rfind(|l| https_url(l));
    url.and_then(|url| Some((url.rsplit('/').next()?.parse().ok()?, url.to_owned())))
        .ok_or_else(|| Failure::internal("gh made it, but gave no link to it"))
}

fn on_bitbucket(at: &Reached, asked: &Asked) -> Result<(u64, String), Failure> {
    let mut args = vec![
        "bitbucket",
        "pull-requests",
        "create",
        "--title",
        &asked.title,
        "--source",
        &asked.branch,
        "--dest",
        &asked.base,
        "--description",
        &asked.body,
        "--repo",
        &at.repo,
    ];
    if asked.draft {
        args.push("--draft");
    }
    let raw: Value = unwrap(at.cli(), twg(&args))?;
    let url = raw["links"]["html"]["href"]
        .as_str()
        .filter(|u| https_url(u));
    raw["id"]
        .as_u64()
        .zip(url.map(str::to_owned))
        .ok_or_else(|| Failure::internal("twg made it, but gave no link to it"))
}
