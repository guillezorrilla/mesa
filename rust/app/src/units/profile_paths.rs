//! Glue from the front door to `profile-paths`: a session command given an id no session record
//! has. Each command here reads the record first (`store.get`, or `store.find` for read and
//! unread) and does nothing before it that shows, so the answer is core's `not_found`; an id
//! whose record file exists, and every other call, goes to the original.

use std::path::Path;
use std::process::ExitCode;

use clap::ArgMatches;
use profile_paths::port;
use serde_json::json;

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

/// `SESSION_ID_PATTERN` in core's sessions/record/id.ts: an 8-character Mesa session id.
fn is_session_id(id: &str) -> bool {
    id.len() == 8
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

/// `isForeignId` in core's sessions/record/record.ts: a foreign session's board row.
fn is_foreign_id(id: &str) -> bool {
    id.starts_with("ext-")
}

/// Whether `MESA_SESSION_ID` names a window's session (windowId in sessions/window/caller.ts).
fn in_mesa_window() -> bool {
    std::env::var_os("MESA_SESSION_ID").is_some_and(|id| !id.is_empty())
}

/// The profile's `sessions/` folder, as `createContext` finds it: `--profile`, else MESA_PROFILE,
/// else `default`, under HOME (node's `homedir()`; an unset or empty HOME goes to the original).
fn sessions_dir(call: &Call) -> Option<String> {
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let env = match std::env::var_os("MESA_PROFILE") {
        None => json!({}),
        Some(name) => json!({ "MESA_PROFILE": name.into_string().ok()? }),
    };
    let flag = call.values.value("profile").map(str::to_owned);
    let profile = port::resolve_profile_name(flag, env).ok()?;
    let paths = port::profile_paths(home, profile).ok()?;
    Some(paths.get("sessions")?.as_str()?.to_owned())
}

/// Whether a record file is there to read: then the original reads it (or says why it cannot).
fn has_record(dir: &str, id: &str) -> bool {
    Path::new(dir).join(format!("{id}.json")).exists()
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
            let dir = sessions_dir(call)?;
            if ids
                .iter()
                .any(|id| is_session_id(id) && !is_foreign_id(id) && has_record(&dir, id))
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
            if in_mesa_window() {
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
    let message = if is_foreign_id(id) {
        format!("{id}: session not managed by mesa")
    } else if !is_session_id(id) || !has_record(&sessions_dir(call)?, id) {
        format!("no session {id}")
    } else {
        return None;
    };
    Some(fail(call.json, "not_found", &message))
}
