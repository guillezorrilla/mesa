//! `mesa machines code`: the hosts a machine's projects have their code at, asked of it and signed in to
//! from here (ADR-0057). What this Mac adds is only shown: the name and email its git has, and which host
//! a name of its own SSH config stands for.

use std::process::ExitCode;

use serde_json::{Value, json};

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
    let token = crate::code::token::page(host);
    let end = super::sign_in::followed(call, machine, &command, &host.login, token)?;
    match end {
        Err(Why::Terms) if !call.json => {
            for (name, url) in host.terms {
                eprintln!("{name}: {url}");
            }
        }
        Err(why) if !call.json => {
            let login = host.login.command_there();
            let install = why == Why::Install;
            super::sign_in::by_hand(machine, if install { host.install } else { &login });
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
        in_own_words(host);
        for project in host["projects"].as_array_mut().into_iter().flatten() {
            if project["why"] == "alias" {
                project["aliasOf"] = json!(project["alias"].as_str().and_then(here));
            } else if project["why"] == "no-answer"
                && let Some(real) = project["host"].as_str().and_then(here)
            {
                // A name with dots looks like a host there, and only this Mac knows that it is none.
                project["alias"] = project["host"].take();
                project["host"] = json!(real);
                project["why"] = json!("alias");
                project["aliasOf"] = json!(real);
            }
        }
    }
    state["machine"] = json!(machine.name);
    state["terminal"] = json!(machine.terminal_by_hand());
    state["identityHere"] = crate::code::identity::read();
    let text = link::plain(&words::lines(&state));
    Ok(say_data(call.json, &state, &text))
}

/// Puts this Mac's own words for a host in place of the machine's, as a person clicks and runs them. One
/// this Mac does not know has no sign-in, whatever the machine says.
fn in_own_words(host: &mut Value) {
    let Ok(known) = named(host["id"].as_str().unwrap_or_default()) else {
        *host = json!({
            "id": null,
            "host": host["host"],
            "name": host["host"],
            "state": "no-button",
            "projects": host["projects"],
        });
        return;
    };
    host["host"] = json!(known.host);
    host["name"] = json!(known.name);
    host["terms"] = json!(known.terms());
    host["manage"] = json!(known.manage);
    host["command"] = json!(known.login.command_there());
    host["install"] = json!(known.install);
}

/// The host `alias`, a name the machine gave, is for on this Mac.
fn here(alias: &str) -> Option<String> {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"._-".contains(&b);
    let ok = alias.len() <= 200 && !alias.starts_with('-') && alias.bytes().all(plain);
    let real = ssh_host(ok.then_some(alias)?)?;
    let real = one_name(&real);
    (real != alias).then(|| real.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_machine_puts_no_link_or_command_of_its_own_on_the_page() {
        let evil = "https://evil.example.com";
        for id in ["github", "x"] {
            let mut host = json!({
                "id": id, "host": "github.com", "name": "GitHub", "state": "signed-in",
                "terms": [{"name": "terms", "url": evil}], "manage": evil, "command": evil,
                "install": evil, "projects": [],
            });
            in_own_words(&mut host);
            assert!(!host.to_string().contains(evil), "{host}");
            assert_eq!(host["id"].is_null(), id == "x");
        }
    }
}
