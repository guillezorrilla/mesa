//! What tickets.yaml holds of one project: the views it follows, its tracker, its prompt and its
//! defaults.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use super::lists::{self, Entry, List};
use super::side::Side;
use crate::cli::output::Failure;
use crate::tickets::views;

/// The parts of the file that are maps by project.
const OWN: [&str; 4] = ["follows", "trackers", "prompts", "defaults"];

fn view_named<'a>(tickets: &'a Value, name: &Value) -> Option<&'a Value> {
    let mut views = tickets["views"].as_array().into_iter().flatten();
    views.find(|v| {
        views::same(
            v["name"].as_str().unwrap_or_default(),
            name.as_str().unwrap_or(""),
        )
    })
}

/// All of `project`, its views in `views`.
fn entry(tickets: &Value, project: &str) -> Value {
    let mut entry = Map::new();
    for part in OWN {
        if let Some(own) = tickets[part].get(project) {
            entry.insert(part.to_owned(), own.clone());
        }
    }
    let follows = tickets["follows"][project].as_array().into_iter().flatten();
    let own: Vec<&Value> = follows
        .filter_map(|name| view_named(tickets, name))
        .collect();
    entry.insert("views".into(), json!(own));
    Value::Object(entry)
}

pub(super) fn all(side: &Side) -> Result<BTreeMap<String, Value>, Failure> {
    let tickets = views::loaded(&side.call)?;
    let parts = OWN.iter().filter_map(|part| tickets[part].as_object());
    let projects: BTreeSet<&String> = parts.flat_map(Map::keys).collect();
    let entry = |project: &String| (project.clone(), entry(&tickets, project));
    Ok(projects.into_iter().map(entry).collect())
}

/// The names of `entry`'s views that are other views in `to`.
pub(super) fn clashes(to: &Side, entry: &Value) -> Result<Vec<String>, Failure> {
    let there = views::loaded(&to.call)?;
    let own = entry["views"].as_array().into_iter().flatten();
    Ok(own
        .filter(|view| view_named(&there, &view["name"]).is_some_and(|other| other != *view))
        .filter_map(|view| view["name"].as_str().map(str::to_owned))
        .collect())
}

fn change(side: &Side, change: impl FnOnce(&mut Value) -> bool) -> Result<(), Failure> {
    let mut call = side.call.clone();
    call.json = true;
    // `update` answers a failure itself; kept, it is this command's.
    let mut refused = false;
    let mut code = None;
    let said = crate::cli::output::captured(|| {
        let done = views::update(&call, |tickets| {
            refused = !change(tickets);
            match refused {
                true => Err(std::process::ExitCode::FAILURE),
                false => Ok(()),
            }
        });
        code = done.err();
        code
    });
    if refused {
        let message = "the ticket views changed meanwhile: run it again";
        return Err(Failure::new("conflict", message));
    }
    let Some(_) = code else { return Ok(()) };
    let why = said.and_then(|said| said["error"]["message"].as_str().map(str::to_owned));
    let why = why.unwrap_or_else(|| "tickets.yaml could not be written".into());
    Err(Failure::internal(why))
}

pub(super) fn put(side: &Side, new: Vec<Entry>) -> Result<(), Failure> {
    change(side, |tickets| {
        for (project, own, over) in new {
            let there = OWN.iter().any(|part| tickets[part].get(&project).is_some());
            let print = lists::print(List::Tickets, &entry(tickets, &project));
            if there && over != Some(print) {
                return false;
            }
            for view in own["views"].as_array().into_iter().flatten() {
                match view_named(tickets, &view["name"]) {
                    Some(same) if same == view => {}
                    Some(_) => return false,
                    None => {
                        if let Some(views) = tickets["views"].as_array_mut() {
                            views.push(view.clone());
                        }
                    }
                }
            }
            for part in OWN {
                if let Some(value) = own.get(part) {
                    tickets[part][&project] = value.clone();
                }
            }
        }
        true
    })
}

/// Takes the projects of `gone` out, with the views no other project follows.
pub(super) fn take(side: &Side, gone: &[(String, String)]) -> Result<(), Failure> {
    change(side, |tickets| {
        for (project, was) in gone {
            let own = entry(tickets, project);
            if lists::print(List::Tickets, &own) != *was {
                continue;
            }
            for part in OWN {
                if let Some(all) = tickets[part].as_object_mut() {
                    all.shift_remove(project);
                }
            }
            let follows = tickets["follows"].as_object().into_iter().flatten();
            let followed: Vec<Value> = follows
                .filter_map(|(_, names)| names.as_array())
                .flatten()
                .cloned()
                .collect();
            let own = own["views"].as_array().cloned().unwrap_or_default();
            if let Some(views) = tickets["views"].as_array_mut() {
                views.retain(|view| !own.contains(view) || followed.contains(&view["name"]));
            }
        }
        true
    })
}
