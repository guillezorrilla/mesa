//! `mesa machines`: the machines this Mac knows (store.rs), and a test of one that says which step
//! failed.

use std::process::ExitCode;
use std::time::Instant;

use serde_json::{Value, json};

use super::link::Link;
use super::own::{authorized, key};
use super::store::{self, Machine, Way};
use super::vault_copy::Copy;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let done = match call.name.as_str() {
        "machines" | "machines list" => list(call),
        "machines add" => add(call),
        "machines connect" => super::connect::answer(call),
        "machines install" => super::connect::install(call),
        "machines create" => super::cloud::create(call),
        "machines delete" => super::cloud::delete(call),
        "machines let-in" => super::cloud::let_in(call),
        "machines test" => test(call),
        "machines remove" => remove(call),
        "machines hosts" => Ok(hosts(call)),
        "machines terminal" => terminal(call),
        "machines setup" => super::setup::answer(call),
        "machines sign-in" => super::sign_in::answer(call),
        "machines welcome" => super::sign_in::welcome(call),
        "machines code" => super::code::answer(call),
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
            if let Some(copy) = Copy::read(&m.name) {
                row["copy"] = copy.json();
            }
            if let Some(now) = m.made.as_ref().and_then(|_| super::cloud::now(&m.name)) {
                row["cloud"]["now"] = json!(now);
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
            let way = match &m.made {
                Some(made) if made.at.is_some() => {
                    format!(
                        "not finished at {}: mesa machines create {} --name {} --yes",
                        made.cloud().words().short,
                        made.cloud,
                        m.name
                    )
                }
                Some(made) => {
                    let name = made.cloud().words().name;
                    format!("{name}, {} in {}", made.zone, made.project)
                }
                None => format!("ssh {}", m.way.by_hand()),
            };
            format!("{}  {way}  profile {}{rules}", m.name, m.profile)
        })
        .collect();
    if text.is_empty() {
        text.push("no machines: connect one with mesa machines connect <user@address>".to_owned());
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
        Way::Alias(alias.to_owned()),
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
        text.push_str(&format!("\n{}", warning(company)));
    }
    Ok(say_data(
        call.json,
        &noticed(machine.json(), company.as_deref()),
        &text,
    ))
}

/// What a company's person reads when they add a machine.
pub(super) fn warning(company: &str) -> String {
    format!(
        "warning: {company}'s rules do not apply on this machine. They hold on your Mac only. Sessions on the machine run without its allowed agents, its locked settings, its sign-in and its activity record."
    )
}

/// Takes Mesa's key out on the machine; false when it could not.
fn taken_out(machine: &Machine, address: &super::own::address::Address) -> bool {
    let Ok(line) = key::line(address) else {
        return false;
    };
    let line = super::ssh::run("-T", machine, &authorized::take_out(&line));
    crate::shared::process::run_line(&line, 60, b"").is_some_and(|ran| ran.ok)
}

fn remove(call: &Call) -> Result<ExitCode, Failure> {
    let machine = store::find(call.arg("name"))?;
    if machine.made.is_some() {
        crate::profile::context::person_only("Forgetting a machine that costs money")?;
    }
    let mut left = false;
    if let Way::Own(address) = &machine.way {
        // The key of one that Mesa made is the cloud's to give it, and opens nothing without this Mac's half.
        left = machine.made.is_none() && !taken_out(&machine, address);
        key::forget(address)?;
    }
    store::remove(&machine.name)?;
    if let Some(made) = &machine.made {
        super::cloud::sign_out(made)?;
    }
    note(call, "machine.removed", &machine);
    let mut data = machine.json();
    let mut text = format!(
        "removed {}: the machine itself stays, with all that is on it, and your SSH config is not changed",
        machine.name
    );
    if left {
        data["keyLeft"] = json!(true);
        text.push_str("\nMesa's key could not be taken out there. It opens nothing any more, as this Mac has forgotten it. To tidy up, delete the line that ends with \"mesa\" in ~/.ssh/authorized_keys on the machine.");
    }
    if let Some(made) = &machine.made {
        let (label, url) = made.cloud().page(made);
        data["link"] = super::cloud::link_json(label, &url);
        text.push_str(&format!(
            "\nIt goes on costing money until you delete it at {}: {url}",
            made.cloud().words().short
        ));
    }
    if let Some(copy) = Copy::read(&machine.name) {
        let folder = copy.folder.display();
        text.push_str(&format!("\nThe copy of its vault stays at {folder}"));
    }
    Ok(say_data(call.json, &data, &text))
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
    let machine = store::find(call.arg("name"))?;
    let started = Instant::now();
    let here = &crate::cli::table::table().version;
    let mut data = machine.json();
    let (step, message) = match Link::open(&machine) {
        Err(failure) => {
            let detail = |key: &str| failure.details.as_ref().map(|d| d[key].clone());
            data["ssh"] = detail("ssh").unwrap_or(Value::Null);
            let step = detail("step").unwrap_or(json!("ssh"));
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
