//! Setting up an own bucket in a few steps (ADR-0041): what each provider needs, one command or a few
//! pages of its own, and the paste that ends it. Settings, the company guide and the CLI all use this.

mod choice;
mod connect;
mod name;
mod paste;
mod places;
mod provider;
mod script;
mod steps;

use std::process::ExitCode;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

pub(super) use provider::Provider;
pub(super) use steps::set_up;

pub(super) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    match call.name.as_str() {
        "share store name" => name::answer(call),
        "share store connect" => connect::answer(call),
        _ => steps::answer(call),
    }
}
