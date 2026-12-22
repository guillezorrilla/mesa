//! `mesa library`: which part answers each command, and the plain ones: status, leave, and a company
//! Skill switched on or off.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::library::draft::Drafts;
use crate::library::draft_command::row;
use crate::library::place::{Place, State};
use crate::library::take::take;
use crate::profile::context::person_only;

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::config::opened(call)?;
    let (data, text) = match call.name.as_str() {
        "library join" => {
            person_only("Joining a company library")?;
            crate::library::join::join(call, call.arg("invitation"))?
        }
        "library leave" => {
            person_only("Leaving a company library")?;
            let place = Place::here(call);
            let state = place.require()?;
            place.leave()?;
            if let Ok(at) = crate::library::host::place(&state.url) {
                let repository = format!("{}/{}", at.owner, at.name);
                let data = json!({"start": state.start});
                crate::library::audit::done(call, "library.left", &repository, data);
            }
            let text = format!("left {}'s library; its Skills are off", state.name);
            (json!({"left": true, "name": state.name}), text)
        }
        "library skill" => {
            person_only("Switching a company Skill")?;
            switch(call)?
        }
        "library people" => crate::library::staff::answer(call)?,
        "library invite" | "library role" | "library confirm" | "library remove"
        | "library owner" | "library accept-key" => {
            person_only("Changing a company library's people")?;
            crate::library::staff::answer(call)?
        }
        "library change" => crate::library::draft_command::change(call)?,
        "library diff" => crate::library::draft_command::diff(call)?,
        "library drop" => {
            person_only("Giving up your copy of a company Skill")?;
            crate::library::draft_command::drop(call)?
        }
        "library propose" => {
            person_only("Proposing a change to a company library")?;
            crate::library::propose::propose(call)?
        }
        "library proposals" => crate::library::approve::proposals(call)?,
        "library proposal" => crate::library::approve::proposal(call)?,
        "library approve" => {
            person_only("Approving a change to a company library")?;
            crate::library::approve::approve(call)?
        }
        "library send-back" => {
            person_only("Sending a proposal back")?;
            crate::library::approve::send_back(call)?
        }
        "library history" => crate::library::history::history(call)?,
        "library take-back" => {
            person_only("Taking a company Skill back")?;
            crate::library::take_back::take_back(call)?
        }
        "library start" => {
            person_only("Starting a company library")?;
            crate::library::start::start(call)?
        }
        "library key" => {
            person_only("A key for a company library")?;
            crate::library::key_command::own(call)?
        }
        // The app asks every few minutes in every profile, so none joined is an answer.
        "library take" if Place::here(call).joined()?.is_none() => none(),
        "library take" => {
            let state = take(call)?;
            crate::library::proposal_news::look(call, &state);
            shown(call, &state)?
        }
        _ => match Place::here(call).joined()? {
            Some(state) => shown(call, &state)?,
            None => none(),
        },
    };
    Ok(say_data(call.json, &data, &text))
}

fn none() -> (Value, String) {
    let text = "this profile has not joined a company library";
    (json!({"joined": false}), text.to_owned())
}

fn shown(call: &Call, state: &State) -> Result<(Value, String), Failure> {
    let place = Place::here(call);
    let drafts = Drafts::of(&place, state).all();
    let repo = crate::library::take::copy(&place)?;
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
        format!(
            "  your copy of {}, {used}",
            d["name"].as_str().unwrap_or_default()
        )
    }));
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
