//! `mesa machines create google` (ADR-0058): a sign-in, what to choose from, and after a yes one part after the
//! other. With `--json` a run does one part and says what comes next, so whoever asks shows each as it goes, and
//! a run that was cut off is gone on with by the same command.

use std::process::ExitCode;

use serde_json::json;

use super::begin::begin;
use super::gcloud::{self, Gcloud};
use super::look;
use super::made::{At, Made};
use super::refused::Refused;
use super::stand::Stand;
use super::{network, reach, vm};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::decisions::guardrail::gate::confirm;
use crate::machines::command::{company, note, noticed, warning};
use crate::machines::connect;
use crate::machines::store::{self, Machine, Way};

/// What the person gave with this run.
pub(super) struct Given {
    pub name: Option<String>,
    /// They pressed Create, or said yes.
    yes: bool,
    /// A yes to a rule of others that reaches SSH there.
    open: bool,
    /// The fingerprint they said yes to.
    trust: Option<String>,
}

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Creating a machine")?;
    if call.arg("cloud") != "google" {
        return Err(Failure::usage(
            "Mesa creates machines at google. The app has a guide for the other clouds",
        ));
    }
    let flag = |name: &str| call.values.given(name);
    let mut given = Given {
        name: call.values.value("name").map(str::to_owned),
        yes: flag("yes"),
        open: flag("open-network"),
        trust: call.values.value("trust").map(str::to_owned),
    };
    if flag("sign-in")
        && let Err(refused) = gcloud::sign_in()
    {
        return Ok(said(call, &Stand::refused("sign-in", refused, json!({}))));
    }
    if call.json {
        return Ok(said(call, &step(call, &given)?));
    }
    loop {
        let stand = step(call, &given)?;
        if stand.why.is_some() || stand.at == "done" {
            return Ok(said(call, &stand));
        }
        eprintln!("{}", stand.message);
        let asks = stand.more["needs"].as_str();
        let question = match (stand.at, asks) {
            ("sign-in", _) => "Sign in to Google in your browser?".to_owned(),
            ("choose", _) => match &given.name {
                None => return Err(choices(&stand)),
                Some(name) => {
                    let project = call.values.value("project").map_or(String::new(), |project| {
                        format!(" In {project} Mesa turns on Compute Engine and Identity-Aware Proxy, and adds a network of its own.")
                    });
                    format!(
                        "Create {name} at Google, and install Mesa on it?{project} It costs money until you delete it."
                    )
                }
            },
            (_, Some("open")) => "Go on?".to_owned(),
            (_, Some("yes")) => {
                eprintln!("{}", stand.more["fingerprint"].as_str().unwrap_or_default());
                "Trust it and go on?".to_owned()
            }
            _ if given.yes => continue,
            _ => "Go on with it?".to_owned(),
        };
        if !confirm(&question) {
            return Err(Failure::usage("nothing more was made"));
        }
        match (stand.at, asks) {
            ("sign-in", _) => {
                if let Err(refused) = gcloud::sign_in() {
                    return Ok(said(call, &Stand::refused("sign-in", refused, json!({}))));
                }
            }
            (_, Some("open")) => given.open = true,
            (_, Some("yes")) => {
                given.trust = stand.more["fingerprint"].as_str().map(str::to_owned);
            }
            _ => given.yes = true,
        }
    }
}

/// What a terminal lists of the choices, for the flags of the next run.
fn choices(stand: &Stand) -> Failure {
    let rows = |key: &str, id: &str| {
        let all = stand.more[key].as_array().into_iter().flatten();
        let all = all.map(|row| {
            let text = |key: &str| row[key].as_str().unwrap_or_default().to_owned();
            format!("  {}  {}", text(id), text("name"))
        });
        all.collect::<Vec<_>>().join("\n")
    };
    Failure::usage(format!(
        "give it a name: mesa machines create google --name <name> [--place <place>] [--project <id>] [--billing <id>]\nPlaces:\n{}\nBilling accounts:\n{}\nProjects you have, a new one without --project:\n{}",
        rows("places", "zone"),
        rows("billing", "id"),
        rows("projects", "id"),
    ))
}

fn said(call: &Call, stand: &Stand) -> ExitCode {
    let company = company();
    let mut text = stand.message.clone();
    if let Some((label, url)) = &stand.link {
        text.push_str(&format!("\n{label}: {url}"));
    }
    if let Some(company) = company.as_deref().filter(|_| stand.at == "done") {
        text.push_str(&format!("\n{}", warning(company)));
    }
    let code = say_data(call.json, &noticed(stand.json(), company.as_deref()), &text);
    match stand.why.is_some() && !call.json {
        true => ExitCode::from(1),
        false => code,
    }
}

fn step(call: &Call, given: &Given) -> Result<Stand, Failure> {
    let known = store::list()?;
    let there = given
        .name
        .as_ref()
        .and_then(|name| known.iter().find(|m| m.name == *name));
    let Some(machine) = there else {
        // One that was deleted meanwhile is not made anew, in a place nobody chose.
        if call.values.given("go-on") {
            let name = given.name.as_deref().unwrap_or_default();
            return Err(Failure::usage(format!(
                "{name} is not there to go on with: it was deleted"
            )));
        }
        return if given.yes {
            begin(call, given, &known)
        } else {
            Ok(look::look(&known))
        };
    };
    let making = machine
        .google
        .clone()
        .and_then(|made| made.at.map(|at| (made, at)));
    let Some((made, at)) = making else {
        return Err(Failure::usage(format!(
            "there is a machine {} already",
            machine.name
        )));
    };
    match given.yes {
        true => go_on(call, given, machine, made, at),
        false => Ok(Stand::part(&machine.name, at)),
    }
}

/// Does the part `at`, and says what comes next.
fn go_on(
    call: &Call,
    given: &Given,
    machine: &Machine,
    mut made: Made,
    at: At,
) -> Result<Stand, Failure> {
    let google = Gcloud::of(&made.account);
    let name = machine.name.as_str();
    let done = part(call, given, machine, &google, &mut made, at);
    Ok(match done {
        Ok(stand) => stand,
        Err(mut refused) => {
            let (id, words) = exists(&google, name, &made, at);
            refused.message = format!("{} {words}", refused.message);
            Stand::refused(at.id(), refused, json!({"name": name, "machine": id}))
        }
    })
}

fn part(
    call: &Call,
    given: &Given,
    machine: &Machine,
    google: &Gcloud,
    made: &mut Made,
    at: At,
) -> Result<Stand, Refused> {
    let name = machine.name.as_str();
    let Way::Own(address) = &machine.way else {
        return Err(Refused::unread());
    };
    let next = match at {
        At::Network => {
            let others = network::close(google, name, made)?;
            made.open |= given.open;
            if !others.is_empty() && !made.open {
                let message = format!(
                    "A rule of your organization at Google lets others reach SSH on this machine too: {}. Mesa cannot change it. They would still need a key, and only Mesa has one.",
                    others.join("; ")
                );
                let more = json!({"name": name, "needs": "open", "rules": others});
                return Ok(Stand::new(at.id(), message, more));
            }
            Some(At::Create)
        }
        At::Create => {
            vm::create(google, name, address, made)?;
            note(call, "machine.created", machine);
            Some(At::Connect)
        }
        At::Connect => {
            let asks = reach::arrive(google, machine, address, made, given.trust.as_deref())?;
            if let Some(fingerprint) = asks {
                let message = "Google does not say which key this machine answers with, so compare it yourself if you can. This one answered through Google's gateway:";
                let more = json!({"name": name, "needs": "yes", "fingerprint": fingerprint});
                return Ok(Stand::new(at.id(), message, more));
            }
            Some(At::Install)
        }
        At::Install => {
            if let Some(message) = connect::by_itself(machine)? {
                return Err(Refused::new("install", message));
            }
            None
        }
    };
    made.at = next;
    store::keep_made(name, made)?;
    Ok(match next {
        Some(next) => Stand::part(name, next),
        None => {
            let message =
                format!("{name} is connected: mesa --machine {name} runs a command there");
            Stand::new("done", message, json!({"name": name}))
        }
    })
}

/// Whether something that costs is there after the part `at` was refused.
fn exists(google: &Gcloud, name: &str, made: &Made, at: At) -> (&'static str, &'static str) {
    const NONE: (&str, &str) = ("none", "No machine was made, and nothing costs money.");
    const THERE: (&str, &str) = (
        "there",
        "The machine is there, and costs money until you delete it.",
    );
    match at {
        At::Network => NONE,
        At::Connect | At::Install => THERE,
        At::Create => match vm::find(google, name, made) {
            Ok(found) if found.vm.is_none() && found.disk.is_none() => NONE,
            Ok(_) => THERE,
            Err(_) => (
                "unknown",
                "Mesa cannot read whether a machine is there now, so it may cost money.",
            ),
        },
    }
}
