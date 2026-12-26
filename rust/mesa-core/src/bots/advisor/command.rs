//! The `mesa advisor` commands, each answered by its module.

use std::process::ExitCode;

use crate::bots::advisor::log;
use crate::bots::advisor::questions::{answer, ask, correct};
use crate::bots::advisor::review::verdict;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    match call.name.as_str() {
        "advisor ask" => ask::ask(call),
        "advisor plan" => ask::plan(call),
        "advisor answer" => answer::answer(call),
        "advisor go" => answer::go(call),
        "advisor correct" => correct::correct(call),
        "advisor check" => verdict::check(call),
        "advisor record" => verdict::record(call),
        _ => log::list(call),
    }
}
