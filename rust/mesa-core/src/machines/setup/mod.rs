//! `mesa machines setup`: what a machine still needs, step by step. Each step's state is read off the
//! machine each time, so the list can be asked for again at any time, and asking changes nothing there.
//! What needs a person (sudo, a scan) is a command to run in a terminal; Mesa never runs sudo.

mod seen;
mod steps;

use std::process::ExitCode;

use serde_json::json;

pub(super) use self::seen::Seen;
pub(super) use self::steps::to_install;
use self::steps::{STEPS, Step, steps};
use crate::agents::sign_in::ways::way;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::machines::link::Link;
use crate::machines::store;

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let mut machine = store::find(call.arg("name"))?;
    for (flag, out) in [("skip", true), ("unskip", false)] {
        let Some(id) = call.values.value(flag) else {
            continue;
        };
        let known = STEPS.into_iter();
        if !known.clone().any(|step| step.0 == id && step.2) {
            let can: Vec<&str> = known.filter(|step| step.2).map(|step| step.0).collect();
            let message = format!("no step {id} to leave out: {}", can.join(", "));
            return Err(Failure::usage(message));
        }
        machine = store::skip(&machine.name, id, out)?;
    }
    if let Some(answer) = call.values.value("trust") {
        crate::profile::context::person_only("Trusting folders")?;
        crate::machines::link::data(&machine, &["agents", "trust", "--", answer])?;
    }
    let here = &crate::cli::table::table().version;
    let seen = match Link::open(&machine) {
        Ok(mut link) if link.version == *here => Some(Seen::read(&mut link)?),
        // Another version may not know what is asked.
        Ok(link) => Some(Seen {
            version: link.version.clone(),
            ..Seen::default()
        }),
        Err(failure) if failure.code == "machine_no_mesa" => None,
        Err(failure) => return Err(failure),
    };
    let all = steps(&machine, seen.as_ref(), here);
    let left = all.iter().filter(|step| step.needed).count();
    let terminal = machine.terminal_by_hand();
    let data = json!({
        "name": machine.name,
        "terminal": terminal,
        "left": left,
        "steps": all.iter().map(Step::json).collect::<Vec<_>>(),
    });
    let mut text: Vec<String> = Vec::new();
    for step in &all {
        text.push(format!("{:<8}{}", step.state, step.title));
        if step.state == "todo" {
            text.push(format!("        {}", step.line));
            text.extend(step.commands.iter().map(|c| format!("          {c}")));
            let ours = match step.asks {
                true => Some(format!(
                    "mesa machines welcome {} {}",
                    machine.name, step.id
                )),
                false => ours(step.id, &machine.name),
            };
            text.extend(ours.map(|c| format!("        On this Mac: {c}")));
        }
    }
    if all.iter().any(|step| !step.commands.is_empty()) {
        text.push(format!(
            "\nRun a command of these there: {terminal} '<command>'"
        ));
    }
    Ok(say_data(call.json, &data, &text.join("\n")))
}

/// The command on this Mac that does a step.
fn ours(id: &str, name: &str) -> Option<String> {
    Some(match id {
        "vault" => format!("mesa machines vault new {name}, or mesa machines vault send {name}"),
        "restart" => format!("mesa --machine {name} automations install"),
        "project" => format!("mesa --machine {name} projects clone <address>"),
        "copy" => format!("mesa machines vault sync {name}"),
        "trust" => {
            format!("mesa machines setup {name} --trust projects, or ask to be asked for each")
        }
        _ if way(id).is_some() => format!("mesa machines sign-in {name} {id}"),
        _ => return None,
    })
}
