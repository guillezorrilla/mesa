//! `mesa machines`: the machines this Mac knows (store.rs), and a test of one that says which step
//! failed.

use std::process::ExitCode;
use std::time::Instant;

use serde_json::{Value, json};

use super::link::Link;
use super::store::{self, Machine};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let done = match call.name.as_str() {
        "machines" | "machines list" => list(call),
        "machines add" => add(call),
        "machines test" => test(call),
        "machines remove" => remove(call),
        "machines hosts" => Ok(hosts(call)),
        "machines terminal" => terminal(call),
        "machines setup" => super::setup::answer(call),
        "machines sign-in" => super::sign_in::answer(call),
        "machines vault new"
        | "machines vault send"
        | "machines vault sync"
        | "machines vault open" => super::vault::answer(call),
        "machines move"
        | "machines moves"
        | "machines moves undo"
        | "machines moves use"
        | "machines arrive" => crate::profile::moves::machine::command::answer(call),
        _ => return None,
    };
    Some(done.unwrap_or_else(|failure| failure.answer(call.json)))
}

/// The company whose rules hold on this Mac and not on a machine, said wherever a machine is
/// (ADR-0048): a file that cannot be used is still a company's.
pub(crate) fn company() -> Option<String> {
    match crate::profile::managed::current() {
        Ok(None) => None,
        Ok(Some(managed)) => Some(managed.company().to_owned()),
        Err(_) => Some("Your company".to_owned()),
    }
}

/// `data` with the notice, when there is one to give.
pub(crate) fn noticed(mut data: Value, company: Option<&str>) -> Value {
    if let Some(company) = company {
        data["companyRules"] = json!("not_applied");
        data["company"] = json!(company);
    }
    data
}

fn list(call: &Call) -> Result<ExitCode, Failure> {
    let all = store::list()?;
    let company = company();
    let rows: Vec<Value> = all
        .iter()
        .map(|m| {
            let mut row = noticed(m.json(), company.as_deref());
            if let Some(copy) = super::vault::copy_of(&m.name) {
                row["copy"] = copy;
            }
            row
        })
        .collect();
    let mut text: Vec<String> = all
        .iter()
        .map(|m| {
            let rules = match company {
                Some(_) => format!("  {}", super::not_applied(&m.name)),
                None => String::new(),
            };
            format!("{}  ssh {}  profile {}{rules}", m.name, m.alias, m.profile)
        })
        .collect();
    if text.is_empty() {
        text.push("no machines: add one with mesa machines add <alias>".to_owned());
    }
    let data = json!({"machines": rows, "version": crate::cli::table::table().version});
    Ok(say_data(
        call.json,
        &noticed(data, company.as_deref()),
        &text.join("\n"),
    ))
}

fn add(call: &Call) -> Result<ExitCode, Failure> {
    let alias = call.arg("alias");
    let machine = Machine::checked(
        call.values.value("name").unwrap_or(alias),
        alias,
        call.values.value("machine-profile").unwrap_or("default"),
    )?;
    store::add(&machine)?;
    note(call, "machine.added", &machine);
    let company = company();
    let mut text = format!(
        "added {0}: try it with mesa machines test {0}",
        machine.name
    );
    if let Some(company) = &company {
        text.push_str(&format!(
            "\nwarning: {company}'s rules do not apply on this machine. They hold on your Mac only. Sessions on the machine run without its allowed agents, its locked settings, its sign-in and its activity record."
        ));
    }
    Ok(say_data(
        call.json,
        &noticed(machine.json(), company.as_deref()),
        &text,
    ))
}

fn remove(call: &Call) -> Result<ExitCode, Failure> {
    let machine = store::remove(call.arg("name"))?;
    note(call, "machine.removed", &machine);
    let mut text = format!(
        "removed {}: what is on it stays there, and your SSH config is not changed",
        machine.name
    );
    if let Some(copy) = super::vault::copy_of(&machine.name) {
        let folder = copy["folder"].as_str().unwrap_or_default();
        text.push_str(&format!("\nThe copy of its vault stays at {folder}"));
    }
    Ok(say_data(call.json, &machine.json(), &text))
}

pub(crate) fn note(call: &Call, action: &'static str, machine: &Machine) {
    crate::audit::event::note(
        call,
        crate::audit::event::Event {
            action,
            target: Some(&machine.name),
            ..Default::default()
        },
    );
}

/// Which step fails: `ssh`, `host`, `mesa`, `version`, or none.
fn test(call: &Call) -> Result<ExitCode, Failure> {
    let name = call.arg("name");
    let machine = match call.values.given("new") {
        true => Machine::checked(name, name, "default")?,
        false => store::find(name)?,
    };
    let started = Instant::now();
    let here = &crate::cli::table::table().version;
    let mut data = machine.json();
    let (step, message) = match Link::open(&machine) {
        Err(failure) => {
            data["ssh"] = failure
                .details
                .as_ref()
                .map_or(Value::Null, |d| d["ssh"].clone());
            let step = failure
                .details
                .as_ref()
                .map_or(json!("ssh"), |d| d["step"].clone());
            (step, failure.message)
        }
        Ok(link) => {
            data["version"] = json!(link.version);
            if link.version == *here {
                let seconds = started.elapsed().as_secs_f64();
                let message = format!(
                    "{} answered in {seconds:.1} s, with Mesa {here}",
                    machine.name
                );
                (Value::Null, message)
            } else {
                let message = format!(
                    "Versions differ: this Mac has Mesa {here}, {0} has {1}. Update it with mesa --machine {0} update install",
                    machine.name, link.version
                );
                (json!("version"), message)
            }
        }
    };
    data["ok"] = json!(step.is_null());
    data["step"] = step;
    data["message"] = json!(message);
    data["here"] = json!(here);
    let company = company();
    let mut text = message;
    if company.is_some() {
        text.push_str(&format!("\nwarning: {}", super::not_applied(&machine.name)));
    }
    Ok(say_data(
        call.json,
        &noticed(data, company.as_deref()),
        &text,
    ))
}

/// The words run there in this terminal: how the app opens a session's, whose attach argv it has
/// from the connection it keeps.
fn terminal(call: &Call) -> Result<ExitCode, Failure> {
    let words = call.rest("words");
    if words.is_empty() {
        return Err(Failure::usage("give the command to run there after --"));
    }
    let machine = store::find(call.arg("name"))?;
    let argv = super::ssh::terminal(&machine, words);
    Ok(crate::shared::process::become_argv(&argv))
}

/// The names in the SSH config, for the dialog that adds one.
fn hosts(call: &Call) -> ExitCode {
    let hosts = super::hosts::list();
    say_data(call.json, &json!(hosts), &hosts.join("\n"))
}
