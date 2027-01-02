//! `mesa bots memory`: a bot's memory as the person reads it, with what its brief leaves out, what
//! tidy-ups archived, its newest changes and how Memory upkeep is set.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::automations::cron;
use crate::bots::memory::{archive, changes, log, upkeep};
use crate::bots::note::{self, text};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::formats::schema::iso_ms;

/// A whole line of a memory in its parts.
pub(crate) fn line(line: &str) -> Value {
    let (first, more) = line.split_once('\n').unwrap_or((line, ""));
    let (date, text) = text::parts(first);
    let mut shown = json!({"line": line, "text": text});
    if let Some(date) = date {
        shown["date"] = json!(date);
    }
    if !more.is_empty() {
        shown["more"] = json!(more);
    }
    shown
}

/// How many lines of each kind `change`, a tidy-up, took.
fn summary(change: &Value) -> Value {
    let count = |how: &str| {
        let took = change["took"].as_array().into_iter().flatten();
        took.filter(|took| took["how"] == how).count()
    };
    json!({"learned": change["learned"].as_u64().unwrap_or(0), "replaced": count("replaced"),
        "merged": count("merged"), "moved": count("moved")})
}

/// The same in words, for what it did.
pub(crate) fn said(change: &Value) -> String {
    let summary = summary(change);
    let parts = ["learned", "replaced", "merged", "moved"].map(|how| (how, &summary[how]));
    let parts = parts.iter().filter(|(_, n)| n.as_u64() > Some(0));
    let parts: Vec<String> = parts.map(|(how, n)| format!("{n} {how}")).collect();
    parts.join(", ")
}

pub(crate) fn shown(call: &Call, config: &Value, bot: &Value) -> Result<Value, Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    let body = note::body(config, name)?;
    let left_out = crate::bots::home::brief::left_out(call, config, bot)?;
    let lines = changes::lines(&body);
    let lines = lines.iter().enumerate().map(|(at, text)| {
        let mut shown = line(text);
        shown["number"] = json!(at + 1);
        shown["fits"] = json!(at >= left_out);
        shown
    });
    let entry = log::KEPT.of(call, bot)?;
    let recent = entry["changes"].as_array().into_iter().flatten().rev();
    let recent = recent.cloned().map(|mut change| {
        if change["how"] == "tidied" {
            change["summary"] = summary(&change);
        }
        change
    });
    let installed = crate::automations::scheduler::installed(call).unwrap_or(false);
    let since = entry["since"].as_str().and_then(iso_ms).unwrap_or_default();
    let next = upkeep::cron_of(&entry)
        .filter(|_| installed && !crate::bots::store::is_paused(bot))
        .and_then(|cron| cron::next(cron, since.max(crate::shared::state::now_ms())))
        .map(crate::shared::state::iso);
    let archived = archive::lines(note::vault(config), name)?;
    Ok(json!({
        "bot": name,
        "note": note::path(name),
        "lines": lines.collect::<Vec<Value>>(),
        "leftOut": left_out,
        "archive": archived.as_ref().map(|_| archive::path(name)),
        "archived": archived.unwrap_or_default(),
        "changes": recent.collect::<Vec<Value>>(),
        "upkeep": {"every": entry["every"], "next": next, "last": entry.get("last")},
    }))
}

pub(crate) fn show(call: &Call) -> Result<ExitCode, Failure> {
    let config = crate::profile::config::opened(call)?;
    let bot = crate::bots::store::get(call, call.arg("name"))?;
    let data = shown(call, &config, &bot)?;
    let name = bot["name"].as_str().unwrap_or_default();
    let mut lines: Vec<String> = Vec::new();
    for line in data["lines"].as_array().into_iter().flatten() {
        let fits = match line["fits"] == true {
            true => "",
            false => " (does not fit its brief)",
        };
        let text = line["line"].as_str().unwrap_or_default();
        lines.push(format!("{}. {text}{fits}", line["number"]));
    }
    if lines.is_empty() {
        lines.push(format!("{name} remembers nothing yet"));
    }
    let every = data["upkeep"]["every"].as_str().unwrap_or_default();
    lines.push(format!("upkeep: {every}"));
    if let Some(archive) = data["archive"].as_str() {
        let count = data["archived"].as_array().map_or(0, Vec::len);
        lines.push(format!("archived: {count} (mesa vault read {archive})"));
    }
    for change in data["changes"].as_array().into_iter().flatten().take(5) {
        let word = |key: &str| change[key].as_str().unwrap_or_default();
        let what = match change["how"] == "tidied" {
            true => format!("tidied ({})", said(change)),
            false => word("how").to_owned(),
        };
        let undone = if change["undone"].is_null() {
            ""
        } else {
            ", undone"
        };
        lines.push(format!("{}  {}  {what}{undone}", word("id"), word("at")));
    }
    Ok(say_data(call.json, &data, &lines.join("\n")))
}
