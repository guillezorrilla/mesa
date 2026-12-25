//! `mesa prs merge`: a pull request merged by a person, by project and number or by its URL. It is
//! refused when it is closed, when they may not merge, when the repository does not allow the way, when
//! the branch moved, and (unless --yes) when it conflicts, a check fails or a rule holds it back. Then
//! the provider merges it, at the head Mesa read; or GitHub's auto-merge goes on or off. Kept as a merge
//! receipt. The CLI's flag checks are cli/checks.rs's.

pub(super) mod bitbucket;
pub(super) mod github;
mod method;
mod rules;

use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::merge::method::Method;
use crate::prs::merge::rules::State;
use crate::prs::reach::Reached;
use crate::prs::reach::failure::{ReadFailure, unwrap};
use crate::shared::formats::js_json;

const NOT_MERGED: &str = "it was not merged";

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(merged(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn merged(call: &Call) -> Result<ExitCode, Failure> {
    crate::prs::reach::guard::by_a_person("Merging a pull request")?;
    let given = |f: &str| call.values.given(f);
    let auto = match (given("auto"), given("disable-auto")) {
        (true, _) => Some("on"),
        (_, true) => Some("off"),
        _ => None,
    };
    let pr = call.arg("pr");
    let (project, number) = match call.one("number") {
        Some(n) => (pr.to_owned(), crate::prs::reach::number(n)),
        None => match crate::prs::reach::link::url_target(call, pr) {
            Ok(target) => target,
            Err(code) => return Ok(code),
        },
    };
    let at = crate::prs::reach::reached(call, &project)?;
    let n = js_json::number_text(number);
    let name = format!("{project} #{n}");
    if at.provider != "github" && auto.is_some() {
        return Err(Failure::usage(format!(
            "{project} is on Bitbucket, which has no auto-merge"
        )));
    }
    let read = match at.provider {
        "github" => github::state(&at.repo, number),
        _ => bitbucket::state(&at.repo, &n),
    };
    let state = unwrap(at.cli(), read)?;
    let method = match auto {
        // It turns off whatever way was picked.
        Some("off") => open(&state, &name).map(|()| None)?,
        _ => Some(allowed(call, &at, &state, &name, auto)?),
    };
    let refused = method.and_then(|_| refusal(&state, &name, auto));
    if let Some((_, failure)) = &refused
        && !given("yes")
    {
        return Err(failure.clone());
    }

    let asker = call.values.value("caller").filter(|c| !c.is_empty());
    // The receipt's vault, settled before anything is merged.
    let vault = crate::receipts::write::vault_for(call)
        .unwrap_or_else(|| Err("no receipt: the vault could not be read".into()));
    let profile = crate::profile::context::current(call);
    let argv = crate::cli::dispatch::argv().unwrap_or_default();
    send(&at, &n, &name, method, &state.head, auto)?;

    let way = method.map(Method::name);
    let head = &state.head;
    let number = js_json::number(number);
    let auto_merge = way.filter(|_| auto == Some("on"));
    let data = json!({"project": project, "number": number, "method": way, "head": head,
        "checks": state.checks, "autoMerge": auto_merge});
    let mut inputs = json!({"project": project, "number": number, "method": way,
        "caller": asker.unwrap_or("cli")});
    if let Some(auto) = auto {
        inputs["auto"] = json!(auto);
    }
    if let Some((code, _)) = refused {
        inputs["confirmed"] = json!(code);
    }
    let by = way.unwrap_or_default();
    let (summary, text) = match auto {
        Some("on") => (
            format!("Turned on auto-merge for {name} ({by})"),
            format!("Auto-merge on for {name} ({by}): GitHub merges it once checks pass"),
        ),
        Some(_) => (
            format!("Turned off auto-merge for {name}"),
            format!("Auto-merge off for {name}"),
        ),
        None => (
            format!("Merged {name} ({by})"),
            format!(
                "Merged {name} ({by}) at {}",
                head.chars().take(7).collect::<String>()
            ),
        ),
    };
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "merge",
        summary,
        project: Some(project),
        inputs,
        outputs: json!({"provider": at.provider, "repo": at.repo, "head": head}),
        ..Default::default()
    };
    let kept = crate::receipts::write::kept(vault, &profile, &argv, action);
    Ok(crate::receipts::write::recorded(
        call.json, data, &text, kept,
    ))
}

fn open(state: &State, name: &str) -> Result<(), Failure> {
    match state.state.as_str() {
        "open" => Ok(()),
        other => Err(Failure::usage(format!("{name} is {other}"))),
    }
}

/// The way it is merged, once all that no yes changes lets it.
fn allowed(
    call: &Call,
    at: &Reached,
    state: &State,
    name: &str,
    auto: Option<&str>,
) -> Result<Method, Failure> {
    open(state, name)?;
    crate::prs::head::as_shown(call, Some(&state.head), name, NOT_MERGED)?;
    if state.rules.may == Some(false) {
        return Err(Failure::usage(format!(
            "you may not merge in {}, so someone who may has to merge {name}",
            at.repo
        )));
    }
    if auto.is_some() && !state.rules.auto {
        return Err(Failure::usage(format!(
            "{} does not allow auto-merge; turn on \"Allow auto-merge\" in its GitHub Settings > General",
            at.repo
        )));
    }
    let asked = Method::asked(call);
    state.rules.choose(asked, name, &at.repo, &state.url)
}

/// What a merge waits for a yes over: its code, and the refusal without one.
fn refusal(state: &State, name: &str, auto: Option<&str>) -> Option<(&'static str, Failure)> {
    let (checks, mergeable) = (&state.checks, &state.mergeable);
    let confirm = |code: &'static str, why: &str| {
        let message = format!("{name} {why}; confirm to merge anyway (--yes)");
        let details = json!({"refused": code, "checks": checks, "mergeable": mergeable});
        Some((code, Failure::usage(message).with(details)))
    };
    if mergeable == "conflicting" {
        return confirm("conflicting", "conflicts with its base");
    }
    if checks == "failing" {
        return confirm("checks-failing", "has failing checks");
    }
    // Auto-merge is what waits for the rules.
    let blocked = state.rules.blocked.as_deref().filter(|_| auto.is_none())?;
    if blocked.is_empty() {
        return None;
    }
    let message = format!(
        "{name} cannot be merged yet. {} Confirm to try anyway (--yes)",
        blocked.join(" ")
    );
    let details = json!({"refused": "blocked", "blocked": blocked});
    Some(("blocked", Failure::usage(message).with(details)))
}

/// The provider's own merge, or auto-merge turned on or off; `method` is none only for off.
fn send(
    at: &Reached,
    n: &str,
    name: &str,
    method: Option<Method>,
    head: &str,
    auto: Option<&str>,
) -> Result<(), Failure> {
    let sent = if at.provider == "github" {
        github::merge(&at.repo, n, method, head, auto)
    } else {
        let Some(strategy) = method.and_then(Method::strategy) else {
            return Err(Failure::usage(format!(
                "Mesa cannot merge {name} that way on Bitbucket"
            )));
        };
        // twg cannot hold a merge to a head, so it is read again as late as can be.
        let now = unwrap(at.cli(), bitbucket::head(&at.repo, n))?;
        if !crate::prs::head::same(&now, head) {
            return Err(crate::prs::head::moved(name, &now, NOT_MERGED));
        }
        bitbucket::merge(&at.repo, n, strategy)
    };
    sent.map_err(|why| not_sent(at.cli(), why))
}

/// Why the provider's program did not merge it, or did not say in time.
fn not_sent(cli: &str, (reason, detail): ReadFailure) -> Failure {
    let detail = detail.unwrap_or_default();
    let detail = detail.trim();
    // twg's own words when a merge outlives its wait.
    let late = ["did not complete within", "was not merged within"];
    if reason != "failed" || late.iter().any(|l| detail.contains(l)) {
        return Failure::internal(format!(
            "{cli} did not say in time that it is done, so look at the pull request before you try again"
        ));
    }
    Failure::internal(match detail {
        "" => format!("{cli} failed"),
        said => format!("{cli} failed: {said}"),
    })
}
