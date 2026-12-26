//! The live review session that calls, the only one that may publish its drafts or give a verdict.

use std::path::Path;

use serde_json::{Map, Value};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// `prTarget` with its refusal said.
pub(crate) fn target(call: &Call) -> Result<(String, f64), Failure> {
    crate::prs::reach::target(call).unwrap_or_else(|| {
        Err(Failure::new(
            "usage",
            "pass the project: <project> <number>",
        ))
    })
}

/// `reviewCaller`: the calling session's record when it is a live review of this PR in this
/// project (and, with `mode`, started that way); refused with `why` otherwise.
pub(crate) fn review_caller(
    call: &Call,
    project: &str,
    number: f64,
    mode: Option<&str>,
    why: &str,
) -> Result<Map<String, Value>, Failure> {
    let refused = || Failure::new("usage", why);
    let dir = crate::profile::context::path_of(call, "sessions");
    let profile = crate::profile::context::name(call).ok_or_else(refused)?;
    let (session, _) =
        crate::sessions::record::store::caller(&profile, Path::new(&dir)).ok_or_else(refused)?;
    let caller = session.ok_or_else(refused)?;
    let review = caller.get("review").cloned().unwrap_or(Value::Null);
    let over = crate::sessions::start::open::is_over(&caller);
    if over
        || caller.get("project").and_then(Value::as_str) != Some(project)
        || review["pr"].as_f64() != Some(number)
        || mode.is_some_and(|m| review["mode"] != m)
    {
        return Err(refused());
    }
    Ok(caller)
}
