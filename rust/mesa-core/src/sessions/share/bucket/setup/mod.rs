//! Setting up an own bucket in a few steps (ADR-0041): what each provider needs, one command or a few
//! pages of its own, and the paste that ends it. Settings and the CLI both use this.

mod choice;
mod connect;
mod known;
mod name;
mod pages;
mod paste;
mod places;
mod provider;
mod refused;
mod script;
mod steps;

use std::process::ExitCode;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

pub(super) use known::set_up;
pub(super) use provider::Provider;

pub(super) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let flag = |name: &str| call.values.value(name);
    let key_alone = flag("only") == Some("key") && call.name != "share store name";
    crate::sessions::share::company::may_set_up(flag("bucket").filter(|_| key_alone))?;
    match call.name.as_str() {
        "share store name" => name::answer(call),
        "share store connect" => connect::answer(call),
        _ => steps::answer(call),
    }
}
