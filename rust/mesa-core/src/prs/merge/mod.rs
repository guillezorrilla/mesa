//! `mesa prs merge`: a pull request merged by project and number (in a session, the number alone) or by
//! its URL, never by a review session. It is refused when it is closed, when the person may not merge,
//! when the repository does not allow the way, when the branch moved, and (unless --yes) when it
//! conflicts, a check fails or a rule holds it back. Then the provider merges it, at the head Mesa
//! read; or GitHub's auto-merge goes on or off. Kept as a merge receipt. The CLI's flag checks are
//! cli/checks.rs's.

pub(super) mod bitbucket;
pub(super) mod github;
pub(crate) mod method;
mod rules;

use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::merge::method::Method;
use crate::prs::merge::rules::State;
use crate::prs::reach::Reached;
use crate::prs::reach::failure::{ReadFailure, brief, unwrap};
use crate::shared::formats::js_json;

const NOT_MERGED: &str = "it was not merged";

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(merged(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

#[derive(Clone, Copy, PartialEq)]
enum Auto {
    On,
    Off,
}

fn merged(call: &Call) -> Result<ExitCode, Failure> {
    crate::prs::reach::guard::not_in_a_review(call, "merge a pull request")?;
    let given = |f: &str| call.values.given(f);
    let auto = match (given("auto"), given("disable-auto")) {
        (true, _) => Some(Auto::On),
        (_, true) => Some(Auto::Off),
        _ => None,
    };
    let pr = call.arg("pr");
    let (project, number) = match call.one("number") {
        None if pr.contains(':') => match crate::prs::reach::link::url_target(call, pr) {
            Ok(target) => target,
            Err(code) => return Ok(code),
        },
        _ => crate::prs::review::caller::target(call)?,
    };
    let at = crate::prs::reach::reached(call, &project)?;
    let _acting = crate::prs::list::kept::acting(call, &at, number);
    let n = js_json::number_text(number);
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
    let name = format!("{project} #{n}");
    let merge = Merge {
        at,
        n,
        name,
        state,
        auto,
    };
    let method = merge.allowed(call)?;
    let refused = method.and_then(|_| merge.refusal());
    if let Some((_, failure)) = &refused
        && !given("yes")
    {
        return Err(failure.clone());
    }

    // The receipt's vault, settled before anything is merged.
    let vault = crate::receipts::write::vault_for(call)
        .unwrap_or_else(|| Err("no receipt: the vault could not be read".into()));
    let profile = crate::profile::context::current(call);
    let argv = crate::cli::dispatch::argv().unwrap_or_default();
    merge.send(method)?;

    let (method, head) = (method.map(Method::name), &merge.state.head);
    let number = js_json::number(number);
    let data = json!({"project": project, "number": number, "method": method, "head": head,
        "checks": merge.state.checks, "autoMerge": method.filter(|_| auto == Some(Auto::On))});
    let asker = call.values.value("caller").filter(|c| !c.is_empty());
    let mut inputs = json!({"project": project, "number": number, "method": method,
        "caller": asker.unwrap_or("cli")});
    if let Some(auto) = auto {
        inputs["auto"] = json!(if auto == Auto::On { "on" } else { "off" });
    }
    if let Some((code, _)) = refused {
        inputs["confirmed"] = json!(code);
    }
    let (summary, text) = merge.said(method.unwrap_or_default());
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "merge",
        summary,
        project: Some(project),
        actor: crate::profile::context::window_id(),
        inputs,
        outputs: json!({"provider": merge.at.provider, "repo": merge.at.repo, "head": head}),
        ..Default::default()
    };
    let kept = crate::receipts::write::kept(vault, &profile, &argv, action);
    Ok(crate::receipts::write::recorded(
        call.json, data, &text, kept,
    ))
}

/// One merge that is asked for, or auto-merge turned on or off, with what the provider said first.
struct Merge {
    at: Reached,
    n: String,
    /// The pull request, as a person reads it.
    name: String,
    state: State,
    auto: Option<Auto>,
}

impl Merge {
    /// The way it is merged, once all that no yes changes lets it; none when auto-merge goes off,
    /// whatever way was picked.
    fn allowed(&self, call: &Call) -> Result<Option<Method>, Failure> {
        let (state, name, repo) = (&self.state, &self.name, &self.at.repo);
        if state.state != "open" {
            return Err(Failure::usage(format!("{name} is {}", state.state)));
        }
        if self.auto == Some(Auto::Off) {
            return Ok(None);
        }
        crate::prs::head::as_shown(call, Some(&state.head), name, NOT_MERGED)?;
        if state.rules.may == Some(false) {
            return Err(Failure::usage(format!(
                "you may not merge in {repo}, so someone who may has to merge {name}"
            )));
        }
        if self.auto.is_some() && !state.rules.auto {
            return Err(Failure::usage(format!(
                "{repo} does not allow auto-merge; turn on \"Allow auto-merge\" in its GitHub Settings > General"
            )));
        }
        let asked = Method::asked(call);
        state
            .rules
            .choose(asked, name, &self.at, &state.url)
            .map(Some)
    }

    /// What a merge waits for a yes over: its code, and the refusal without one.
    fn refusal(&self) -> Option<(&'static str, Failure)> {
        let (
            name,
            State {
                checks, mergeable, ..
            },
        ) = (&self.name, &self.state);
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
        let blocked = self.state.rules.blocked.as_deref();
        let blocked = blocked.filter(|b| self.auto.is_none() && !b.is_empty())?;
        let message = format!(
            "{name} cannot be merged yet. {} Confirm to try anyway (--yes)",
            blocked.join(" ")
        );
        let details = json!({"refused": "blocked", "blocked": blocked});
        Some(("blocked", Failure::usage(message).with(details)))
    }

    /// The provider's own merge, or auto-merge turned on or off; `method` is none only for off.
    fn send(&self, method: Option<Method>) -> Result<(), Failure> {
        let (at, n, name, head) = (&self.at, &self.n, &self.name, &self.state.head);
        let sent = match (at.provider, self.auto, method) {
            ("github", Some(Auto::Off), _) => github::auto_off(&at.repo, n),
            ("github", auto, Some(method)) => {
                github::merge(&at.repo, n, method, head, auto.is_some())
            }
            (_, _, method) => {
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
            }
        };
        sent.map_err(|why| not_sent(at.cli(), why))
    }

    /// What was done with `method`: for the receipt, and for the person.
    fn said(&self, method: &str) -> (String, String) {
        let name = &self.name;
        match self.auto {
            Some(Auto::On) => (
                format!("Turned on auto-merge for {name} ({method})"),
                format!("Auto-merge on for {name} ({method}): GitHub merges it once checks pass"),
            ),
            Some(Auto::Off) => (
                format!("Turned off auto-merge for {name}"),
                format!("Auto-merge off for {name}"),
            ),
            None => {
                let done = format!("Merged {name} ({method})");
                let head: String = self.state.head.chars().take(7).collect();
                (done.clone(), format!("{done} at {head}"))
            }
        }
    }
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
    Failure::internal(match brief(Some(detail.to_owned())) {
        None => format!("{cli} failed"),
        Some(said) => format!("{cli} failed: {said}"),
    })
}
