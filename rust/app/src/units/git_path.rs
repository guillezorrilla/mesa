//! Glue from the front door to `git-path`: the `mesa git` commands, each on a registered project's
//! checkout (git.rs). `git status` of a project's root is answered; a selected worktree
//! (`--checkout`), every other git command and anything git.rs leaves go to the original.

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

fn answer(call: &Call) -> Option<ExitCode> {
    if call.name != "git status" || call.values.given("checkout") {
        return None;
    }
    // ctx.open(): the profile's config loads first.
    let file = crate::profile::path(call, "config")?;
    if crate::config::load(Path::new(&file))?.is_none() {
        return Some(fail(
            call.json,
            "not_found",
            &crate::config::not_found(Path::new(&file)),
        ));
    }
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let checkout = match crate::git::root_checkout(&registry, call.one("project")?)? {
        Ok(checkout) => checkout,
        Err((code, message)) => return Some(fail(call.json, code, &message)),
    };
    let status = crate::git::status(checkout)?;
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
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
