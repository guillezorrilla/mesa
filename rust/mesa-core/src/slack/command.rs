//! `mesa slack`: each subcommand to its module, the changes only for the person.

use std::process::ExitCode;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let reads = matches!(
        call.name.as_str(),
        "slack manifest" | "slack status" | "slack askers list"
    ) || call.name == "slack serve"
        && !call.values.given("install")
        && !call.values.given("uninstall");
    if !reads {
        // Who can ask from Slack is the person's to say (ADR-0040).
        crate::profile::context::person_only(&format!("mesa {}", call.name))?;
    }
    match call.name.as_str() {
        "slack manifest" => crate::slack::manifest::answer(call),
        "slack connect" => crate::slack::connect::connect(call),
        "slack disconnect" => crate::slack::connect::disconnect(call),
        "slack serve" => crate::slack::serve::answer(call),
        "slack asks" => crate::slack::askers::switch(call),
        "slack askers add" => crate::slack::askers::change(call, true),
        "slack askers remove" => crate::slack::askers::change(call, false),
        "slack askers list" => crate::slack::askers::list(call),
        // "slack status", the last name cli/commands.rs routes here.
        _ => crate::slack::status::answer(call),
    }
}
