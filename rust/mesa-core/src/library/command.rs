//! `mesa library`: which part answers each command, and the plain ones: status, leave, and a company
//! Skill switched on or off.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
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
        "library take" => shown(call, &take(call)?),
        _ => match Place::here(call).joined()? {
            Some(state) => shown(call, &state),
            None => none(),
        },
    };
    Ok(say_data(call.json, &data, &text))
}

fn none() -> (Value, String) {
    let text = "this profile has not joined a company library";
    (json!({"joined": false}), text.to_owned())
}

fn shown(call: &Call, state: &State) -> (Value, String) {
    let skills: Vec<Value> = Place::here(call)
        .shared()
        .into_iter()
        .map(|name| json!({"on": !state.off.contains(&name), "name": name}))
        .collect();
    let mut data = json!(state);
    data["joined"] = json!(true);
    data["skills"] = json!(skills);
    let v = &state.version;
    let mut lines = vec![format!("{}: version {}, {}", state.name, v.number, v.title)];
    lines.extend(skills.iter().map(|s| {
        let on = if s["on"] == true { "on" } else { "off" };
        format!("  {} {on}", s["name"].as_str().unwrap_or_default())
    }));
    let refused = state.refused.iter();
    lines.extend(refused.map(|r| format!("! refused {}", r.words())));
    lines.extend(state.problem.iter().map(|p| format!("! not reached: {p}")));
    (data, lines.join("\n"))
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
        place.link_skills(&state.off)
    })??;
    let text = format!("{name} is {}", if on { "on" } else { "off" });
    Ok((json!({"name": name, "enabled": on}), text))
}
