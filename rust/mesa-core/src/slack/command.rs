//! `mesa slack`: each subcommand to its module.

use std::process::ExitCode;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    match call.name.as_str() {
        "slack manifest" => crate::slack::manifest::answer(call),
        "slack connect" => crate::slack::connect::connect(call),
        "slack disconnect" => crate::slack::connect::disconnect(call),
        "slack serve" => crate::slack::serve::answer(call),
        // "slack status", the last name cli/commands.rs routes here.
        _ => crate::slack::status::answer(call),
    }
}
