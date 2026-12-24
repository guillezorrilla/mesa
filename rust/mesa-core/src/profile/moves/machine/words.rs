//! A move to a machine in words.

use serde_json::Value;

use crate::machines::link::plain;
use crate::profile::moves::words::{counts, ended, list};
use crate::shared::formats::js_json::str_of;
use crate::worktrees::sizes::format_bytes;

/// What a git history holds that goes with a project.
pub(super) const HISTORY: &str = "all of it goes, with stashes and with staged and old content, and Mesa does not look for keys in it";

fn names(data: &Value, key: &str) -> String {
    let names: Vec<&str> = list(data, key).iter().filter_map(Value::as_str).collect();
    names.join(", ")
}

/// The bots and Automations `data` names.
fn both(data: &Value) -> String {
    let mut all = ["bots", "automations"].map(|key| names(data, key)).to_vec();
    all.retain(|names| !names.is_empty());
    all.join(", ")
}

/// The first few of `names`.
pub(super) fn some(names: &[String]) -> String {
    let more = match names.len() {
        0..=3 => String::new(),
        n => format!(" and {} more", n - 3),
    };
    let first: Vec<&str> = names.iter().take(3).map(String::as_str).collect();
    first.join(", ") + &more
}

fn size(bytes: &Value) -> String {
    format_bytes(bytes.as_f64().unwrap_or(0.0))
}

/// `data` with each text on one line and without what a terminal obeys: names of files are anyone's.
fn clean(data: &Value) -> Value {
    match data {
        Value::String(text) => plain(&text.replace(['\n', '\t'], " ")).into(),
        Value::Array(all) => all.iter().map(clean).collect(),
        Value::Object(all) => {
            let all = all.iter().map(|(key, value)| (key.clone(), clean(value)));
            Value::Object(all.collect())
        }
        other => other.clone(),
    }
}

/// The plan: what the person has to know before they say yes.
pub(super) fn described(data: &Value) -> String {
    let data = &clean(data);
    let to = str_of(data, "machine");
    let mut lines = vec![format!(
        "Copies to {to}: {} ({}, {} free there)",
        counts(data),
        size(&data["bytes"]),
        size(&data["free"])
    )];
    let vault = &data["vault"];
    match str_of(vault, "state") {
        "goes" => lines.push(format!(
            "Every note of the vault goes. Everyone who can read the disk of {to} can read them."
        )),
        "own" => lines.push(format!(
            "{to} has a vault of its own, at {}: this one stays here.",
            str_of(vault, "at")
        )),
        _ => {}
    }
    let mut section = |title: &str, key: &str| {
        if !list(data, key).is_empty() {
            lines.push(String::new());
            lines.push(title.to_owned());
        }
        for unit in list(data, key) {
            let (id, title) = (str_of(unit, "key"), str_of(unit, "title"));
            let name = match id.ends_with(title) {
                true => id.to_owned(),
                false => format!("{id}  {title}"),
            };
            let why = unit["why"].as_str().map(|why| format!(": {why}"));
            lines.push(format!("  {name}{}", why.unwrap_or_default()));
        }
    };
    section(
        "Yours to decide, and left here unless you add --take <name>:",
        "asks",
    );
    section("Goes, and you should know:", "careful");
    section(
        "Still running, so they stay; run this again when they ended:",
        "running",
    );
    section("Stays on this Mac:", "stays");
    section("Is there already, and is not written over:", "clashes");
    lines.push(String::new());
    lines.extend(
        list(data, "notes")
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned),
    );
    let connect = names(data, "connect");
    if !connect.is_empty() {
        lines.push(format!("Not copied, to connect again on {to}: {connect}."));
    }
    if data["fits"] == false {
        lines.push(format!("! {to} has no room for all of it."));
    }
    if let Some(company) = data["company"].as_str() {
        lines.push(format!(
            "! {company}'s rules do not apply on {to}. They hold on your Mac only."
        ));
    }
    lines.push(
        "The originals stay on this Mac. Bots arrive paused and Automations turned off.".to_owned(),
    );
    lines.join("\n")
}

pub(super) fn copied(to: &str) -> String {
    format!(
        "\n\nCopied and checked. The originals are still on this Mac.\nUse {to} from now on: mesa machines moves use {to}\nOr take the copy back: mesa machines moves undo {to}"
    )
}

pub(super) fn undone(data: &Value, from: &str) -> String {
    let data = &clean(data);
    let text = ended(data, &format!("removed from {from}"));
    match both(&data["paused"]) {
        paused if paused.is_empty() => text,
        paused => format!("{text}\nStill paused on this Mac: {paused}"),
    }
}

pub(super) fn used(data: &Value) -> String {
    let data = &clean(data);
    let to = str_of(data, "machine");
    let on = both(data);
    let mut lines = vec![match on.is_empty() {
        true => format!("{to} is ready: no bot or Automation was on"),
        false => format!("paused on this Mac and on on {to}: {on}"),
    }];
    for one in list(data, "failed") {
        lines.push(format!(
            "  not on: {}: {}",
            str_of(one, "name"),
            str_of(one, "why")
        ));
    }
    lines.join("\n")
}

pub(super) fn moves(data: &Value) -> String {
    let data = &clean(data);
    let all = data.as_array().map(Vec::as_slice).unwrap_or_default();
    let line = |row: &Value| {
        let mut line = format!(
            "{}  {}  {}",
            str_of(row, "to"),
            str_of(row, "state"),
            str_of(row, "at")
        );
        if row["progress"].is_object() {
            let (done, all) = (&row["progress"]["done"], &row["progress"]["all"]);
            line.push_str(&format!("  {} of {}", size(done), size(all)));
        }
        line
    };
    let lines: Vec<String> = all.iter().map(line).collect();
    match lines.is_empty() {
        true => "nothing was moved to a machine from this profile".to_owned(),
        false => lines.join("\n"),
    }
}
