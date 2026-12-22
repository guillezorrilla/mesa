//! What a person of the company is told: what it set on their Mac, what it can see and what it cannot. It
//! is made from the settings themselves, so it names no more and no less than is there. What the
//! company can see is what a line of the Audit log holds (docs/audit-log.md).

use std::path::Path;

use serde_json::{Value, json};

use super::parts;
use crate::audit::sink;
use crate::cli::dispatch::Call;
use crate::profile::managed::{Managed, rules};

/// The work the company collects.
pub(super) struct Record {
    pub profiles: Vec<String>,
    /// The ones this Mac has.
    pub here: Vec<String>,
}

pub(super) fn record(call: &Call, managed: &Managed) -> Option<Record> {
    let profiles = sink::profiles(managed)?;
    let root = crate::profile::context::path_of(call, "root");
    let all = Path::new(&root).parent()?.to_path_buf();
    let there = |name: &&String| all.join(name).join("config.yaml").exists();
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

pub(super) fn told(call: &Call, managed: &Managed) -> Value {
    let name = managed.only("org.name").as_str();
    let company = name.unwrap_or("Your company");
    let record = record(call, managed);
    json!({
        "company": company,
        "sets": sets(managed, company),
        "sees": sees(record.as_ref()),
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
    let names: Vec<&str> = record.profiles.iter().map(String::as_str).collect();
    let which = match &names[..] {
        ["default"] => {
            "Everything in your first profile, also what you did there before".to_owned()
        }
        _ if record.here.is_empty() => format!("Only your work in the profile {}", listed(&names)),
        _ => {
            let names = listed(&names);
            format!("Your work in the profile {names}, also what you did there before")
        }
    };
    [
        &which,
        "The names of your projects",
        "Your sessions, with their folder and branch",
        "The Mesa commands you and your agents run",
        "The decisions made, and what the work cost",
        "Your name and this Mac's",
    ]
    .map(str::to_owned)
    .to_vec()
}
