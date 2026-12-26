//! `mesa machines connect` (ADR-0055): from `user@address`, or a name of the person's SSH config, to a machine
//! with Mesa on it. Each run goes as far as it can and says where it stands; what it needs of the person comes
//! with the next run, so a try again goes on from the step that stopped.

mod enter;
mod install;
mod stand;

use std::io::IsTerminal;
use std::process::ExitCode;

use self::enter::Given;
pub(super) use self::enter::{Asked, known as met};
pub(super) use self::install::{by_itself, run as install};
use self::stand::{Needs, Stand, Stop};
use super::command::{company, note, noticed};
use super::link::Link;
use super::own::address::typed;
use super::own::key;
use super::store::{self, Machine, Way};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::decisions::guardrail::gate::confirm;

pub(super) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Connecting a machine")?;
    let way = typed(call.arg("to"))?;
    let known = store::list()?;
    let there = known.iter().find(|machine| machine.way == way).cloned();
    let machine = match &there {
        Some(machine) => machine.clone(),
        None => {
            let name = match call.values.value("name") {
                Some(name) => name.to_owned(),
                None => {
                    let name = match &way {
                        Way::Alias(alias) => alias,
                        Way::Own(address) => address.name(),
                    };
                    free_name(name, &known)
                }
            };
            let profile = call.values.value("machine-profile").unwrap_or("default");
            Machine::checked(&name, way, profile)?
        }
    };
    let mut given = Given {
        trust: call.values.value("trust").map(str::to_owned),
        password: match call.values.given("password") {
            true => Some(piped()?),
            false => None,
        },
    };
    let mut stored = there.is_some();
    if call.json || !std::io::stdin().is_terminal() {
        let stand = go(call, &machine, &mut stored, &given)?;
        return Ok(said(call, &stand));
    }
    loop {
        let stand = go(call, &machine, &mut stored, &given)?;
        let stop = match &stand.stop {
            None => return Ok(said(call, &stand)),
            Some(stop) => stop,
        };
        eprintln!("{}", stop.message);
        match &stop.needs {
            None => return Ok(ExitCode::from(1)),
            Some(Needs::Yes { fingerprint }) => {
                eprintln!("{fingerprint}");
                if !confirm("Trust it and go on?") {
                    return Err(Failure::usage("nothing was connected"));
                }
                given.trust = Some(fingerprint.clone());
            }
            Some(Needs::Password) => {
                let asked = format!("Your password on {}: ", machine.way);
                let typed = crate::cli::ask_secret::ask(&asked).filter(|typed| !typed.is_empty());
                given.password =
                    Some(typed.ok_or_else(|| Failure::usage("nothing was connected"))?);
            }
            Some(Needs::Install { command }) => {
                eprintln!("{command}");
                if !confirm("Run it there?") {
                    return Err(Failure::usage(format!(
                        "nothing was installed: mesa machines connect {} goes on",
                        machine.way
                    )));
                }
                given.password = None;
                if !install::here(&machine, command)? {
                    return Err(Failure::internal(format!(
                        "the install did not end well: mesa machines connect {} goes on",
                        machine.way
                    )));
                }
            }
        }
    }
}

/// The password's line, piped in: no argument ever holds it.
fn piped() -> Result<String, Failure> {
    let read = crate::cli::piped::read_stdin().unwrap_or_default();
    let text = String::from_utf8_lossy(&read);
    match text.lines().next().filter(|line| !line.is_empty()) {
        Some(line) => Ok(line.to_owned()),
        None => Err(Failure::usage("--password reads the password from stdin")),
    }
}

/// What Mesa calls a machine nobody named, as no other is.
pub(super) fn free_name(name: &str, known: &[Machine]) -> String {
    let taken = |name: &str| known.iter().any(|m| m.name.eq_ignore_ascii_case(name));
    let more = (2..).map(|n| format!("{name}-{n}"));
    let mut names = std::iter::once(name.to_owned()).chain(more);
    names.find(|name| !taken(name)).unwrap_or_default()
}

fn said(call: &Call, stand: &Stand) -> ExitCode {
    let company = company();
    let mut text = stand.words();
    if let Some(company) = company.as_deref().filter(|_| stand.stop.is_none()) {
        text.push_str(&format!("\n{}", super::command::warning(company)));
    }
    let code = say_data(call.json, &noticed(stand.json(), company.as_deref()), &text);
    match stand.stop.is_some() && !call.json {
        true => ExitCode::from(1),
        false => code,
    }
}

/// Puts the machine on the list, once.
fn list(call: &Call, machine: &Machine, stored: &mut bool) -> Result<(), Failure> {
    if !*stored {
        store::add(machine)?;
        note(call, "machine.added", machine);
        *stored = true;
    }
    Ok(())
}

/// Goes on until something stops it. The machine is on the list from when it lets Mesa in, or may have been
/// left a key: what this Mac keeps of it can then be removed.
fn go<'a>(
    call: &Call,
    machine: &'a Machine,
    stored: &mut bool,
    given: &Given,
) -> Result<Stand<'a>, Failure> {
    let stand = |stop| Stand { machine, stop };
    let mut opened = match &machine.way {
        Way::Own(address) if !key::is_there(address)? => None,
        Way::Own(_) => {
            list(call, machine, stored)?;
            Some(Link::open(machine))
        }
        Way::Alias(_) => Some(Link::open(machine)),
    };
    if let Way::Own(address) = &machine.way {
        let denied = |failure: &Failure| {
            let why = failure.details.as_ref().map(|details| &details["why"]);
            why.is_some_and(|why| why == "denied")
        };
        let signs_in = match &opened {
            None => false,
            Some(opened) => !opened.as_ref().is_err_and(denied),
        };
        if !signs_in {
            let stop = enter::enter(machine, address, given)?;
            if key::is_there(address)? {
                list(call, machine, stored)?;
            }
            if let Some(stop) = stop {
                return Ok(stand(Some(stop)));
            }
            opened = Some(Link::open(machine));
        }
    }
    let link = match opened.unwrap_or_else(|| Link::open(machine)) {
        Ok(link) => Some(link),
        Err(failure) if Stop::installs(&failure) => None,
        Err(failure) => return Ok(stand(Some(Stop::of(failure)))),
    };
    list(call, machine, stored)?;
    Ok(stand(install::left(machine, link)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_nobody_gave_is_a_free_one() {
        let known = |name: &str| Machine::checked(name, Way::Alias("x".into()), "default").ok();
        assert_eq!(free_name("my-machine", &[]), "my-machine");
        let two = [known("My-Machine").unwrap(), known("my-machine-2").unwrap()];
        assert_eq!(free_name("my-machine", &two), "my-machine-3");
    }
}
