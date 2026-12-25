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
        "code use" => use_account(call),
        "code gh" => Ok(super::github::typed::run(call.rest("words"))),
        "code credential" => {
            super::credential::answer(call.arg("operation"));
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
    let aliases = call.values.values("alias");
    let aliases: Option<Vec<_>> = aliases.into_iter().map(alias).collect();
    let aliases = aliases.ok_or_else(|| {
        Failure::usage(
            "--alias is a name of an SSH config and the host it leads to: work=github.com",
        )
    })?;
    let state = super::state::read(call, call.values.value("also"), &aliases)?;
    Ok(say_data(call.json, &state, &super::words::lines(&state)))
}

/// `work=github.com`, for a host with a sign-in.
fn alias(given: &str) -> Option<(String, String)> {
    let (alias, host) = given.split_once('=')?;
    let known = crate::git::remote::is_alias(alias) && super::hosts::of(host).is_some();
    known.then(|| (alias.to_owned(), host.to_owned()))
}

/// The flag a call has for the extra of `host`; one of another host is refused.
pub fn more(call: &Call, host: &Host) -> Result<Option<&'static str>, Failure> {
    let flags = [("--another", "github"), ("--atlassian", "bitbucket")];
    let Some((flag, of)) = flags
        .into_iter()
        .find(|(flag, _)| call.values.given(&flag[2..]))
    else {
        return Ok(None);
    };
    let its = (host.id == of).then_some(Some(flag));
    its.ok_or_else(|| Failure::usage(format!("{flag} is for {of}")))
}

fn sign_in(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Signing in")?;
    on_a_machine()?;
    let host = named(call.arg("host"))?;
    let more = more(call, host)?.is_some();
    let talk = Talk::new(call.json);
    let done = super::sign_in::sign_in(call, host, call.values.given("agree"), more, &talk);
    talk.say(&Said::End(done));
    Ok(ExitCode::from(u8::from(done.is_err())))
}

fn sign_out(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Signing out")?;
    on_a_machine()?;
    let host = named(call.arg("host"))?;
    let account = call.values.value("account");
    match account {
        Some(_) if host.token.is_some() => {
            return Err(Failure::usage(format!(
                "{} has one account here",
                host.name
            )));
        }
        Some(account) => super::sign_in::sign_out_of(host, account)?,
        None => super::sign_in::sign_out(host)?,
    }
    let text = signed_out(host, account);
    let data = json!({"host": host.id, "manage": host.manage});
    Ok(say_data(call.json, &data, &text))
}

/// What a sign-out of `host`, or of one account there, says.
pub fn signed_out(host: &Host, account: Option<&str>) -> String {
    let of = account.map_or_else(
        || host.name.to_owned(),
        |account| format!("{account} at {}", host.name),
    );
    format!(
        "Signed out of {of}. What it was allowed is taken back at {}",
        host.manage
    )
}

fn use_account(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Choosing an account")?;
    on_a_machine()?;
    let data = super::github::choice::choose(call, call.arg("project"), call.arg("account"))?;
    let text = format!(
        "{} uses {} now.",
        call.arg("project"),
        data["account"].as_str().unwrap_or_default()
    );
    Ok(say_data(call.json, &data, &text))
}

fn identity(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Setting the name on commits")?;
    on_a_machine()?;
    super::identity::set(call.values.value("name"), call.values.value("email"))?;
    let now = super::identity::read();
    Ok(say_data(call.json, &now, "Set for the commits made here."))
}
