//! `mesa library`: the library this profile uses, as it stands on this Mac.

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::company;
use crate::library::host::Host;
use crate::library::host::merges::{Stands, approval};
use crate::library::place::{Place, State};
use crate::library::proposals::draft::Drafts;
use crate::library::proposals::draft_command::row;
use crate::library::way::Way;

/// Why this profile is not in its company's library yet, when it is to be.
pub(super) fn waiting(call: &Call) -> Result<Option<String>, Failure> {
    let profile = crate::profile::context::current(call);
    company::waiting(&Place::here(call), &profile)
}

/// The library this profile uses as it is now, or that it uses none.
pub(super) fn now(call: &Call) -> Result<(Value, String), Failure> {
    let decided = company::decides(&crate::profile::context::current(call))?;
    let (mut data, mut text) = match company::in_use(&Place::here(call))? {
        Some(state) => shown(call, &state)?,
        None => {
            let text = match decided {
                Some("off") => "company libraries are turned off by your company",
                _ => "this profile has not joined a company library",
            };
            let asked = crate::library::setup::adopt::waiting(call);
            let mut data = json!({"joined": false});
            if let Some(asked) = asked {
                data["asked"] = json!(asked);
            }
            (data, text.to_owned())
        }
    };
    if let Some(decided) = decided {
        data["company"] = json!(decided);
    }
    if let Some(why) = waiting(call)? {
        text = format!("{text}\n! not in your company's library yet: {why}");
        data["waiting"] = json!(why);
    }
    Ok((data, text))
}

fn shown(call: &Call, state: &State) -> Result<(Value, String), Failure> {
    let place = Place::here(call);
    let drafts = Drafts::of(&place, state).all();
    let repo = crate::library::versions::take::copy(&place)?;
    let drafts = drafts.iter().map(|d| row(&repo, &place, state, d));
    let drafts = drafts.collect::<Result<Vec<Value>, Failure>>()?;
    let skills: Vec<Value> = Place::here(call)
        .shared()
        .into_iter()
        .map(|name| json!({"on": !state.off.contains(&name), "name": name}))
        .collect();
    let mut data = json!(state);
    data["joined"] = json!(true);
    data["skills"] = json!(skills);
    data["drafts"] = json!(drafts);
    data["host"] = json!(Host::of(&state.url).name());
    data["approvalRule"] = json!(crate::library::setup::start::approval_rule(Host::of(
        &state.url
    )));
    let at = crate::library::host::place(&state.url).ok();
    data["repository"] = json!(at.as_ref().map(|at| at.repository()));
    data["rulesPage"] = json!(at.map(|at| at.rules_page()));
    let v = &state.version;
    let mut lines = vec![format!("{}: version {}, {}", state.name, v.number, v.title)];
    lines.extend(skills.iter().map(|s| {
        let on = if s["on"] == true { "on" } else { "off" };
        format!("  {} {on}", s["name"].as_str().unwrap_or_default())
    }));
    lines.extend(drafts.iter().map(|d| {
        let used = if d["used"] == true {
            "in use"
        } else {
            "not in use"
        };
        let stands = serde_json::from_value::<Stands>(d["stands"].clone()).ok();
        // The host has not said yet how a new one stands.
        let sent = d["url"].as_str().map(|url| match stands {
            Some(stands) => format!("; {url} {}", stands.words()),
            None => format!("; proposed: {url}"),
        });
        format!(
            "  your copy of {}, {used}{}",
            d["name"].as_str().unwrap_or_default(),
            sent.unwrap_or_default()
        )
    }));
    if state.way == Way::PullRequests {
        let url = v.url.iter().map(|url| format!(", {url}"));
        let by = approval(v.number, v.approver.as_deref());
        lines.insert(1, format!("  {by}{}", url.collect::<String>()));
    }
    if state.asks_approval == Some(false) {
        lines.push(format!(
            "! {}",
            crate::library::setup::start::no_approval(Host::of(&state.url), state.started)
        ));
    }
    lines.extend(state.missing.iter().cloned());
    let refused = state.refused.iter();
    lines.extend(refused.map(|r| format!("! refused {}", r.words())));
    lines.extend(
        state
            .problem
            .iter()
            .map(|p| format!("! could not be read: {p}")),
    );
    Ok((data, lines.join("\n")))
}
