//! What a person of the company is told: what it set on their Mac, what it can see and what it cannot. It
//! is made from the settings themselves, so it names no more and no less than is there. What the
//! company can see is what a line of the Audit log holds (docs/audit-log.md).

use std::path::Path;

use serde_json::{Value, json};

use super::parts;
use crate::audit::sink;
use crate::cli::dispatch::Call;
use crate::profile::managed::{Managed, rules};

/// Everyone's first profile.
const FIRST: &str = "default";

/// The work the company collects.
pub(super) struct Record {
    pub profiles: Vec<String>,
    /// The ones this Mac has.
    pub here: Vec<String>,
}

/// Whose Mac the words are for.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mac {
    /// This one, with the profiles it has.
    This,
    /// One of the company's people's, new to Mesa, whatever the admin has on theirs.
    New,
}

pub(super) fn record(call: &Call, managed: &Managed, mac: Mac) -> Option<Record> {
    let profiles = sink::profiles(managed)?;
    let root = crate::profile::context::path_of(call, "root");
    let all = Path::new(&root).parent()?.to_path_buf();
    let there = |name: &&String| match mac {
        Mac::This => all.join(name).join("config.yaml").exists(),
        Mac::New => *name == FIRST,
    };
    Some(Record {
        here: profiles.iter().filter(there).cloned().collect(),
        profiles,
    })
}

/// "one", "one and two", "one, two and three".
pub(super) fn listed(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// "the work profile", "the work and design profiles".
pub(super) fn profiles(names: &[&str]) -> String {
    let many = if names.len() > 1 { "s" } else { "" };
    format!("the {} profile{many}", listed(names))
}

pub(super) fn told(managed: &Managed, record: Option<&Record>) -> Value {
    let name = managed.only("org.name").as_str();
    let company = name.unwrap_or("Your company");
    json!({
        "company": company,
        "sets": sets(managed, company),
        "sees": sees(record),
        "hides": [
            "What you ask an agent, and what it answers",
            "What your notes and files say",
        ],
        "record": record.is_some(),
    })
}

fn sets(managed: &Managed, company: &str) -> Vec<String> {
    let mut said = Vec::new();
    if let Some(agents) = managed.only("agents.allowed").as_array() {
        let agents = agents.iter().filter_map(Value::as_str);
        let names: Vec<&str> = agents.map(crate::agents::command::label).collect();
        said.push(match names.is_empty() {
            true => "You can start no agent".to_owned(),
            false => format!("You can start {}", listed(&names)),
        });
    }
    if parts::asks(|key| managed.profile(key)) {
        said.push("Agents ask before they act".into());
    }
    if managed.only("guardrail") == "strict" {
        said.push("Risky commands are checked more strictly".into());
    }
    if managed.only("signIn.required") == true {
        said.push("You sign in with your work account".into());
    }
    if managed.only("sharing.audience") == "company" {
        said.push(format!("Only people at {company} can open what you share"));
    }
    if managed.sets("sharing.bucket") {
        said.push(format!("What you share is kept in {company}'s own storage"));
    }
    if managed.sets("library.invitation") {
        said.push(format!("You get {company}'s shared skills and bots"));
    }
    if managed.sets("broker.url") {
        let phone = managed.only("phone.pairing") != false;
        let (notices, pair) = match phone {
            true => (
                ", so phone notifications do not arrive yet",
                "unpair and pair your phone, and ",
            ),
            false => ("", ""),
        };
        said.push(format!("Mesa uses {company}'s own server{notices}"));
        said.push(format!(
            "If you used Mesa before, {pair}connect your ticket tools again"
        ));
    }
    let off = rules::turned_off_in(managed);
    if !off.is_empty() {
        said.push(format!("Turned off: {}", listed(&off)));
    }
    said
}

fn sees(record: Option<&Record>) -> Vec<String> {
    let Some(record) = record else {
        return Vec::new();
    };
    // The first profile has what a person did before the company asked, so it is said apart.
    let (first, others): (Vec<&str>, Vec<&str>) = record
        .profiles
        .iter()
        .map(String::as_str)
        .partition(|name| *name == FIRST);
    let mut which = Vec::new();
    if !first.is_empty() {
        which.push("Everything in your first profile, also what you did there before".to_owned());
    }
    let before = others
        .iter()
        .any(|name| record.here.iter().any(|here| here == name));
    let names = profiles(&others);
    which.extend(match (others.is_empty(), before) {
        (true, _) => None,
        (_, true) => Some(format!(
            "Your work in {names}, also what you did there before"
        )),
        _ if first.is_empty() => Some(format!("Only your work in {names}")),
        _ => Some(format!("Your work in {names}")),
    });
    let what = [
        "The names of your projects",
        "Your sessions, with their folder and branch",
        "The Mesa commands you and your agents run",
        "The decisions made, and what the work cost",
        "Your name and this Mac's",
    ]
    .map(str::to_owned);
    which.into_iter().chain(what).collect()
}
