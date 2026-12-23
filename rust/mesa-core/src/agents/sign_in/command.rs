//! `mesa agents accounts` and `mesa agents sign-in`.

use std::process::ExitCode;

use serde_json::json;

use super::talk::{Said, Talk};
use super::ways::{WAYS, way};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

pub fn accounts(call: &Call) -> ExitCode {
    let all = super::accounts::all();
    let lines: Vec<String> = all
        .iter()
        .map(|one| {
            let state = match (one["installed"] == true, one["signedIn"].as_bool()) {
                (false, _) => "not installed",
                (true, Some(true)) => "signed in",
                (true, Some(false)) => "not signed in",
                (true, None) => "installed; it does not say whether it is signed in",
            };
            format!("{}  {state}", one["name"].as_str().unwrap_or_default())
        })
        .collect();
    say_data(call.json, &json!(all), &lines.join("\n"))
}

/// Refuses a session: a sign-in is the person's.
pub fn person_only() -> Result<(), Failure> {
    match crate::profile::context::window_id() {
        Some(_) => Err(Failure::usage(
            "signing in is for a person: run it outside a Mesa session",
        )),
        None => Ok(()),
    }
}

/// The agent a call names.
pub fn named(agent: &str) -> Result<&'static super::ways::Way, Failure> {
    way(agent).ok_or_else(|| {
        let known: Vec<&str> = WAYS.iter().map(|way| way.agent).collect();
        Failure::usage(format!("no agent {agent}: {}", known.join(", ")))
    })
}

pub fn sign_in(call: &Call) -> ExitCode {
    let checked = person_only()
        .and_then(|()| named(call.arg("agent")))
        .and_then(|way| match crate::shared::system::linux() {
            true => Ok(way),
            false => Err(Failure::usage(format!(
                "this is for a Linux machine: on a Mac, run {}",
                way.command()
            ))),
        });
    let way = match checked {
        Ok(way) => way,
        Err(failure) => return failure.answer(call.json),
    };
    let talk = Talk::new(call.json);
    let done = super::run::sign_in(way, &talk);
    if done.is_ok() {
        hooks();
    }
    talk.say(&Said::End(done));
    ExitCode::from(u8::from(done.is_err()))
}

/// Mesa's hooks for the agent that is there now, which tell Mesa what its sessions do.
fn hooks() {
    // One that cannot be added is a line of `mesa doctor`, and no reason to sign in again.
    if let Some(exe) = crate::shared::self_path::exe() {
        let _ = crate::shared::process::run(&exe.to_string_lossy(), &["hooks", "install"], 30);
    }
}
