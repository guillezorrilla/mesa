//! What else is of the chosen projects: the saved prompts, the Automations, the Tasks, and the
//! projects' own entries.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::bots::off;
use crate::cli::output::Failure;
use crate::profile::moves::item::{Shelf, Unit};
use crate::profile::moves::shelves::lists::{self, List};
use crate::profile::moves::shelves::tickets;
use crate::profile::moves::side::Side;
use crate::profile::moves::sort::{Look, Sorted, Verdict};

/// A saved prompt has no project: only one that names a project that moves, and no other, goes by
/// itself.
pub(in crate::profile::moves) fn prompts(look: &Look, sorted: &mut Sorted) -> Result<(), Failure> {
    for (key, prompt) in lists::all(look.from, List::Prompts)? {
        let name = prompt["name"].as_str().unwrap_or_default();
        let text = format!("{name}\n{}", prompt["text"].as_str().unwrap_or_default());
        let named = look.names.named(&text);
        let verdict = match (named.ours, look.others(&text)) {
            (true, other) => Verdict::unless(other),
            (false, None) => Verdict::Ask("it mentions no project".into()),
            (false, Some(_)) => continue,
        };
        let mut unit = Unit::new("prompt", name, name);
        unit.entry(List::Prompts, &key, &prompt, &prompt);
        sorted.put(look, unit, verdict);
    }
    Ok(())
}

/// The rules of no bot; a bot's go with it.
pub(in crate::profile::moves) fn automations(
    look: &Look,
    sorted: &mut Sorted,
) -> Result<(), Failure> {
    let bots = sorted.bots();
    for (key, rule) in lists::all(look.from, List::Automations)? {
        let text = |key: &str| rule[key].as_str();
        let name = text("name").unwrap_or_default();
        let chosen = text("project").is_some_and(|p| look.chosen(p));
        if !chosen || text("bot").is_some_and(|bot| bots.contains(bot)) {
            continue;
        }
        let mut unit = Unit::new("automation", name, name);
        let verdict = match (text("bot"), text("session")) {
            (Some(bot), _) => Verdict::Stays(format!("it belongs to the bot {bot}, which stays")),
            (_, Some(id)) if !sorted.has("session", id) => {
                Verdict::Stays(format!("it writes to the session {id}, which stays"))
            }
            _ => Verdict::unless(look.others(&rule.to_string())),
        };
        unit.entry(List::Automations, &key, &rule, &off(&rule));
        sorted.put(look, unit, verdict);
    }
    Ok(())
}

/// A task graph goes when all its sessions do and nothing in it is still to be done.
pub(in crate::profile::moves) fn tasks(look: &Look, sorted: &mut Sorted) -> Result<(), Failure> {
    let bots = crate::bots::store::list(&look.from.call)?;
    let of_bots: Vec<String> = bots.iter().map(crate::bots::items::graph).collect();
    let mut graphs: BTreeMap<String, Vec<(String, Value)>> = BTreeMap::new();
    for (id, entry) in lists::all(look.from, List::Tasks)? {
        let graph = entry["task"]["graph"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if !of_bots.contains(&graph) {
            graphs.entry(graph).or_default().push((id, entry));
        }
    }
    let going = sorted.sessions();
    for (graph, entries) in graphs {
        let mut sessions: Vec<&str> = Vec::new();
        for task in entries.iter().map(|(_, e)| &e["task"]) {
            let attempts = task["attempts"].as_array().into_iter().flatten();
            sessions.extend(attempts.filter_map(|a| a["worker"].as_str()));
            sessions.extend(
                ["coordinator", "worker"]
                    .iter()
                    .filter_map(|k| task[*k].as_str()),
            );
        }
        if !sessions.iter().any(|id| going.contains(*id)) {
            continue;
        }
        let mut unit = Unit::new("tasks", &graph, &graph);
        let all = json!(entries.iter().map(|(_, e)| e).collect::<Vec<_>>()).to_string();
        let open = |(_, e): &(String, Value)| !crate::tasks::file::is_closed(&e["task"]);
        let verdict = if let Some(id) = sessions.iter().find(|id| !going.contains(**id)) {
            Verdict::Stays(format!("its session {id} stays"))
        } else if entries.iter().any(open) {
            Verdict::Stays("not all of its tasks are done".into())
        } else {
            Verdict::unless(look.others(&all))
        };
        for (id, entry) in &entries {
            unit.entry(List::Tasks, id, entry, entry);
        }
        sorted.put(look, unit, verdict);
    }
    Ok(())
}

/// The shelves of the Tasks of `graph`.
pub(in crate::profile::moves) fn graph(side: &Side, graph: &str) -> Result<Vec<Shelf>, Failure> {
    let all = lists::all(side, List::Tasks)?.into_iter();
    let own = all.filter(|(_, e)| e["task"]["graph"] == graph);
    Ok(own.map(|(id, _)| Shelf::List(List::Tasks, id)).collect())
}

/// Each project's entry, without the scripts this profile approved: the target asks again.
pub(in crate::profile::moves) fn projects(look: &Look, sorted: &mut Sorted) -> Result<(), Failure> {
    let going = sorted.sessions();
    let (all, views) = (tickets::all(look.from)?, tickets::all_views(look.from)?);
    for project in look.projects {
        let name = &project.name;
        let mut next = project.entry.clone();
        if let Some(entry) = next.as_object_mut() {
            entry.shift_remove("approved");
            if let Some(order) = entry.get_mut("sessionOrder").and_then(Value::as_array_mut) {
                order.retain(|id| id.as_str().is_some_and(|id| going.contains(id)));
            }
            if let Some(files) = entry.get_mut("logFiles").and_then(Value::as_array_mut) {
                let all = files.len();
                files.retain(|file| look.others(file.as_str().unwrap_or_default()).is_none());
                if files.len() < all {
                    let message = format!("Log files of {name} that name other projects stay out");
                    sorted.notes.push(message);
                }
            }
        }
        let title = project.entry["label"].as_str().unwrap_or(name);
        let mut unit = Unit::new("project", name, title);
        unit.entry(
            List::Registry,
            &lists::key(&project.entry),
            &project.entry,
            &next,
        );
        sorted.put(look, unit, Verdict::Goes);
        if let Some(other) = look.others(&format!("{} {title}", project.path)) {
            let message = format!("{name} arrives as {title} in {}: {other}", project.path);
            sorted.notes.push(message);
        }
        let Some(entry) = all.get(name) else { continue };
        let mut unit = Unit::new("tickets", name, &format!("Tickets of {name}"));
        let mut said = entry.to_string();
        unit.entry(List::Tickets, name, entry, entry);
        for (key, view) in tickets::followed(entry).filter_map(|key| views.get_key_value(&key)) {
            said.push_str(&view.to_string());
            unit.entry(List::Views, key, view, view);
        }
        sorted.put(look, unit, Verdict::unless(look.others(&said)));
    }
    Ok(())
}
