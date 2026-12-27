//! A manual action gets its own worker PID. The caller waits only for the saved claim.

use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitCode, Stdio};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail_with, say_data};

// argv[0] selects the worker entry point without inheriting a worker flag in child sessions.
// Both entry points still check the revision, confirmation and project guardrail.
const PHONE: &str = "mesa-automation-phone";
const CLI: &str = "mesa-automation-cli";

pub(super) fn run(call: &Call) -> ExitCode {
    let program = std::env::args_os().next();
    let via = match program.as_ref().and_then(|s| s.to_str()) {
        Some(PHONE) => "phone",
        Some(CLI) => "cli",
        _ => return launch(call),
    };
    let mut sent = false;
    let result = super::manual::work(call, via, |id| {
        let _ = say_data(true, &json!({"id":id}), "");
        sent = true;
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) if sent => ExitCode::FAILURE,
        Err(failure) => failure.answer(call.json),
    }
}

fn launch(call: &Call) -> ExitCode {
    let missing =
        || Failure::internal("The automation worker did not confirm its start.").answer(call.json);
    let Some(exe) = crate::shared::self_path::exe() else {
        return missing();
    };
    let profile = crate::profile::context::current(call);
    let mut command = Command::new(exe);
    command
        .arg0(if call.flag("via") == "phone" {
            PHONE
        } else {
            CLI
        })
        .args([
            "--profile",
            &profile,
            "--json",
            "automations",
            "run",
            "--revision",
            call.flag("revision"),
        ]);
    if call.values.given("yes") {
        command.arg("--yes");
    }
    let mut worker = match command
        .args(["--", call.arg("name")])
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(worker) => worker,
        Err(error) => return Failure::internal(error.to_string()).answer(call.json),
    };
    let pipe = worker.stdout.take();
    std::thread::spawn(move || worker.wait());
    let Some(pipe) = pipe else {
        return missing();
    };
    let Some(reply) = BufReader::new(pipe)
        .lines()
        .next()
        .and_then(Result::ok)
        .and_then(|line| serde_json::from_str::<Value>(&line).ok())
    else {
        return missing();
    };
    if let Some(id) = reply["data"]["id"].as_str() {
        return say_data(call.json, &reply["data"], &format!("Started run {id}"));
    }
    let error = &reply["error"];
    match (error["code"].as_str(), error["message"].as_str()) {
        (Some(code), Some(message)) => {
            fail_with(call.json, code, message, error.get("details").cloned())
        }
        _ => missing(),
    }
}
