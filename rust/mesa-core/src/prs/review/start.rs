//! `mesa prs start` (prs/review.ts `start` over review-start.ts `startReview`): a review session on
//! a pull request, in a worktree at its head, or the one already running named. Its head is
//! fetched into the local branch review/<n>; a worktree with that branch an earlier round held is
//! moved to the new head, refused when it has changes or commits of its own; an idle round the
//! author pushed past is stopped and the next round starts. It leaves drafts or posts them as the
//! project usually does (defaults.rs), unless told for this one start. The phone's review start
//! reads it.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::prs::reach::Reached;
use crate::prs::review::head::{brought, is_branch, on_origin};
use crate::prs::review::prompt::goal;
use crate::prs::review::rounds::{Record, in_progress, reviews_of};

/// PROMPT_ONLY: what the CLI says of a review session only its prompt guards.
const PROMPT_ONLY: &str = "guarded by its prompt only (no deny rules for this agent)";

/// What a refused post is told to do.
const INSTEAD: &str = "start it with Leave drafts for me (--drafts)";

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let project = call.one("project")?;
    let n = call.one("number")?;
    let number = crate::prs::reach::number(n);
    let asked = crate::prs::review::defaults::MODES
        .into_iter()
        .find(|mode| call.values.given(mode));
    let data = match start(call, project, number, asked)? {
        Ok(data) => data,
        Err(failure) => return Some(failure.answer(json)),
    };
    let s = |k: &str| data[k].as_str().unwrap_or_default().to_owned();
    let mut text = if data["existing"] == true {
        let (session, mode) = (s("session"), s("mode"));
        format!("Review of #{n} is already open: {session}, {mode}")
    } else {
        let head: String = s("head").chars().take(7).collect();
        format!(
            "Started {}: review #{n}, round {}, {}, at {head} in {}",
            s("session"),
            data["round"],
            s("mode"),
            s("worktree")
        )
    };
    if data["guard"] == "prompt" {
        text.push_str(&format!("; {PROMPT_ONLY}"));
    }
    Some(say_data(json, &data, &text))
}

/// `guardOf`: Claude takes deny rules; any other agent only its prompt.
pub(crate) fn guard_of(agent: &str) -> &'static str {
    if agent == "claude" {
        "deny-rules"
    } else {
        "prompt"
    }
}

/// The live review named, as `start` names one already running.
fn existing(r: &Record) -> Value {
    json!({"session": r["id"], "existing": true, "mode": r.get("review").map(|v| &v["mode"]),
        "guard": guard_of(r["agent"].as_str().unwrap_or_default())})
}

/// review.ts `start` and `startReview`; `asked` is this start's own mode, over the project's usual.
pub fn start(
    call: &Call,
    project: &str,
    pr: f64,
    asked: Option<&'static str>,
) -> Option<Result<Value, Failure>> {
    let usage = |m: String| Some(Err(Failure::new("usage", m)));
    let (_, live) = reviews_of(call, project, pr)?;
    if let Some(live) = live
        .as_ref()
        .filter(|l| l.contains_key("review") && in_progress(l))
    {
        return Some(Ok(existing(live)));
    }
    let at = match crate::prs::reach::reach(call, project)? {
        Ok(at) => at,
        Err(failure) => return Some(Err(failure)),
    };
    let Some(agent) = at.agent.clone().filter(|a| !a.is_empty()) else {
        return usage(format!("{project} has no agent to review with"));
    };
    let n = crate::shared::formats::js_json::number_text(pr);
    if pr.fract() != 0.0 || pr < 1.0 {
        return usage(format!("{n} is not a pull request number"));
    }
    let (earlier, live) = reviews_of(call, project, pr)?;
    let live = live.filter(|l| l.contains_key("review"));
    if let Some(l) = live.as_ref().filter(|l| in_progress(l)) {
        return Some(Ok(existing(l)));
    }
    let mode = match asked {
        Some(mode) => mode,
        None => match crate::prs::review::defaults::usual(call, project) {
            Ok(mode) => mode,
            Err(failure) => return Some(Err(failure)),
        },
    };
    let post = mode == "post";
    if post && agent != "claude" {
        return usage(format!(
            "posting a review needs Claude, which publishes through mesa prs publish; {project} reviews with {agent}, which can only leave drafts: {INSTEAD}"
        ));
    }
    let (detail, head_ref) = match crate::prs::show::read_with(call, &at, pr) {
        Ok(read) => read,
        Err(failure) => return Some(Err(failure)),
    };
    let pending = detail["drafts"].as_array().map_or(0, Vec::len);
    if post && pending > 0 {
        return usage(format!(
            "you have {pending} pending drafts on #{n}, which posting the review would publish too: submit or discard them first, or {INSTEAD}"
        ));
    }
    if !is_branch(&at.path, &head_ref) {
        return usage(format!(
            "pull request #{n} names no head Mesa can fetch: {head_ref}"
        ));
    }
    let source = head_ref;
    if let Some(l) = &live {
        // A head origin does not name is no proof the author pushed: the open round is kept.
        match on_origin(&at.path, &source) {
            Some(h) if l.get("review").and_then(|r| r["head"].as_str()) != Some(h.as_str()) => {
                if let Err(failure) = stop(call, l["id"].as_str()?)? {
                    return Some(Err(failure));
                }
            }
            _ => return Some(Ok(existing(l))),
        }
    }
    let branch = format!("review/{n}");
    let (worktree, head) = match brought(&at, &earlier, &branch, &source, &n)? {
        Ok(brought) => brought,
        Err(failure) => return Some(Err(failure)),
    };
    let round = earlier
        .iter()
        .filter_map(|r| r.get("review").and_then(|v| v["round"].as_f64()))
        .fold(0.0, f64::max)
        + 1.0;
    let parent = earlier
        .last()
        .and_then(|r| r["id"].as_str())
        .map(str::to_owned);
    let review = json!({"pr": crate::shared::formats::js_json::number(pr), "round": crate::shared::formats::js_json::number(round), "mode": mode, "head": head});
    let rereview = round > 1.0 && crate::prs::show::my_threads(&detail).next().is_some();
    let goal = goal(call, &agent, pr, mode, rereview);
    let opened = match open(
        call,
        &at,
        &agent,
        &branch,
        worktree.as_deref(),
        goal,
        review,
        parent.as_deref(),
    )? {
        Ok(record) => record,
        Err(failure) => return Some(Err(failure)),
    };
    Some(Ok(
        json!({"session": opened["id"], "round": crate::shared::formats::js_json::number(round), "mode": mode,
        "worktree": opened.get("worktree").and_then(|w| w["path"].as_str()).unwrap_or_default(),
        "head": head, "existing": false, "guard": guard_of(&agent)}),
    ))
}

/// `sessions.stop` of an idle round the author pushed past, through `mesa stop`.
fn stop(call: &Call, id: &str) -> Option<Result<(), Failure>> {
    let profile = crate::profile::context::name(call)?;
    let args: Vec<String> = ["stop", "--profile", &profile, "--json", "--", id]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let said = crate::cli::commands::captured(&args, &[])?;
    Some(if said["ok"] == true {
        Ok(())
    } else {
        let e = &said["error"];
        let code = match e["code"].as_str() {
            Some("not_found") => "not_found",
            Some("usage") => "usage",
            _ => "internal",
        };
        Err(Failure::new(
            code,
            crate::sessions::host::client::js_string(&e["message"]),
        ))
    })
}

/// sessions.open with the review on its record: a worktree an earlier round's session holds is
/// taken over as a checkout, else one is made on the review branch.
#[allow(clippy::too_many_arguments)]
fn open(
    call: &Call,
    at: &Reached,
    agent: &str,
    branch: &str,
    checkout: Option<&str>,
    goal: String,
    review: Value,
    parent: Option<&str>,
) -> Option<Result<Record, Failure>> {
    let config_file = crate::profile::context::path(call, "config")?;
    let config = crate::profile::config::load(std::path::Path::new(&config_file))??;
    let worktree = match checkout {
        Some(path) => match crate::worktrees::create::checkout(call, &at.project, path)? {
            Ok(w) => Some(w),
            Err((code, message)) => return Some(Err(Failure::new(code, message))),
        },
        None => None,
    };
    let crew = match crate::bots::crew::Crew::load(call) {
        Ok(crew) => crew,
        Err(failure) => return Some(Err(failure)),
    };
    let by_bot = crew.caller_bot().is_some();
    // A review a bot starts reports to it, whoever started the round before, and one the person
    // starts after a bot's round is not that bot's.
    let parent = parent.filter(|id| !by_bot && crew.bot_of(id).is_none());
    let o = crate::sessions::start::open::Open {
        worker: false,
        project: Some(&at.project),
        general: false,
        agent: Some(agent),
        mode: None,
        model: None,
        effort: None,
        view: None,
        goal: Some(goal),
        parent,
        no_parent: parent.is_none() && !by_bot,
        after: None,
        branch: checkout.is_none().then(|| branch.to_owned()),
        base: None,
        background: false,
        with: Vec::new(),
        from: None,
        attach: false,
        checkout,
        worktree,
        decided: None,
        cwd: None,
        automation: None,
        review: Some(review),
        bot: None,
        slack: None,
        advisor: None,
        share: None,
    };
    Some(
        match crate::sessions::start::open::opened(call, config, &o)? {
            crate::sessions::start::open::Opened::Started(record, ..) => Ok(record),
            crate::sessions::start::open::Opened::Refused(failure) => Err(failure),
            crate::sessions::start::open::Opened::Said(_) => {
                Err(crate::cli::output::last_failure()
                    .map(|(_, m)| Failure::internal(m))
                    .unwrap_or_else(|| Failure::internal("the review session did not open")))
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_claude_takes_deny_rules() {
        assert_eq!(guard_of("codex"), "prompt");
    }
}
