//! `mesa machines create <cloud>` (ADR-0058): a sign-in, what to choose from, and after a yes one part after the
//! other. With `--json` a run does one part and says what comes next, so whoever asks shows each as it goes, and
//! a run that was cut off is gone on with by the same command.

use std::process::ExitCode;

use serde_json::json;

use super::made::{At, Made};
use super::now::{self, Now};
use super::reach;
use super::refused::Refused;
use super::stand::Stand;
use super::{Cloud, USER, find};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::decisions::guardrail::gate::confirm;
use crate::machines::command::{company, note, noticed, warning};
use crate::machines::connect;
use crate::machines::own::address::Address;
use crate::machines::own::key;
use crate::machines::store::{self, Machine, Way};

/// What the person gave with this run.
struct Given {
    name: Option<String>,
    /// They pressed Create, or said yes.
    yes: bool,
    /// A yes to a rule of others that reaches SSH there.
    open: bool,
    /// The fingerprint they said yes to.
    trust: Option<String>,
}

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::context::person_only("Creating a machine")?;
    let cloud = find(call.arg("cloud"))?;
    let flag = |name: &str| call.values.given(name);
    let words = cloud.words();
    if let Some(none) = words.without.iter().find(|name| flag(name)) {
        return Err(Failure::usage(format!(
            "--{none} says nothing at {}",
            words.short
        )));
    }
    let mut given = Given {
        name: call.values.value("name").map(str::to_owned),
        yes: flag("yes"),
        open: flag("open-network"),
        trust: call.values.value("trust").map(str::to_owned),
    };
    if flag("sign-in")
        && let Err(refused) = cloud.sign_in()
    {
        return Ok(said(call, &Stand::refused("sign-in", refused, json!({}))));
    }
    if call.json {
        return Ok(said(call, &step(call, cloud, &given)?));
    }
    let short = cloud.words().short;
    loop {
        let stand = step(call, cloud, &given)?;
        if stand.why.is_some() || stand.at == "done" {
            return Ok(said(call, &stand));
        }
        eprintln!("{}", stand.message);
        let asks = stand.more["needs"].as_str();
        let question = match (stand.at, asks) {
            ("sign-in", _) => format!("Sign in to {short} in your browser?"),
            ("choose", _) => match &given.name {
                None => return Err(choices(cloud, &stand)),
                Some(name) => {
                    let project = call.values.value("project").map_or(String::new(), |project| {
                        format!(" In {project} Mesa turns on Compute Engine and Identity-Aware Proxy, and adds a network of its own.")
                    });
                    format!(
                        "Create {name} at {short}, and install Mesa on it?{project} It costs money until you delete it."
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
                if let Err(refused) = cloud.sign_in() {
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
fn choices(cloud: &dyn Cloud, stand: &Stand) -> Failure {
    let rows = |key: &str, id: &str| {
        let all = stand.more[key].as_array().into_iter().flatten();
        let all = all.map(|row| {
            let text = |key: &str| row[key].as_str().unwrap_or_default().to_owned();
            format!("  {}  {}", text(id), text("name"))
        });
        all.collect::<Vec<_>>().join("\n")
    };
    let mut text = format!(
        "give it a name: mesa machines create {} --name <name> [--place <place>]\nPlaces:\n{}",
        cloud.words().id,
        rows("places", "zone"),
    );
    for (key, title) in [
        ("billing", "Who can pay, with --billing"),
        ("projects", "Projects you have, a new one without --project"),
    ] {
        let rows = rows(key, "id");
        if !rows.is_empty() {
            text.push_str(&format!("\n{title}:\n{rows}"));
        }
    }
    Failure::usage(text)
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

fn step(call: &Call, cloud: &'static dyn Cloud, given: &Given) -> Result<Stand, Failure> {
    if let Some(name) = given.name.as_deref().filter(|_| given.yes) {
        now::over(name);
    }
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
            begin(call, cloud, given, &known)
        } else {
            Ok(cloud.look(&known))
        };
    };
    let making = machine
        .made
        .clone()
        .filter(|made| made.cloud == cloud.words().id)
        .and_then(|made| made.at.map(|at| (made, at)));
    let Some((made, at)) = making else {
        // The window that was closed finished it meanwhile.
        let its = machine.made.as_ref().map(|made| made.cloud);
        if call.values.given("go-on") && its == Some(cloud.words().id) {
            return Ok(done(&machine.name));
        }
        return Err(Failure::usage(format!(
            "there is a machine {} already",
            machine.name
        )));
    };
    match given.yes {
        true => go_on(call, given, machine, made, at),
        false => Ok(Stand::part(&machine.name, at, cloud.words())),
    }
}

/// What the person chose, checked and written down as the machine that will be made. The cloud is only read here.
fn begin(
    call: &Call,
    cloud: &'static dyn Cloud,
    given: &Given,
    known: &[Machine],
) -> Result<Stand, Failure> {
    let name = given.name.as_deref();
    let name = name.ok_or_else(|| Failure::usage("give it a name with --name"))?;
    let letters = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    let starts = name.starts_with(|c: char| c.is_ascii_lowercase());
    if !starts || name.len() > 40 || name.ends_with('-') || !name.bytes().all(letters) {
        return Err(Failure::usage(
            "A name has up to 40 small letters, digits and dashes, starts with a letter and does not end with a dash.",
        ));
    }
    let place = match cloud.place(call, known)? {
        Ok(place) => place,
        Err(mut stand) => {
            // A way to pay that is missing now keeps the choices on the page.
            if stand.why.is_some() {
                stand.at = "choose";
                stand.more = json!({"name": name});
            }
            return Ok(stand);
        }
    };
    let host = format!("{name}.{}", place.project.replace(':', "."));
    let address = Address::read(&format!("{USER}@{host}"));
    let address = address.ok_or_else(|| Failure::usage("--project takes the id of a project"))?;
    let mut machine = Machine::checked(name, Way::Own(address), "default")?;
    machine.made = Some(Made::new(cloud.words().id, place)?);
    store::add(&machine)?;
    Ok(Stand::part(name, At::Network, cloud.words()))
}

/// Does the part `at`, and says what comes next.
fn go_on(
    call: &Call,
    given: &Given,
    machine: &Machine,
    mut made: Made,
    at: At,
) -> Result<Stand, Failure> {
    let name = machine.name.as_str();
    let _now = Now::of(name);
    now::says(
        name,
        match at {
            At::Network => "Making its network, closed to all but you",
            At::Create => "Making the machine",
            At::Connect => "Waiting for the machine to start",
            At::Install => "Installing Mesa and what it needs",
        },
    );
    Ok(match part(call, given, machine, &mut made, at) {
        Ok(stand) => stand,
        Err(mut refused) => {
            let (id, words) = exists(name, &made, at);
            refused.message = format!("{} {words}", refused.message);
            Stand::refused(at.id(), refused, json!({"name": name, "machine": id}))
        }
    })
}

fn part(
    call: &Call,
    given: &Given,
    machine: &Machine,
    made: &mut Made,
    at: At,
) -> Result<Stand, Refused> {
    let name = machine.name.as_str();
    let cloud = made.cloud();
    let words = cloud.words();
    let Way::Own(address) = &machine.way else {
        return Err(Refused::unread(words.short));
    };
    let next = match at {
        At::Network => {
            let others = cloud.close(name, made)?;
            made.open |= given.open;
            if !others.is_empty() && !made.open {
                let message = format!(
                    "A rule of your organization at {} lets others reach SSH on this machine too: {}. Mesa cannot change it. They would still need a key, and only Mesa has one.",
                    words.short,
                    others.join("; ")
                );
                let more = json!({"name": name, "needs": "open", "rules": others});
                return Ok(Stand::new(at.id(), message, more));
            }
            Some(At::Create)
        }
        At::Create => {
            if !key::is_there(address)? {
                // The machine's own key is known once it runs.
                key::make(address, "")?;
            }
            cloud.make(name, address, made)?;
            store::keep_made(name, made)?;
            note(call, "machine.created", machine);
            Some(At::Connect)
        }
        At::Connect => {
            let asks = reach::arrive(&store::find(name)?, address, made, given.trust.as_deref())?;
            if let Some(fingerprint) = asks {
                let message = format!(
                    "{} does not say which key this machine answers with, so compare it yourself if you can. This one answered:",
                    words.short
                );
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
        Some(next) => Stand::part(name, next, words),
        None => done(name),
    })
}

fn done(name: &str) -> Stand {
    let message = format!("{name} is connected: mesa --machine {name} runs a command there");
    Stand::new("done", message, json!({"name": name}))
}

/// Whether something that costs is there after the part `at` was refused.
fn exists(name: &str, made: &Made, at: At) -> (&'static str, &'static str) {
    const NONE: (&str, &str) = ("none", "No machine was made, and nothing costs money.");
    const THERE: (&str, &str) = (
        "there",
        "The machine is there, and costs money until you delete it.",
    );
    const PART: (&str, &str) = (
        "there",
        "At least a part of it is there, and costs money until you delete it.",
    );
    match at {
        At::Network => NONE,
        At::Connect | At::Install => THERE,
        At::Create => match made.cloud().costs(name, made) {
            Ok(false) => NONE,
            Ok(true) => PART,
            Err(_) => (
                "unknown",
                "Mesa cannot read whether a machine is there now, so it may cost money.",
            ),
        },
    }
}
