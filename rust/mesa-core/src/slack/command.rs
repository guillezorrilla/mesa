//! `mesa slack`: each subcommand to its module, the changes only for the person.

use std::process::ExitCode;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let anyones = match call.name.as_str() {
        "slack manifest" | "slack status" | "slack askers list" => true,
        "slack asks" => call.one("state").is_none(),
        "slack default" => call.one("name").is_none(),
        "slack serve" => !call.values.given("install") && !call.values.given("uninstall"),
        // A bot's own, and only to the thread that asked it.
        "slack reply" => true,
        _ => false,
    };
    if !anyones {
        // Who can ask from Slack is the person's to say (ADR-0040).
        crate::profile::context::person_only(&format!("mesa {}", call.name))?;
    }
    match call.name.as_str() {
        "slack manifest" => crate::slack::manifest::answer(call),
        "slack people" => crate::slack::people::answer(call),
        "slack connect" => crate::slack::connect::connect(call),
        "slack disconnect" => crate::slack::connect::disconnect(call),
        "slack serve" => crate::slack::listener::serve::answer(call),
        "slack asks" if anyones => crate::slack::asks::list::answer(call),
        "slack asks" => crate::slack::people::askers::switch(call),
        "slack reply" => crate::slack::posting::reply::answer(call),
        "slack default" => crate::slack::default_bot::answer(call),
        "slack askers add" => crate::slack::people::askers::change(call, true),
        "slack askers remove" => crate::slack::people::askers::change(call, false),
        "slack askers list" => crate::slack::people::askers::list(call),
        // "slack status", the last name cli/commands.rs routes here.
        _ => crate::slack::status::answer(call),
    }
}
