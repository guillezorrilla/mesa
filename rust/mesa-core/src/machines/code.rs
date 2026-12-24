//! `mesa machines code`: the hosts a machine's projects have their code at, asked of it and signed in to
//! from here (ADR-0056). What this Mac adds is only shown: the name and email its git has, and which host
//! a name of its own SSH config stands for.

use std::process::ExitCode;

use serde_json::json;

use super::link;
use super::store::{self, Machine};
use crate::agents::sign_in::talk::Why;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::code::command::named;
use crate::code::words;
use crate::git::remote::{one_name, ssh_host};

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let machine = store::find(call.arg("name"))?;
    let flag = |name: &str| call.values.value(name);
    let (into, out) = (flag("sign-in"), flag("sign-out"));
    let commits = [flag("commit-name"), flag("commit-email")];
    let asked = [
        into.is_some(),
        out.is_some(),
        commits.iter().any(Option::is_some),
    ];
    match asked.iter().filter(|one| **one).count() {
        0 => return state(call, &machine),
        1 => crate::profile::context::person_only("Connecting a machine to a code host")?,
        _ => {
            return Err(Failure::usage(
                "one at a time: --sign-in, --sign-out, or --commit-name with --commit-email",
            ));
        }
    }
    if let Some(host) = into {
        return sign_in(call, &machine, host);
    }
    let (data, text) = if let Some(host) = out {
        let host = named(host)?;
        let data = link::data(&machine, &["code", "sign-out", host.id])?;
        let text = format!(
            "{} is signed out of {}. What it was allowed is taken back at {}",
            machine.name, host.name, host.manage
        );
        (data, text)
    } else {
        let [name, email] = commits;
        let name = name.map(|name| format!("--name={name}"));
        let email = email.map(|email| format!("--email={email}"));
        let given = name.iter().chain(&email).map(String::as_str);
        let args: Vec<&str> = ["code", "identity"].into_iter().chain(given).collect();
        (
            link::data(&machine, &args)?,
            format!("Set for the commits made on {}.", machine.name),
        )
    };
    Ok(say_data(call.json, &data, &text))
}

fn sign_in(call: &Call, machine: &Machine, host: &str) -> Result<ExitCode, Failure> {
    let host = named(host)?;
    let mut command = vec!["code", "sign-in", host.id];
    if call.values.given("agree") {
        command.push("--agree");
    }
    let mut ways = vec![&host.login];
    ways.extend(host.token.as_ref().map(|(way, _)| way));
    let end = super::sign_in::followed(call, machine, &command, &ways)?;
    match end {
        Err(Why::Terms) if !call.json => eprintln!("{}", host.terms.join("\n")),
        Err(_) if !call.json => {
            super::sign_in::by_hand(machine, &host.login);
            eprintln!("Then run this again, which does the rest.");
        }
        _ => {}
    }
    Ok(ExitCode::from(u8::from(end.is_err())))
}

fn state(call: &Call, machine: &Machine) -> Result<ExitCode, Failure> {
    let also = call.values.value("also").map(|url| format!("--also={url}"));
    let args: Vec<&str> = ["code"].into_iter().chain(also.as_deref()).collect();
    let mut state = link::data(machine, &args)?;
    for host in state["hosts"].as_array_mut().into_iter().flatten() {
        if let Ok(known) = named(host["id"].as_str().unwrap_or_default()) {
            // This Mac's own words, not the machine's: a person clicks and runs these.
            host["terms"] = json!(known.terms);
            host["manage"] = json!(known.manage);
            host["command"] = json!(known.login.command_there());
        }
        for project in host["projects"].as_array_mut().into_iter().flatten() {
            if project["why"] == "alias" {
                project["aliasOf"] = json!(project["alias"].as_str().and_then(here));
            }
        }
    }
    state["machine"] = json!(machine.name);
    state["terminal"] = json!(machine.terminal_by_hand());
    state["identityHere"] = crate::code::identity::read();
    let text = link::plain(&words::lines(&state));
    Ok(say_data(call.json, &state, &text))
}

/// The host `alias`, a name the machine gave, is for on this Mac.
fn here(alias: &str) -> Option<String> {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"._-".contains(&b);
    let ok = alias.len() <= 200 && !alias.starts_with('-') && alias.bytes().all(plain);
    let real = ssh_host(ok.then_some(alias)?)?;
    (real != alias).then(|| one_name(&real).to_owned())
}
