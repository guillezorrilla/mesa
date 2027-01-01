//! A finding closed as a duplicate of another, which takes over its links and fixes.

use serde_json::Value;

use super::{fix, label, link, position, recheck::open_finding};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// Where the finding `close --of` names is in `tasks`: another open one of the same bot.
pub(super) fn other(tasks: &mut [Value], at: usize, call: &Call) -> Result<Option<usize>, Failure> {
    let Some(of) = call.values.value("of") else {
        return Ok(None);
    };
    if call.values.value("as") != Some("duplicate") {
        return Err(Failure::usage("--of goes with --as duplicate"));
    }
    let into = position(tasks, of)?;
    if into == at || tasks[into]["graph"] != tasks[at]["graph"] {
        return Err(Failure::usage(format!(
            "--of names another finding of the same bot, not {}",
            label(&tasks[into])
        )));
    }
    open_finding(call, &mut tasks[into])?;
    Ok(Some(into))
}

/// What the finding at `at` links to and is fixed by, on the one at `into` too.
pub(super) fn merge(tasks: &mut [Value], at: usize, into: usize) -> Result<(), Failure> {
    let from = tasks[at].clone();
    for of in from["links"].as_array().into_iter().flatten() {
        link(&mut tasks[into], of["url"].as_str().unwrap_or_default())?;
    }
    fix::take_over(&mut tasks[into], &from);
    tasks[at]["duplicateOf"] = tasks[into]["id"].clone();
    Ok(())
}
