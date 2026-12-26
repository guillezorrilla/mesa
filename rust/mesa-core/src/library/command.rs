//! `mesa library`: which part answers each command, and the plain ones: the link others join with, leave,
//! and a company skill switched on or off.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::library::company;
use crate::library::place::{Place, State};
use crate::library::status::{now, waiting};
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
            // First, as nothing is left to find them by after; a session's start brings them back
            // where leaving fails.
            let kept = crate::skills::service::unlink(call, &place.skills());
            place.leave()?;
            if let Ok(at) = crate::library::host::place(&state.url) {
                let data = json!({"start": state.start});
                crate::library::audit::done(call, "library.left", &at.repository(), data);
            }
            let mut text = format!("left {}'s library; its skills are off", state.name);
            for link in &kept {
                text.push_str(&format!("\n! the link {link} could not be removed"));
            }
            (
                json!({"left": true, "name": state.name, "links": kept}),
                text,
            )
        }
        "library skill" => {
            person_only("Switching a company skill")?;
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
            person_only("Giving up your copy of a company skill")?;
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
            person_only("Taking a company skill back")?;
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
            let message = format!("no company skill {name} in {}'s library", state.name);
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
