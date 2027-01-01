//! The bots of the chosen projects: each with its note, its folder of notes, its rules and its items. It
//! arrives paused, so two of it never work at once.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::profile::moves::item::{Shelf, Unit};
use crate::profile::moves::shelves::lists::{self, List};
use crate::profile::moves::side::Side;
use crate::profile::moves::sort::{Look, Sorted, Verdict};
use crate::receipts::record_scope::session_projects;
use crate::shared::formats::js_json::str_of;

pub(in crate::profile::moves) fn sort(look: &Look, sorted: &mut Sorted) -> Result<(), Failure> {
    let bots = crate::bots::store::list(&look.from.call)?;
    if bots.is_empty() {
        return Ok(());
    }
    let rules = crate::automations::rules::rules(&look.from.path("automations"))?;
    let tasks = lists::all(look.from, List::Tasks)?;
    let taken = look.tasks;
    let mut numbers: BTreeSet<u64> = taken
        .values()
        .filter_map(|t| t["task"]["number"].as_u64())
        .collect();
    let (records, _) = look.records;
    for bot in &bots {
        let name = str_of(bot, "name");
        let mut unit = Unit::new("bot", name, name);
        let own: Vec<&Value> = rules.iter().filter(|r| r["bot"] == name).collect();
        let graph = crate::bots::items::graph(bot);
        let items = tasks.iter().filter(|(_, t)| t["task"]["graph"] == *graph);
        let items: Vec<(&String, &Value)> = items.collect();
        let (note, folder) = (format!("bots/{name}.md"), format!("bots/{name}/"));
        let notes = look.items.iter().filter_map(|i| i["path"].as_str());
        let notes = notes.filter(|p| *p == note || p.starts_with(&folder));
        let notes: Vec<&str> = notes.collect();
        let mut said = format!("{bot}\n{}\n", json!(own));
        said.extend(items.iter().map(|(_, item)| format!("{item}\n")));
        for path in &notes {
            let bytes = std::fs::read(look.from.vault.join(path)).unwrap_or_default();
            said.push_str(&format!("{path}\n{}\n", String::from_utf8_lossy(&bytes)));
        }
        let of = |r: &&serde_json::Map<String, Value>| r.get("bot") == Some(&json!(name));
        let live: Vec<&str> = records
            .iter()
            .filter(of)
            .filter(|r| r.get("endedAt").is_none())
            .filter_map(|r| r["id"].as_str())
            .collect();
        let project = bot["project"].as_str();
        let chosen = project.is_some_and(|p| look.chosen(p));
        let related = chosen
            || look.along
            || look.names.named(&said).ours
            || records
                .iter()
                .filter(of)
                .any(|r| session_projects(r).iter().any(|p| look.chosen(p)));
        if !related || (project.is_some() && !chosen) {
            continue;
        }
        // On a machine it gets a Home of its own.
        if !live.is_empty() && !look.along {
            let why = format!("its sessions {} have not ended", live.join(", "));
            sorted.put(look, unit, Verdict::Stays(why));
            continue;
        }
        let others = crate::bots::projects::others(bot);
        let elsewhere = |r: &&&Value| r["project"].as_str().is_some_and(|p| !look.chosen(p));
        let verdict = if !chosen {
            look.ask("it has no project, but works with one that you move", &said)
        } else if let Some(other) = others.iter().find(|p| !look.chosen(p)) {
            look.ask(&format!("it works on {other} too"), &said)
        } else if bot["advises"] == json!(["all"]) {
            look.ask("it advises every project", &said)
        } else if let Some(rule) = own.iter().find(elsewhere) {
            let why = format!("its Automation {} is for {}", rule["name"], rule["project"]);
            look.ask(&why, &said)
        } else {
            Verdict::unless(look.others(&said))
        };
        let mut next = bot.clone();
        if !crate::bots::store::is_paused(bot) {
            next["paused"] = json!({"at": look.now});
        }
        unit.entry(List::Bots, &lists::key(bot), bot, &next);
        for path in notes {
            unit.file(look.from, Shelf::Vault(path.to_owned()), None)?;
        }
        for rule in own {
            unit.entry(List::Automations, &lists::key(rule), rule, &off(rule));
        }
        for (id, item) in items {
            let mut next = item.clone();
            // Numbers are one row for all the bots of a profile.
            if let Some(number) = item["task"]["number"].as_u64() {
                let there = taken.get(id).and_then(|t| t["task"]["number"].as_u64());
                let last = numbers.last().copied().unwrap_or(0);
                let own = if numbers.contains(&number) {
                    last + 1
                } else {
                    number
                };
                numbers.insert(there.unwrap_or(own));
                next["task"]["number"] = json!(there.unwrap_or(own));
            }
            unit.entry(List::Tasks, id, item, &next);
        }
        sorted.put(look, unit, verdict);
    }
    Ok(())
}

/// The shelves of all that is of the bot `name`.
pub(in crate::profile::moves) fn shelves(side: &Side, name: &str) -> Result<Vec<Shelf>, Failure> {
    let rules = crate::automations::rules::rules(&side.path("automations"))?;
    let rules = rules.iter().filter(|r| r["bot"] == name);
    let mut all: Vec<Shelf> = rules
        .map(|r| Shelf::List(List::Automations, lists::key(r)))
        .collect();
    let bots = crate::bots::store::list(&side.call)?;
    if let Some(bot) = bots.iter().find(|b| b["name"] == name) {
        all.extend(super::tasks::graph(side, &crate::bots::items::graph(bot))?);
    }
    let folder = format!("bots/{name}/");
    let notes = crate::profile::moves::shelves::index::paths(side)?.into_iter();
    all.extend(notes.filter(|p| p.starts_with(&folder)).map(Shelf::Vault));
    Ok(all)
}

/// `rule` turned off: the original still runs, and the person turns this one on.
pub(super) fn off(rule: &Value) -> Value {
    let mut next = rule.clone();
    next["enabled"] = json!(false);
    next
}
