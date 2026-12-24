//! `mesa code`, on the machine itself. A Mac runs it with `mesa machines code`.

use std::process::ExitCode;

use serde_json::json;

use super::hosts::{HOSTS, Host, by_id};
use crate::agents::sign_in::talk::{Said, Talk};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let done = match call.name.as_str() {
        "code" => state(call),
        "code sign-in" => sign_in(call),
        "code sign-out" => sign_out(call),
        "code identity" => identity(call),
        "code credential" => {
            super::token::credential(call.arg("operation"));
            Ok(ExitCode::SUCCESS)
        }
        _ => return None,
    };
    Some(done.unwrap_or_else(|failure| failure.answer(call.json)))
}

/// The host a call names.
pub fn named(id: &str) -> Result<&'static Host, Failure> {
    by_id(id).ok_or_else(|| {
        let known: Vec<&str> = HOSTS.iter().map(|host| host.id).collect();
        Failure::usage(format!("no sign-in for {id}: {}", known.join(", ")))
    })
}

/// Only a machine's: a Mac has its own keys and sign-ins, which Mesa leaves alone.
fn on_a_machine() -> Result<(), Failure> {
    crate::shared::system::linux()
        .then_some(())
        .ok_or_else(|| Failure::usage("this is for a Linux machine: see mesa machines code <name>"))
}

fn state(call: &Call) -> Result<ExitCode, Failure> {
    on_a_machine()?;
    let state = super::state::read(call, call.values.value("also"))?;
    Ok(say_data(call.json, &state, &super::words::lines(&state)))
}

fn sign_in(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Signing in")?;
    on_a_machine()?;
    let host = named(call.arg("host"))?;
    let talk = Talk::new(call.json);
    let done = super::sign_in::sign_in(call, host, call.values.given("agree"), &talk);
    talk.say(&Said::End(done));
    Ok(ExitCode::from(u8::from(done.is_err())))
}

fn sign_out(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Signing out")?;
    on_a_machine()?;
    let host = named(call.arg("host"))?;
    super::sign_in::sign_out(host)?;
    let text = format!(
        "Signed out of {}. What it was allowed is taken back at {}",
        host.name, host.manage
    );
    let data = json!({"host": host.id, "manage": host.manage});
    Ok(say_data(call.json, &data, &text))
}

fn identity(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Setting the name on commits")?;
    on_a_machine()?;
    super::identity::set(call.values.value("name"), call.values.value("email"))?;
    let now = super::identity::read();
    Ok(say_data(call.json, &now, "Set for the commits made here."))
}
