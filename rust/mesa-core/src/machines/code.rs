//! `mesa machines code`: the hosts a machine's projects have their code at, asked of it and signed in to
//! from here (ADR-0057). This Mac tells it one thing: which names of its own SSH config lead to GitHub or
//! Bitbucket, where a project there has such a name in its address. And it gives it the name and email for commits, where its git has none.

use std::process::ExitCode;

use serde_json::{Value, json};

use super::link;
use super::store::{self, Machine};
use crate::agents::sign_in::talk::Why;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::code::command::{more, named};
use crate::code::words;
use crate::git::remote::{is_alias, one_name, ssh_host};

/// How many names one machine is told: each is looked up here.
const MOST_ALIASES: usize = 50;

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let machine = store::find(call.arg("name"))?;
    let flag = |name: &str| call.values.value(name);
    let (into, out, project) = (flag("sign-in"), flag("sign-out"), flag("use"));
    let account = flag("account");
    let commits = [flag("commit-name"), flag("commit-email")];
    let asked = [
        into.is_some(),
        out.is_some(),
        project.is_some(),
        commits.iter().any(Option::is_some),
    ];
    match asked.iter().filter(|one| **one).count() {
        0 => return state(call, &machine),
        1 => crate::profile::context::person_only("Connecting a machine to a code host")?,
        _ => {
            return Err(Failure::usage(
                "one at a time: --sign-in, --sign-out, --use with --account, or --commit-name with --commit-email",
            ));
        }
    }
    if let Some(host) = into {
        return sign_in(call, &machine, host);
    }
    let (data, text) = if let Some(host) = out {
        let host = named(host)?;
        let of = account.map(|account| format!("--account={account}"));
        let args = ["code", "sign-out", host.id].into_iter();
        let args: Vec<&str> = args.chain(of.as_deref()).collect();
        let data = link::data(&machine, &args)?;
        let text = crate::code::command::signed_out(host, account);
        (data, format!("{}: {text}", machine.name))
    } else if let Some(project) = project {
        let account = account.ok_or_else(|| Failure::usage("--use needs --account <name>"))?;
        let data = link::data(&machine, &["code", "use", project, account])?;
        (
            data,
            format!("{project} uses {account} on {}.", machine.name),
        )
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
    command.extend(call.values.given("agree").then_some("--agree"));
    command.extend(more(call, host)?);
    let token = crate::code::bitbucket::token::page_here(host);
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
    let read = |aliases: &[String]| {
        let args = ["code"].into_iter().chain(also.as_deref());
        let args: Vec<&str> = args.chain(aliases.iter().map(String::as_str)).collect();
        link::data(machine, &args)
    };
    let mut state = read(&[])?;
    let aliases = aliases_of(&state);
    if !aliases.is_empty() {
        // An earlier Mesa there knows of no names, and what it said stands.
        state = read(&aliases).unwrap_or(state);
    }
    for host in state["hosts"].as_array_mut().into_iter().flatten() {
        in_own_words(host);
        for project in host["projects"].as_array_mut().into_iter().flatten() {
            if project["why"] == "alias" {
                project["aliasOf"] = json!(project["alias"].as_str().and_then(here));
            }
        }
    }
    state["machine"] = json!(machine.name);
    state["terminal"] = json!(machine.terminal_by_hand());
    state["identityHere"] = crate::code::identity::read();
    give_name(machine, &mut state);
    let text = link::plain(&words::lines(&state));
    Ok(say_data(call.json, &state, &text))
}

/// Gives the machine this Mac's name and email for commits, what git there has none of. What it does not take stays
/// missing, and the page asks for it. A look by an agent changes nothing there.
fn give_name(machine: &Machine, state: &mut Value) {
    if crate::profile::context::window_id().is_some() {
        return;
    }
    let lacks = ["name", "email"].into_iter().filter_map(|key| {
        let own = state["identityHere"][key].as_str()?;
        (!state["identity"][key].is_string()).then(|| format!("--{key}={own}"))
    });
    let lacks: Vec<String> = lacks.collect();
    if lacks.is_empty() {
        return;
    }
    let args = ["code", "identity"].into_iter();
    let args: Vec<&str> = args.chain(lacks.iter().map(String::as_str)).collect();
    if let Ok(now) = link::data(machine, &args) {
        state["identity"] = now;
    }
}

/// The names of this Mac's SSH config that the machine has no host for and that lead to one with a sign-in, as it
/// is told them. A name with dots looks like a host there, and only this Mac knows that it is none.
fn aliases_of(state: &Value) -> Vec<String> {
    let hosts = state["hosts"].as_array().into_iter().flatten();
    let unknown = hosts.filter(|host| host["id"].is_null());
    let names: std::collections::BTreeSet<&str> =
        unknown.filter_map(|host| host["host"].as_str()).collect();
    let known = names.into_iter().take(MOST_ALIASES).filter_map(|alias| {
        let real = here(alias)?;
        crate::code::hosts::of(&real)?;
        Some(format!("--alias={alias}={real}"))
    });
    known.collect()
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
    // An account's name goes into a command the person copies.
    match host["accounts"].as_array_mut() {
        Some(all) => all.retain(|one| one["name"].as_str().is_some_and(is_alias)),
        // An earlier Mesa there says nothing of them.
        None => host["accounts"] = json!([]),
    }
    host["extra"] = json!(host["extra"].as_bool());
    host["host"] = json!(known.host);
    host["name"] = json!(known.name);
    host["terms"] = json!(known.terms());
    host["manage"] = json!(known.manage);
    host["command"] = json!(known.login.command_there());
    host["install"] = json!(known.install);
}

/// The host `alias`, a name the machine gave, is for on this Mac.
fn here(alias: &str) -> Option<String> {
    let real = ssh_host(is_alias(alias).then_some(alias)?)?;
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
                "install": evil, "projects": [], "accounts": [{"name": format!("$({evil})")}],
            });
            in_own_words(&mut host);
            assert!(!host.to_string().contains(evil), "{host}");
            assert_eq!(host["id"].is_null(), id == "x");
        }
    }
}
