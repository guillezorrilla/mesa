//! Glue from the front door to `git-path`: the `mesa git` commands, each on a registered project's
//! checkout (git.rs). `git status`, `git diff`, `git tracking`, `git branches`, `git stashes` and
//! `git graph` (every branch) of a project's root are
//! answered; a selected worktree (`--checkout`), every other git command and anything git.rs
//! leaves go to the original.

use std::path::Path;
use std::process::ExitCode;

use clap::ArgMatches;
use serde_json::Value;

use crate::dispatch::{self, Call, Step};
use crate::output::{fail, say_data};

pub fn run(_command: &str, _matches: &ArgMatches) -> ExitCode {
    let argv: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    match dispatch::argv().and_then(|args| dispatch::prelude(&args)) {
        Some(Step::Answered(code)) => code,
        Some(Step::Run(call)) => answer(&call).unwrap_or_else(|| crate::original::run(&argv)),
        None => crate::original::run(&argv),
    }
}

/// The git commands answered here, of a project's root checkout.
const ANSWERED: [&str; 10] = [
    "git status",
    "git insight",
    "git compare",
    "git fix",
    "git pr-text",
    "git diff",
    "git tracking",
    "git branches",
    "git stashes",
    "git graph",
];

pub(super) fn answer(call: &Call) -> Option<ExitCode> {
    if crate::git_write::ANSWERED.contains(&call.name.as_str()) {
        return crate::git_write::answer(call);
    }
    if call.name == "git push" || call.name == "git pull" {
        return crate::git_sync::answer(call);
    }
    if call.name.starts_with("git stash ") {
        return crate::git_stash::answer(call);
    }
    if call.name == "git discard" {
        return crate::git_discard::answer(call);
    }
    if call.name == "git resolve" {
        return crate::git_resolve::answer(call);
    }
    if call.name == "git pr-text" || call.name == "git message" {
        return crate::git_text::answer(call);
    }
    if !ANSWERED.contains(&call.name.as_str())
        || (call.values.given("branch") && call.name != "git graph")
    {
        return None;
    }
    // ctx.open(): the profile's config loads first.
    if let Err(code) = crate::config::open(call)? {
        return Some(code);
    }
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let project = call.one("project")?;
    let checkout = if call.values.given("checkout") {
        match crate::git::selected_checkout(call, project)? {
            Ok(checkout) => checkout,
            Err(code) => return Some(code),
        }
    } else {
        match crate::git::root_checkout(&registry, project)? {
            Ok(checkout) => checkout,
            Err((code, message)) => return Some(fail(call.json, code, &message)),
        }
    };
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let short = |v: &Value| s(v).chars().take(7).collect::<String>();
    let table = |rows: Vec<Vec<String>>| {
        let refs: Vec<Vec<&str>> = rows
            .iter()
            .map(|r| r.iter().map(String::as_str).collect())
            .collect();
        crate::columns::columns(&refs).join("\n")
    };
    match call.name.as_str() {
        "git insight" => return crate::git_insight::answer(call, project, checkout),
        "git fix" => return crate::hook_fix::answer(call, checkout),
        "git compare" => {
            let (base, head) = (call.one("base")?, call.one("head")?);
            let text = |c: &Value| {
                format!(
                    "{} behind, {} ahead\n{}",
                    c["behind"],
                    c["ahead"],
                    s(&c["patch"])
                )
            };
            return Some(match crate::git::compare(checkout, base, head)? {
                Ok(compared) => say_data(call.json, &compared, &text(&compared)),
                Err(message) => crate::output::usage_error(call.json, &message),
            });
        }
        _ => {}
    }
    if call.name == "git branches" {
        let root = registry.iter().find(|e| e["name"] == project)?["path"]
            .as_str()?
            .to_owned();
        let listed = crate::git::branches(checkout, &root)?;
        let rows: Vec<Vec<String>> = listed["branches"]
            .as_array()?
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
        return Some(say_data(call.json, &listed, &text));
    }
    if call.name == "git tracking" {
        return Some(match crate::git::tracking(checkout)? {
            Err(message) => crate::output::usage_error(call.json, &message),
            Ok(t) => {
                let text = format!(
                    "{} tracks {}/{}",
                    s(&t["branch"]),
                    s(&t["remote"]),
                    s(&t["upstream"])
                );
                say_data(call.json, &t, &text)
            }
        });
    }
    if call.name == "git diff" {
        let path = call.one("path");
        let pathspec = match path.map(|p| git_path::port::literal_path(p.to_owned())) {
            Some(Err(message)) => return Some(crate::output::usage_error(call.json, &message)),
            Some(Ok(spec)) => Some(spec),
            None => None,
        };
        let (staged, full) = (call.values.given("staged"), call.values.given("full"));
        let diff = crate::git::diff(checkout, pathspec.as_deref(), path, staged, full)?;
        let patch = s(&diff["patch"]);
        let text = if patch.is_empty() {
            "no changes".to_owned()
        } else {
            patch
        };
        return Some(say_data(call.json, &diff, &text));
    }
    if call.name == "git graph" {
        let graph = match crate::git::graph(checkout, call.values.value("branch"))? {
            Ok(graph) => graph,
            Err((code, message)) => return Some(fail(call.json, code, &message)),
        };
        let lines: Vec<String> = graph["rows"]
            .as_array()?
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
        return Some(say_data(call.json, &graph, &text));
    }
    if call.name == "git stashes" {
        let listed = crate::git::stashes(checkout)?;
        let rows: Vec<Vec<String>> = listed["stashes"]
            .as_array()?
            .iter()
            .map(|r| vec![s(&r["ref"]), short(&r["oid"]), s(&r["message"])])
            .collect();
        let text = if rows.is_empty() {
            "no stashes".to_owned()
        } else {
            table(rows)
        };
        return Some(say_data(call.json, &listed, &text));
    }
    let status = crate::git::status(checkout)?;
    let rows: Vec<Vec<String>> = status["changes"]
        .as_array()?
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
    lines.extend(crate::columns::columns(&refs));
    Some(say_data(call.json, &status, &lines.join("\n")))
}
