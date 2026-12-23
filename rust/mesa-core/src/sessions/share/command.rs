//! `mesa share`: which command answers, and what is asked before a session is shared at all.

use std::process::ExitCode;

use super::seal::sealing::switched_on;
use super::{file, manage, opening, publish};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

pub fn answer(call: &Call) -> ExitCode {
    let done = match call.name.as_str() {
        "share read" => opening::read::read(call),
        "share show" => opening::files::show(call),
        "share list" => manage::list(call),
        "share link" => manage::link(call),
        "share update" => publish::update(call),
        "share remove" => manage::remove(call),
        name if name.starts_with("share store ") => {
            super::bucket::own::answer(call).map_err(|failure| failure.answer(call.json))
        }
        _ => share(call),
    };
    done.unwrap_or_else(|code| code)
}

fn share(call: &Call) -> Result<ExitCode, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    crate::profile::context::person_only("mesa share").map_err(refuse)?;
    let id = call.arg("session");
    let pinned = switched_on(call, id).map_err(refuse)?;
    match call.values.value("out") {
        Some(out) => file::write(call, id, out),
        None => publish::share(call, pinned.as_deref()),
    }
}
