//! `mesa machines move` and `mesa machines moves`: only a person runs them.

use std::process::ExitCode;

use serde_json::{Value, json};

use super::plan::Plan;
use super::{arrive, copy, ends, progress, start, words};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::decisions::guardrail::gate::agreed;
use crate::machines::command::{company, noticed};
use crate::profile::context::person_only;
use crate::profile::moves::journal::{self, Journal};
use crate::profile::moves::side::Side;

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    if call.name == "machines arrive" {
        return arrive::answer(call);
    }
    person_only("Moving to a machine")?;
    let (data, text) = match call.name.as_str() {
        "machines move" => moved(call)?,
        "machines moves undo" => {
            let name = call.arg("name");
            let question = format!("Remove from {name} what was copied there and has not changed?");
            agreed(
                call,
                "",
                &question,
                "this removes the copy: pass --yes to agree",
                "nothing was removed",
            )?;
            let data = ends::undo(call, name)?;
            let text = words::undone(&data, name);
            (data, text)
        }
        "machines moves use" => {
            let name = call.arg("name");
            let question = format!(
                "Pause on this Mac the bots and Automations that were copied, and start them on {name}?"
            );
            agreed(
                call,
                "",
                &question,
                "this pauses them here and starts them there: pass --yes to agree",
                "nothing was changed",
            )?;
            let data = start::run(call, name)?;
            let text = words::used(&data);
            (data, text)
        }
        _ => list(call)?,
    };
    Ok(say_data(call.json, &data, &text))
}

fn list(call: &Call) -> Result<(Value, String), Failure> {
    let side = Side::here(call)?;
    let all = Journal::to_machines(&side)?;
    let rows = all.iter().map(|journal| {
        let mut row = journal.json();
        if let Some(own) = &journal.machine {
            row["without"] = json!(own.without);
            row["connect"] = json!(own.connect);
            row["used"] = json!(own.used);
            row["undoing"] = json!(own.undoing);
        }
        row["progress"] = progress::progress(&side, &journal.id);
        row
    });
    let data: Value = rows.collect();
    let text = words::moves(&data);
    Ok((data, text))
}

fn moved(call: &Call) -> Result<(Value, String), Failure> {
    let company = company();
    let plan = Plan::of(call)?;
    let mut data = noticed(plan.json(), company.as_deref());
    let mut text = words::described(&data);
    if call.values.given("dry-run") {
        return Ok((data, text));
    }
    // The connection is not held while a person thinks.
    drop(plan);
    // A yes given before is asked nothing, and has to know this before the copy too.
    let history = data["careful"].as_array().into_iter().flatten();
    if call.values.given("yes")
        && !call.json
        && history.into_iter().any(|c| c["why"] == words::HISTORY)
    {
        eprintln!("Git history: {}.\n", words::HISTORY);
    }
    agreed(
        call,
        &text,
        "Copy it?",
        "this copies to the machine: pass --yes to agree",
        "nothing was copied",
    )?;
    let side = Side::here(call)?;
    let journal = journal::alone(&side, || copy::run(Plan::of(call)?)).map_err(|failure| {
        match failure.code {
            "machine_lost" | "machine_away" => Failure::new(
                failure.code,
                format!(
                    "The connection to {} was lost. What arrived stays, and the same move goes on from there.",
                    call.arg("name")
                ),
            ),
            _ => failure,
        }
    })?;
    data["copied"] = json!(true);
    data["move"] = json!(journal.id);
    text.push_str(&words::copied(&journal.to));
    Ok((data, text))
}
