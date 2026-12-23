//! `mesa library`: which part answers each command, and the plain ones: status, leave, and a company
//! Skill switched on or off.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::library::company;
use crate::library::host::Host;
use crate::library::host::merges::{Stands, approval};
use crate::library::place::{Place, State};
use crate::library::proposals::draft::Drafts;
use crate::library::proposals::draft_command::row;
use crate::library::versions::take::take;
use crate::library::way::Way;
use crate::profile::context::person_only;

/// What only a library with signed approvals has; the others go by the host's own people and reviews.
const SIGNED: &[&str] = &[
    "library people",
    "library role",
    "library confirm",
    "library remove",
    "library owner",
    "library key",
    "library accept-key",
    "library proposals",
    "library proposal",
    "library approve",
    "library send-back",
];

/// The library this profile is in, when the host merges its changes.
fn merges(joined: Result<Option<State>, Failure>) -> Result<Option<State>, Failure> {
    Ok(joined?.filter(|state| state.way == Way::PullRequests))
}

/// The link others join with. Who may open the repository is set at the host.
fn invitation(state: &State) -> Result<(Value, String), Failure> {
    let at = crate::library::host::place(&state.url).map_err(Failure::usage)?;
    let invitation = state.invitation(at.host.me().ok().map(|me| me.login));
    let (link, access) = (invitation.link(), at.access_page());
    let text = format!(
        "{link}\nIt gives no access: whoever joins has to be let into the repository first, at {access}"
    );
    Ok((json!({"link": link, "access": access}), text))
}

/// The invitation to the library this profile is in, if it is in one.
pub(crate) fn own_link(call: &Call) -> Result<Option<String>, Failure> {
    let state = Place::here(call).joined()?;
    let link = state.map(|state| invitation(&state)).transpose()?;
    Ok(link.and_then(|(data, _)| data["link"].as_str().map(str::to_owned)))
}

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::config::opened(call)?;
    let name = call.name.as_str();
    let joined = Place::here(call).joined();
    if SIGNED.contains(&name)
        && let Ok(Some(state)) = &joined
    {
        crate::library::way::signed_only(state)?;
    }
    let (data, text) = match name {
        "library invite" if merges(joined)?.is_some() => {
            person_only("Inviting someone to a company library")?;
            let named = !call.arg("login").is_empty();
            if named || ["role", "parts"].iter().any(|f| call.values.given(f)) {
                return Err(Failure::usage(
                    "access is given at the host here, so an invitation names nobody: mesa library invite",
                ));
            }
            invitation(&Place::here(call).require()?)?
        }
        "library take-back" if merges(Place::here(call).joined())?.is_some() => {
            let (skill, to) = (
                call.arg("skill"),
                call.values.value("to").unwrap_or_default(),
            );
            let message = format!(
                "here the host approves each change, this one too: mesa library change {skill} --at {to}, and then mesa library propose"
            );
            return Err(Failure::usage(message));
        }
        "library join" => {
            person_only("Joining a company library")?;
            crate::library::setup::join::join(call, call.arg("invitation"))?
        }
        "library leave" => {
            person_only("Leaving a company library")?;
            company::may_leave(call)?;
            let place = Place::here(call);
            let state = place.require()?;
            place.leave()?;
            if let Ok(at) = crate::library::host::place(&state.url) {
                let data = json!({"start": state.start});
                crate::library::audit::done(call, "library.left", &at.repository(), data);
            }
            let text = format!("left {}'s library; its Skills are off", state.name);
            (json!({"left": true, "name": state.name}), text)
        }
        "library skill" => {
            person_only("Switching a company Skill")?;
            switch(call)?
        }
        "library people" => crate::library::people::staff::answer(call)?,
        "library invite" | "library role" | "library confirm" | "library remove"
        | "library owner" | "library accept-key" => {
            person_only("Changing a company library's people")?;
            crate::library::people::staff::answer(call)?
        }
        "library change" => crate::library::proposals::draft_command::change(call)?,
        "library diff" => crate::library::proposals::draft_command::diff(call)?,
        "library drop" => {
            person_only("Giving up your copy of a company Skill")?;
            crate::library::proposals::draft_command::drop(call)?
        }
        "library bots"
        | "library bot"
        | "library install"
        | "library improvements"
        | "library accept"
        | "library leave-out"
        | "library propose-bot" => crate::library::bots::command::answer(call)?,
        "library propose-note" => crate::library::notes::propose::propose(call)?,
        "library propose" => {
            person_only("Proposing a change to a company library")?;
            crate::library::proposals::propose::propose(call)?
        }
        "library proposals" => crate::library::proposals::approve::proposals(call)?,
        "library proposal" => crate::library::proposals::approve::proposal(call)?,
        "library approve" => {
            person_only("Approving a change to a company library")?;
            crate::library::proposals::approve::approve(call)?
        }
        "library send-back" => {
            person_only("Sending a proposal back")?;
            crate::library::proposals::approve::send_back(call)?
        }
        "library history" => crate::library::versions::history::history(call)?,
        "library take-back" => {
            person_only("Taking a company Skill back")?;
            crate::library::proposals::take_back::take_back(call)?
        }
        "library start" => {
            person_only("Starting a company library")?;
            company::may_start()?;
            crate::library::setup::start::start(call)?
        }
        "library look" => crate::library::setup::adopt::look(call)?,
        "library adopt" => {
            person_only("Making a repository your company's library")?;
            company::may_start()?;
            crate::library::setup::adopt::adopt(call)?
        }
        "library move" => {
            person_only("Moving a company library")?;
            crate::library::setup::relocate::relocate(call)?
        }
        "library access" | "library find-people" => crate::library::people::access::answer(call)?,
        "library give-access" | "library end-access" => {
            person_only("Changing who may open a company library")?;
            crate::library::people::access::answer(call)?
        }
        "library key" => {
            person_only("A key for a company library")?;
            crate::library::signing::command::own(call)?
        }
        // The app asks every few minutes in every profile, so none joined is an answer.
        "library take" => {
            company::follow(call)?;
            // From another library than the company's nothing new is taken.
            if waiting(call)?.is_none() && company::in_use(&Place::here(call))?.is_some() {
                let state = take(call)?;
                crate::library::proposals::news::look(call, &state);
            }
            now(call)?
        }
        _ => now(call)?,
    };
    Ok(say_data(call.json, &data, &text))
}

fn waiting(call: &Call) -> Result<Option<String>, Failure> {
    let profile = crate::profile::context::current(call);
    company::waiting(&Place::here(call), &profile)
}

/// The library this profile uses as it is now, or that it uses none.
fn now(call: &Call) -> Result<(Value, String), Failure> {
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
        let sent = stands.zip(d["url"].as_str());
        let sent = sent.map(|(stands, url)| format!("; {url} {}", stands.words()));
        format!(
            "  your copy of {}, {used}{}",
            d["name"].as_str().unwrap_or_default(),
            sent.unwrap_or_default()
        )
    }));
    if state.way == Way::PullRequests {
        let url = v.url.iter().map(|url| format!(", {url}"));
        let by = approval(Host::of(&state.url), v.approver.as_deref());
        lines.insert(1, format!("  {by}{}", url.collect::<String>()));
    }
    if state.started && state.asks_approval == Some(false) {
        lines.push(format!(
            "! {}",
            crate::library::setup::start::no_approval(Host::of(&state.url))
        ));
    }
    let refused = state.refused.iter();
    lines.extend(refused.map(|r| format!("! refused {}", r.words())));
    lines.extend(state.problem.iter().map(|p| format!("! not reached: {p}")));
    Ok((data, lines.join("\n")))
}

/// `mesa library skill <name> --enabled true|false`, for this Mac's profile alone.
fn switch(call: &Call) -> Result<(Value, String), Failure> {
    let name = call.arg("name").to_owned();
    let on = match call.values.value("enabled").unwrap_or_default() {
        "true" => true,
        "false" => false,
        _ => return Err(Failure::usage("--enabled must be true or false")),
    };
    let place = Place::here(call);
    place.require()?;
    place.alone(|| {
        let mut state = place.require()?;
        if !place.shared().contains(&name) {
            let message = format!("no company Skill {name} in {}'s library", state.name);
            return Err(Failure::new("not_found", message));
        }
        state.off.retain(|s| *s != name);
        if !on {
            state.off.push(name.clone());
        }
        place.save(&state)?;
        place.link_skills(&state)
    })??;
    let text = format!("{name} is {}", if on { "on" } else { "off" });
    Ok((json!({"name": name, "enabled": on}), text))
}
