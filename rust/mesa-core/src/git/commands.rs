//! Glue from the front door to `git-path`: the `mesa git` commands, each on a registered project's
//! checkout (git/command.rs). `git status`, `git tracking`, `git branches`, `git stashes` and
//! `git graph` of a project's root or the checkout `--checkout` selects are answered here; the
//! other git commands by their owners.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::{self, Call, Step};
use crate::cli::output::{Failure, fail, say_data};
use crate::git::command::Look;

pub fn run(_command: &str) -> ExitCode {
    let argv: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    match dispatch::argv().and_then(|args| dispatch::prelude(&args)) {
        Some(Step::Answered(code)) => code,
        Some(Step::Run(call)) => crate::profile::managed::receipt::after(&call, answer(&call))
            .unwrap_or_else(|| crate::cli::unanswered::run(&argv)),
        None => crate::cli::unanswered::run(&argv),
    }
}

pub(crate) fn answer(call: &Call) -> Option<ExitCode> {
    if crate::git::write::ANSWERED.contains(&call.name.as_str()) {
        return crate::git::write::answer(call);
    }
    if crate::git::history::act::ANSWERED.contains(&call.name.as_str()) {
        return crate::git::history::act::answer(call);
    }
    if call.name == "git push"
        && let Err(failure) = crate::bots::advisor::link::guard(call)
    {
        return Some(failure.answer(call.json));
    }
    if call.name == "git push" || call.name == "git pull" {
        return crate::git::sync::answer(call);
    }
    if call.name.starts_with("git stash ") {
        return crate::git::stash::answer(call);
    }
    if call.name == "git discard" {
        return crate::git::discard::answer(call);
    }
    if call.name == "git resolve" {
        return crate::git::resolve::answer(call);
    }
    if call.name == "git pr-text" || call.name == "git message" {
        return crate::git::text::answer(call);
    }
    Some(read(call).unwrap_or_else(|code| code))
}

/// The reading commands (status, insight, compare, fix, diff, tracking, branches, stashes,
/// graph) of the project's root, or of the checkout `--checkout` selects.
fn read(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let broken = |what: &str| Failure::internal(format!("{what} could not be read")).answer(json);
    let project = call.arg("project");
    // ctx.open(), the registry, then resolveCheckout.
    let checkout = crate::git::command::selected_checkout(call, project)
        .ok_or_else(|| broken(&format!("the checkout of {project}")))??;
    let path = checkout["path"].as_str().unwrap_or_default().to_owned();
    let in_checkout = |what: &str| broken(&format!("{what} in {path}"));
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let short = |v: &Value| s(v).chars().take(7).collect::<String>();
    let table = |rows: Vec<Vec<String>>| {
        let refs: Vec<Vec<&str>> = rows
            .iter()
            .map(|r| r.iter().map(String::as_str).collect())
            .collect();
        crate::cli::columns::columns(&refs).join("\n")
    };
    match call.name.as_str() {
        "git insight" => {
            return crate::git::insight::answer(call, project, checkout)
                .ok_or_else(|| in_checkout("the insight"));
        }
        "git fix" => {
            return crate::git::hook_fix::answer(call, checkout)
                .ok_or_else(|| in_checkout("the hooks"));
        }
        "git compare" => {
            let (base, head) = (call.arg("base"), call.arg("head"));
            let text = |c: &Value| {
                format!(
                    "{} behind, {} ahead\n{}",
                    c["behind"],
                    c["ahead"],
                    s(&c["patch"])
                )
            };
            let look = Look {
                paths: call.rest("paths"),
                full: call.values.given("full"),
                ignore_space: call.values.given("ignore-whitespace"),
            };
            let compared = crate::git::command::compare(checkout, base, head, &look)
                .ok_or_else(|| in_checkout(&format!("{base}...{head}")))?;
            return Ok(match compared {
                Ok(compared) => say_data(json, &compared, &text(&compared)),
                Err(message) => crate::cli::output::usage_error(json, &message),
            });
        }
        "git blame" => {
            return crate::git::history::blame::answer(call, checkout).map_err(|f| f.answer(json));
        }
        "git log" => {
            return crate::git::history::log::answer(call, checkout).map_err(|f| f.answer(json));
        }
        "git diff" => {
            return crate::git::diff::answer(call, checkout)
                .ok_or_else(|| in_checkout("the diff"))?
                .map_err(|f| f.answer(json));
        }
        _ => {}
    }
    if call.name == "git branches" {
        let file = crate::profile::context::path_of(call, "registry");
        let registry =
            crate::projects::registry::registry(Path::new(&file)).ok_or_else(|| broken(&file))?;
        let root = registry
            .iter()
            .find(|e| e["name"] == project)
            .map_or(String::new(), |e| s(&e["path"]));
        let mut listed = crate::git::command::branches(checkout, &root)
            .ok_or_else(|| in_checkout("the branches"))?;
        // What a branch's changes are compared with, unless another is picked.
        listed["default"] =
            json!(crate::worktrees::list::default_branch(call, project, &root).flatten());
        listed["ahead"] = json!(crate::git::command::ahead_of(&listed));
        let rows: Vec<Vec<String>> = list(&listed["branches"])
            .iter()
            .map(|b| {
                let mark = if b["current"] == true { "*" } else { " " };
                vec![
                    mark.to_owned(),
                    s(&b["name"]),
                    short(&b["oid"]),
                    s(&b["upstream"]),
                    s(&b["checkedOutAt"]),
                ]
            })
            .collect();
        let text = if rows.is_empty() {
            "no local branches".to_owned()
        } else {
            table(rows)
        };
        return Ok(say_data(json, &listed, &text));
    }
    if call.name == "git tracking" {
        let tracked =
            crate::git::command::tracking(checkout).ok_or_else(|| in_checkout("the upstream"))?;
        return Ok(match tracked {
            Err(message) => crate::cli::output::usage_error(json, &message),
            Ok(t) => {
                let text = format!(
                    "{} tracks {}/{}",
                    s(&t["branch"]),
                    s(&t["remote"]),
                    s(&t["upstream"])
                );
                say_data(json, &t, &text)
            }
        });
    }
    if call.name == "git graph" {
        let of = crate::git::history::log::Of {
            branch: call.values.value("branch"),
            path: call.values.value("path"),
            skip: crate::git::history::log::skip(call).map_err(|f| f.answer(json))?,
        };
        // A review session's checkout stays at its pull request: the app offers no action there.
        let reviewed =
            crate::git::history::act::reviewed(call, checkout["path"].as_str().unwrap_or_default())
                .map_err(|f| f.answer(json))?;
        let graph = crate::git::history::log::graph(checkout, &of)
            .ok_or_else(|| in_checkout("the commit graph"))?;
        let mut graph = graph.map_err(|(code, message)| fail(json, code, &message))?;
        graph["reviewed"] = json!(reviewed);
        let lines: Vec<String> = list(&graph["rows"])
            .iter()
            .map(|r| match r.get("commit") {
                Some(c) => format!(
                    "{}{} {}",
                    s(&r["graph"]),
                    short(&c["oid"]),
                    s(&c["subject"])
                ),
                None => s(&r["graph"]),
            })
            .collect();
        let text = if lines.join("\n").is_empty() {
            "no commits".to_owned()
        } else {
            lines.join("\n")
        };
        return Ok(say_data(json, &graph, &text));
    }
    if call.name == "git stashes" {
        let listed =
            crate::git::command::stashes(checkout).ok_or_else(|| in_checkout("the stashes"))?;
        let rows: Vec<Vec<String>> = list(&listed["stashes"])
            .iter()
            .map(|r| vec![s(&r["ref"]), short(&r["oid"]), s(&r["message"])])
            .collect();
        let text = if rows.is_empty() {
            "no stashes".to_owned()
        } else {
            table(rows)
        };
        return Ok(say_data(json, &listed, &text));
    }
    // "git status".
    let status = crate::git::command::status(checkout).ok_or_else(|| in_checkout("git status"))?;
    let rows: Vec<Vec<String>> = list(&status["changes"])
        .iter()
        .map(|c| {
            let path = match c.get("oldPath") {
                Some(old) => format!("{} -> {}", s(old), s(&c["path"])),
                None => s(&c["path"]),
            };
            vec![format!("{}{}", s(&c["index"]), s(&c["workingTree"])), path]
        })
        .collect();
    let refs: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    let branch = status["branch"].as_str().unwrap_or("(detached)");
    let mut lines = vec![format!("{branch} at {}", s(&status["checkout"]["path"]))];
    lines.extend(crate::cli::columns::columns(&refs));
    Ok(say_data(json, &status, &lines.join("\n")))
}
