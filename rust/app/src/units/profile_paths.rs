//! Glue from the front door to `profile-paths`: the profile's config and projects (config.rs,
//! projects.rs), and a session command (show, send, stop, fork and the rest) given an id no session
//! record has. Each command here reads the record first (`store.get`, or `store.find` for read and
//! unread) and does nothing before it that shows, so the answer is core's `not_found`; an id
//! whose record file exists, and every other call, goes to the original.

use std::path::Path;
use std::process::ExitCode;

use clap::ArgMatches;

use crate::dispatch::{self, Call, Step};
use crate::output::{fail, say_data, usage_error};
use serde_json::Value;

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
        "config" => {
            // Printed as YAML (the `yaml` package's stringify) only by the original.
            match loaded(call)? {
                Err(code) => Some(code),
                Ok(config) if json => Some(say_data(json, &crate::config::redacted(config), "")),
                Ok(_) => None,
            }
        }
        "projects" => {
            let config = match loaded(call)? {
                Ok(config) => config,
                Err(code) => return Some(code),
            };
            let sort = call.values.value("sort").map(str::to_owned);
            let sort = sort.unwrap_or_else(|| {
                config["projects"]["sort"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned()
            });
            let file = crate::profile::path(call, "registry")?;
            let rows =
                crate::projects::rows(&crate::projects::registry(Path::new(&file))?, &config)?;
            const SORTS: [&str; 5] = [
                "name",
                "recent",
                "last-session",
                "active-sessions",
                "most-visited",
            ];
            if !SORTS.contains(&sort.as_str()) {
                return Some(usage_error(
                    json,
                    &format!("--sort must be {}", SORTS.join(", ")),
                ));
            }
            let rows = if sort == "name" {
                crate::projects::by_name(rows)?
            } else {
                return None;
            };
            let text = if rows.is_empty() {
                "no projects registered; run mesa register <path>".to_owned()
            } else {
                let cells: Vec<Vec<String>> = rows
                    .iter()
                    .map(|p| {
                        let cell = |v: &Value| {
                            v.as_str().map_or_else(
                                || {
                                    if v.is_null() {
                                        String::new()
                                    } else {
                                        v.to_string()
                                    }
                                },
                                str::to_owned,
                            )
                        };
                        let missing = if p["exists"] == true { "" } else { "(missing)" };
                        vec![
                            cell(&p["name"]),
                            cell(&p["path"]),
                            cell(&p["agent"]),
                            cell(&p["priority"]),
                            missing.to_owned(),
                        ]
                    })
                    .collect();
                let refs: Vec<Vec<&str>> = cells
                    .iter()
                    .map(|r| r.iter().map(String::as_str).collect())
                    .collect();
                crate::columns::columns(&refs).join("\n")
            };
            Some(say_data(json, &Value::Array(rows), &text))
        }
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
        // Each reads the session's record first (`store.get`) and nothing before it shows.
        "files link"
        | "force-start"
        | "image preview"
        | "image send"
        | "panel"
        | "prompt"
        | "review changes"
        | "review notes"
        | "review notes clear"
        | "review notes edit"
        | "review notes remove"
        | "review notes resolve"
        | "review notes send"
        | "review responses"
        | "sessions config"
        | "sessions controls"
        | "sessions mode"
        | "sessions model"
        | "vault capture"
        | "browser annotate-preview"
        | "browser annotate-send"
        | "browser select" => lookup(call, call.one("session")?),
        "merge" => lookup(call, call.one("child")?),
        // openDeps() runs ctx.open() first: the config loads before the record is read.
        "fork" | "handoff" | "swap" | "wake" => match loaded(call)? {
            Err(code) => Some(code),
            Ok(_) => lookup(call, call.one("session")?),
        },
        "rm" | "stop" => {
            let expect = call.values.value("expect").is_some_and(|v| !v.is_empty());
            let descendants = call.values.given("descendants");
            if expect && !descendants {
                return Some(usage_error(json, "--expect requires --descendants"));
            }
            if descendants && !expect {
                return Some(usage_error(
                    json,
                    "--descendants requires --expect with the confirmed IDs",
                ));
            }
            if descendants {
                return None;
            }
            lookup(call, call.one("session")?)
        }
        // --tail is read first, and a source with a colon is a log source, not a session.
        "logs" if !call.values.given("tail") => {
            let source = call.one("source")?;
            if source.contains(':') {
                return None;
            }
            lookup(call, source)
        }
        // --via is checked first; --text reads the config and checks the text before the record.
        "answer" if !call.values.given("text") => match call.values.value("via") {
            Some(via) if !["cli", "app", "phone"].contains(&via) => {
                Some(usage_error(json, "--via must be one of cli, app, phone"))
            }
            _ => lookup(call, call.one("session")?),
        },
        "send" if !call.values.given("from") => lookup(call, call.one("session")?),
        // ctx.open(), then findProject: the first thing each does with the name.
        "unregister" => opened_project(call, call.one("name")?),
        "tickets follow" | "tickets unfollow" | "worktrees rerun" => {
            opened_project(call, call.one("project")?)
        }
        "tickets tracker" if call.one("provider").is_none() => {
            opened_project(call, call.one("project")?)
        }
        "check" if !call.values.given("checkout") && !call.values.given("timeout") => {
            opened_project(call, call.one("project")?)
        }
        "import list" | "import status" | "instructions list" => {
            opened_project(call, call.values.value("project")?)
        }
        "import refresh" if call.rest("ids").is_empty() => {
            opened_project(call, call.values.value("project")?)
        }
        // logs reads the registry without opening the profile.
        "logs sources" | "logs files" | "logs modules" => {
            unknown_project(call, call.one("project")?)
        }
        _ => None,
    }
}

/// The profile's config (`ctx.open()`), or core's not_found as the answer when it has none.
fn loaded(call: &Call) -> Option<Result<Value, ExitCode>> {
    let file = crate::profile::path(call, "config")?;
    let file = Path::new(&file);
    Some(match crate::config::load(file)? {
        Some(config) => Ok(config),
        None => Err(fail(
            call.json,
            "not_found",
            &crate::config::not_found(file),
        )),
    })
}

/// `ctx.open()` then `findProject(name)`: the config's or the project's not_found, or `None`.
fn opened_project(call: &Call, name: &str) -> Option<ExitCode> {
    match loaded(call)? {
        Err(code) => Some(code),
        Ok(_) => unknown_project(call, name),
    }
}

/// `findProject(name)` on a registry without it: core's not_found, or `None` when it is there.
fn unknown_project(call: &Call, name: &str) -> Option<ExitCode> {
    let file = crate::profile::path(call, "registry")?;
    let registry = crate::projects::registry(Path::new(&file))?;
    if registry.iter().any(|e| e["name"] == name) {
        return None;
    }
    let message = format!("no project named {name}; see mesa projects");
    Some(fail(call.json, "not_found", &message))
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
