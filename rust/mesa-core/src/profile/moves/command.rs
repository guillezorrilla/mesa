//! `mesa profile move` and `mesa profile moves`.

use std::process::ExitCode;

use serde_json::{Value, json};

use super::journal::{self, Journal};
use super::plan::Plan;
use super::side::{Fresh, Side};
use super::{copy, ends};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::profile::context::person_only;
use crate::shared::formats::js_json::str_of;

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    person_only("Moving projects to another profile")?;
    let (data, text) = match call.name.as_str() {
        "profile move" => moved(call)?,
        "profile moves finish" => {
            let id = call.arg("move");
            let question = format!(
                "Remove the original of the move {id} from {}? After that only the copy is left.",
                crate::profile::context::current(call)
            );
            agreed(call, "", &question)?;
            let data = ends::finish(call, id)?;
            let text = ended(&data, "originals removed");
            (data, text)
        }
        "profile moves undo" => {
            let id = call.arg("move");
            agreed(call, "", &format!("Remove what the move {id} copied?"))?;
            let data = ends::undo(call, id)?;
            let text = ended(&data, "copies removed");
            (data, text)
        }
        _ => {
            let all = Journal::all(&Side::here(call)?)?;
            let line = |j: &Journal| {
                let state = json!(j.state);
                let state = state.as_str().unwrap_or_default().to_owned();
                let mut lines = vec![format!(
                    "{}  {state}  {} to {}  {}",
                    j.id,
                    j.projects.join(", "),
                    j.to,
                    j.at
                )];
                if let Some(left) = &j.left {
                    let place = if left.how == "undo" {
                        &*j.to
                    } else {
                        "this profile"
                    };
                    let not = left.stays.iter();
                    lines.extend(not.map(|unit| {
                        let (key, why) = (str_of(unit, "key"), str_of(unit, "why"));
                        format!("  still in {place}: {key}: {why}")
                    }));
                }
                lines.join("\n")
            };
            let text: Vec<String> = all.iter().map(line).collect();
            let text = match text.is_empty() {
                true => "no projects were moved from this profile".to_owned(),
                false => text.join("\n"),
            };
            (all.iter().map(Journal::json).collect(), text)
        }
    };
    Ok(say_data(call.json, &data, &text))
}

/// Asks the person after `said`: `--yes` is their yes, and with no terminal nothing is done without it.
fn agreed(call: &Call, said: &str, question: &str) -> Result<(), Failure> {
    let needs = match call.name.as_str() {
        "profile move" => "look at what it does with --dry-run, then confirm with --yes",
        _ => "confirm with --yes",
    };
    crate::decisions::guardrail::gate::agreed(call, said, question, needs, "nothing was changed")
}

fn moved(call: &Call) -> Result<(Value, String), Failure> {
    let plan = Plan::of(call)?;
    let mut data = plan.json();
    let text = described(&data);
    data["copied"] = json!(false);
    if call.values.given("dry-run") {
        return Ok((data, text));
    }
    if plan.projects.is_empty() {
        let why = data["clashes"][0]["why"].as_str().unwrap_or_default();
        return Err(Failure::usage(format!("nothing can be moved: {why}")));
    }
    // A profile that is there gets another vault only where the person said.
    if matches!(plan.to.fresh, Some(Fresh::Missing | Fresh::Shared))
        && call.values.value("vault").is_none()
    {
        let why = match plan.to.fresh {
            Some(Fresh::Shared) => {
                let with = plan.to.shares.as_deref().unwrap_or_default();
                format!("shares the vault of {with}")
            }
            _ => "has no vault".to_owned(),
        };
        return Err(Failure::usage(format!(
            "{} {why}, and each profile has a vault of its own: make one with --vault {}",
            plan.to.name,
            plan.to.vault.display()
        )));
    }
    agreed(call, &text, &format!("Copy this to {}?", plan.to.name))?;
    drop(plan);
    // Planned again when no other move runs: what was shown may be a while ago.
    let from = Side::here(call)?;
    let journal = journal::alone(&from, || copy::run(Plan::of(call)?))?;
    data["copied"] = json!(true);
    data["move"] = json!(journal.id);
    let text = format!(
        "{text}\n\nCopied and checked. The original is still in {}.\nLook at {}, then remove the original: mesa profile moves finish {}\nOr take the copy back: mesa profile moves undo {}",
        from.name, journal.to, journal.id, journal.id
    );
    Ok((data, text))
}

fn list<'a>(data: &'a Value, key: &str) -> &'a [Value] {
    data[key].as_array().map(Vec::as_slice).unwrap_or_default()
}

fn ended(data: &Value, done: &str) -> String {
    let mut lines = vec![format!("{} {done}", data["removed"])];
    for unit in list(data, "stays") {
        lines.push(format!(
            "  stays: {}: {}",
            str_of(unit, "key"),
            str_of(unit, "why")
        ));
    }
    lines.join("\n")
}

/// The plan in words: what the person has to know before they say yes.
fn described(data: &Value) -> String {
    let (from, to) = (str_of(data, "from"), str_of(&data["to"], "profile"));
    let mut lines = Vec::new();
    if data["to"]["new"] == true {
        let vault = str_of(&data["to"], "vault");
        lines.push(format!("Makes the profile {to} with the vault {vault}."));
    }
    let vault = str_of(&data["to"], "vault");
    match data["to"]["vaultFor"].as_str() {
        Some("missing") => lines.push(format!("Makes a vault for {to}: {vault}.")),
        Some("shared") => lines.push(format!(
            "{to} uses the vault of {} now, and each profile has a vault of its own. It gets a new one, {vault}. What {to} wrote in the old one stays there, unless the whole vault goes along.",
            str_of(&data["to"], "sharesWith")
        )),
        _ => {}
    }
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for unit in list(data, "goes") {
        let kind = str_of(unit, "kind");
        match counts.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, n)) => *n += 1,
            None => counts.push((kind, 1)),
        }
    }
    let counts: Vec<String> = counts
        .iter()
        .map(|(kind, n)| format!("{n} {kind}"))
        .collect();
    lines.push(format!("Goes from {from} to {to}: {}", counts.join(", ")));
    let mut section = |title: &str, key: &str| {
        if !list(data, key).is_empty() {
            lines.push(String::new());
            lines.push(title.to_owned());
        }
        for unit in list(data, key) {
            let why = unit["why"]
                .as_str()
                .map(|why| format!(": {why}"))
                .unwrap_or_default();
            let title = str_of(unit, "title");
            let title = if title == str_of(unit, "id") {
                ""
            } else {
                title
            };
            lines.push(format!("  {}  {title}{why}", str_of(unit, "key")));
        }
    };
    section(
        "Yours to decide, and left here unless you add --take <name>:",
        "asks",
    );
    section(
        "Still running, so they stay until they end; run this again then:",
        "running",
    );
    section("Stays:", "stays");
    section(
        "The target has another one, and both are left as they are:",
        "clashes",
    );
    let company = &data["company"];
    for unit in list(company, "refused") {
        lines.push(format!(
            "! {}: {}",
            str_of(unit, "key"),
            str_of(unit, "why")
        ));
    }
    for project in list(company, "locked") {
        let keys: Vec<&str> = list(project, "keys")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        lines.push(format!(
            "! {}: your company sets {} in place of the project's own",
            str_of(project, "project"),
            keys.join(", ")
        ));
    }
    if data["wholeVault"] == true {
        let more = match company["sends"].is_string() {
            true => format!(
                " Your company collects {to}: this puts your personal notes in a work profile."
            ),
            false => String::new(),
        };
        lines.push(format!(
            "The whole vault is copied, with personal notes and those of projects that stay.{more} The vault of {from} stays as it is, also after moves finish."
        ));
    }
    let notes = list(data, "notes").iter().filter_map(Value::as_str);
    lines.extend(notes.map(str::to_owned));
    lines.push(String::new());
    if let Some(sends) = company["sends"].as_str() {
        lines.push(format!(
            "Your company collects the audit log of {to}, in {sends}. It is told that these projects came and how many older records are held back, and gets what is done in {to} from now on. The older records are not sent unless you say so later, with mesa --profile {to} audit include."
        ));
    }
    let connect: Vec<&str> = list(data, "connect")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    if !connect.is_empty() {
        lines.push(format!("Connect again in {to}: {}.", connect.join(", ")));
    }
    lines.push(format!(
        "Scripts of the projects ask for approval again in {to}. Bots arrive paused and Automations turned off. Worktrees and the projects' own folders stay where they are."
    ));
    lines.join("\n")
}
