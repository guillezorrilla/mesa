//! Glue from the front door to `profile-paths`: a session command given an id no session record
//! has. Each command here reads the record first (`store.get`, or `store.find` for read and
//! unread) and does nothing before it that shows, so the answer is core's `not_found`; an id
//! whose record file exists, and every other call, goes to the original.

use std::process::ExitCode;

use clap::ArgMatches;

use crate::dispatch::{self, Call, Step};
use crate::output::{fail, usage_error};

pub fn run(_command: &str, _matches: &ArgMatches) -> ExitCode {
    let argv: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    match dispatch::argv().and_then(|args| dispatch::prelude(&args)) {
        Some(Step::Answered(code)) => code,
        Some(Step::Run(call)) => answer(&call).unwrap_or_else(|| crate::original::run(&argv)),
        None => crate::original::run(&argv),
    }
}

fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    match call.name.as_str() {
        "show" | "unarchive" | "goal" | "diff" | "interrupt" => lookup(call, call.one("session")?),
        "archive" if call.rest("more").is_empty() => lookup(call, call.one("session")?),
        "read" | "unread" => {
            // markEach: `store.find` on each id, an unknown one refusing them all.
            let ids: Vec<&str> = std::iter::once(call.one("session")?)
                .chain(call.rest("more").iter().map(String::as_str))
                .collect();
            if ids
                .iter()
                .any(|id| crate::profile::has_record(call, id) != Some(false))
            {
                return None;
            }
            Some(fail(
                json,
                "not_found",
                &format!("no session {}", ids.join(", ")),
            ))
        }
        "sessions" => {
            // agentReads() reads the caller's record first, which the original does.
            if crate::profile::window_id().is_some() {
                return None;
            }
            let id = call.one("id");
            let children = call.values.given("children");
            if id.is_none() && !children {
                return None;
            }
            let crew = id.filter(|_| {
                children
                    && !call.values.given("all")
                    && !call.values.given("archived")
                    && !call.values.given("tree")
            });
            let Some(id) = crew else {
                return Some(usage_error(
                    json,
                    "list a crew with mesa sessions <id> --children",
                ));
            };
            lookup(call, id)
        }
        _ => None,
    }
}

/// `store.get(id)` on an id with no record: core's `not_found`, or `None` when a file is there.
fn lookup(call: &Call, id: &str) -> Option<ExitCode> {
    let message = if crate::profile::is_foreign_id(id) {
        format!("{id}: session not managed by mesa")
    } else if !crate::profile::has_record(call, id)? {
        format!("no session {id}")
    } else {
        return None;
    };
    Some(fail(call.json, "not_found", &message))
}
