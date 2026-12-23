//! What tickets.yaml holds of one project: the views it follows, its tracker, its prompt and its
//! defaults; and the views, which more than one project may follow.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use super::lists::{self, Entry, List};
use crate::cli::output::Failure;
use crate::profile::moves::side::Side;
use crate::tickets::views;

/// The parts of the file that are maps by project.
const OWN: [&str; 4] = ["follows", "trackers", "prompts", "defaults"];

/// All of `project`, its views by name alone.
fn entry(tickets: &Value, project: &str) -> Value {
    let own = OWN.iter().filter_map(|part| {
        let own = tickets[part].get(project)?;
        Some(((*part).to_owned(), own.clone()))
    });
    Value::Object(own.collect())
}

pub(in crate::profile::moves) fn all(side: &Side) -> Result<BTreeMap<String, Value>, Failure> {
    let tickets = views::loaded(&side.call)?;
    let parts = OWN.iter().filter_map(|part| tickets[part].as_object());
    let projects: BTreeSet<&String> = parts.flat_map(Map::keys).collect();
    let entry = |project: &String| (project.clone(), entry(&tickets, project));
    Ok(projects.into_iter().map(entry).collect())
}

pub(in crate::profile::moves) fn all_views(
    side: &Side,
) -> Result<BTreeMap<String, Value>, Failure> {
    let tickets = views::loaded(&side.call)?;
    let views = tickets["views"].as_array().into_iter().flatten();
    Ok(views.map(|v| (lists::key(v), v.clone())).collect())
}

/// The names of the views `entry` follows, as `all_views` has them.
pub(in crate::profile::moves) fn followed(entry: &Value) -> impl Iterator<Item = String> {
    let names = entry["follows"].as_array().into_iter().flatten();
    names.filter_map(|name| Some(name.as_str()?.to_lowercase()))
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
            for part in OWN {
                match (own.get(part), tickets[part].as_object_mut()) {
                    (Some(value), _) => tickets[part][&project] = value.clone(),
                    // One that is gone since an earlier run goes from its copy too.
                    (None, Some(all)) => _ = all.shift_remove(&project),
                    _ => {}
                }
            }
        }
        true
    })
}

pub(super) fn put_views(side: &Side, new: Vec<Entry>) -> Result<(), Failure> {
    change(side, |tickets| {
        let Some(views) = tickets["views"].as_array_mut() else {
            return false;
        };
        for (name, view, over) in new {
            match views.iter_mut().find(|v| lists::key(v) == name) {
                None => views.push(view),
                // Two of the projects may follow one view.
                Some(same) if *same == view => {}
                Some(old) if over.as_ref() == Some(&lists::print(List::Views, old)) => *old = view,
                Some(_) => return false,
            }
        }
        true
    })
}

pub(super) fn take(side: &Side, gone: &[(String, String)]) -> Result<(), Failure> {
    change(side, |tickets| {
        for (project, was) in gone {
            if lists::print(List::Tickets, &entry(tickets, project)) != *was {
                continue;
            }
            for part in OWN {
                if let Some(all) = tickets[part].as_object_mut() {
                    all.shift_remove(project);
                }
            }
        }
        true
    })
}

/// Takes the views of `gone` out that no project follows any more.
pub(super) fn take_views(side: &Side, gone: &[(String, String)]) -> Result<(), Failure> {
    change(side, |tickets| {
        let all = tickets["follows"].as_object().into_iter().flatten();
        let all = all.filter_map(|(_, names)| names.as_array()).flatten();
        let kept = all.filter_map(|name| Some(name.as_str()?.to_lowercase()));
        let kept: BTreeSet<String> = kept.collect();
        if let Some(views) = tickets["views"].as_array_mut() {
            views.retain(|view| {
                let own = (lists::key(view), lists::print(List::Views, view));
                kept.contains(&own.0) || !gone.contains(&own)
            });
        }
        true
    })
}
