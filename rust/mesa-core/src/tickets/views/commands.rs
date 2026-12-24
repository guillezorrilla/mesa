//! The commands over tickets.yaml alone (tickets/views.rs): the views followed, renamed and removed, a
//! project's tracker, prompt and defaults, and the fields panels show.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};
use crate::tickets::views::{
    checked_view, defaults_of, described, list_mut, not_found_view, project, provider_name,
    provider_of, read, read_views, record_mut, same, str_of, tracker_of, update, view_at,
};

/// The commands over tickets.yaml alone.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    match call.name.as_str() {
        "tickets" => listed(call),
        "tickets views" => {
            let tickets = match read(call).expect("INFALLIBLE: read always answers") {
                Ok(t) => t,
                Err(code) => return Some(code),
            };
            let mut rows = Vec::new();
            let mut lines = Vec::new();
            for view in tickets["views"].as_array().into_iter().flatten() {
                let name = str_of(&view["name"]);
                let following: Vec<&str> = tickets["follows"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(_, names)| {
                        names.as_array().is_some_and(|n| {
                            n.iter().any(|x| x.as_str().is_some_and(|x| same(x, name)))
                        })
                    })
                    .map(|(p, _)| p.as_str())
                    .collect();
                let mut row = described(view);
                let line = format!("{name}: {}", str_of(&row["describe"]));
                lines.push(if following.is_empty() {
                    line
                } else {
                    format!("{line} (followed by {})", following.join(", "))
                });
                row["following"] = json!(following);
                rows.push(row);
            }
            let text = if lines.is_empty() {
                "No ticket views.".into()
            } else {
                lines.join("\n")
            };
            Some(say_data(json, &Value::Array(rows), &text))
        }
        "tickets views rename" => {
            let (name, to) = (call.arg("name"), call.arg("to"));
            let done = update(call, |tickets| {
                let Some(at) = view_at(tickets, name) else {
                    return Err(not_found_view(json, name));
                };
                let found = tickets["views"][at].clone();
                let mut input = found.clone();
                input["name"] = json!(to);
                let renamed = match checked_view(&input) {
                    Ok(renamed) => renamed,
                    Err(message) => return Err(usage_error(json, &message)),
                };
                let renamed = str_of(&renamed["name"]).to_owned();
                let taken = list_mut(&mut tickets["views"])
                    .iter()
                    .enumerate()
                    .any(|(i, v)| i != at && v["name"].as_str().is_some_and(|n| same(n, &renamed)));
                if taken {
                    let message = format!("ticket view {renamed} already exists");
                    return Err(usage_error(json, &message));
                }
                let old = str_of(&found["name"]).to_owned();
                for names in record_mut(&mut tickets["follows"]).values_mut() {
                    for n in list_mut(names) {
                        if n.as_str().is_some_and(|n| same(n, &old)) {
                            *n = json!(renamed);
                        }
                    }
                }
                tickets["views"][at]["name"] = json!(renamed);
                Ok(tickets["views"][at].clone())
            });
            settle(done, |view| {
                let said = format!("Renamed {name} to {}", str_of(&view["name"]));
                say_data(json, &described(&view), &said)
            })
        }
        "tickets views remove" => {
            let name = call.arg("name");
            let done = update(call, |tickets| {
                let Some(at) = view_at(tickets, name) else {
                    return Err(not_found_view(json, name));
                };
                let removed = list_mut(&mut tickets["views"]).remove(at);
                let gone = str_of(&removed["name"]).to_owned();
                let follows = record_mut(&mut tickets["follows"]);
                let mut kept_follows = Map::new();
                for (key, names) in std::mem::take(follows) {
                    let kept: Vec<Value> = names
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|n| !n.as_str().is_some_and(|n| same(n, &gone)))
                        .cloned()
                        .collect();
                    if !kept.is_empty() {
                        kept_follows.insert(key, Value::Array(kept));
                    }
                }
                *follows = kept_follows;
                Ok(removed)
            });
            settle(done, |view| {
                let said = format!("Removed {}", str_of(&view["name"]));
                say_data(json, &view, &said)
            })
        }
        "tickets follow" => {
            let (name, wanted) = (call.arg("project"), call.arg("view"));
            let key = match project(call, name) {
                Ok(key) => key,
                Err(code) => return Some(code),
            };
            let done = update(call, |tickets| {
                let Some(at) = view_at(tickets, wanted) else {
                    return Err(not_found_view(json, wanted));
                };
                let view = tickets["views"][at].clone();
                let (provider, view_name) = (str_of(&view["provider"]), str_of(&view["name"]));
                if let Some(tracker) = tracker_of(tickets, key)
                    && tracker != provider
                {
                    let message = format!(
                        "{key} tracks work in {}, and {view_name} is a {} view; see mesa tickets tracker",
                        provider_name(&tracker),
                        provider_name(provider)
                    );
                    return Err(usage_error(json, &message));
                }
                let follows = record_mut(&mut tickets["follows"]);
                let mut names = follows.get(key).cloned().unwrap_or(json!([]));
                let list = list_mut(&mut names);
                if !list
                    .iter()
                    .any(|n| n.as_str().is_some_and(|n| same(n, view_name)))
                {
                    list.push(json!(view_name));
                }
                follows.insert(key.to_owned(), names.clone());
                Ok(names)
            });
            settle(done, |names| following(json, key, names))
        }
        "tickets unfollow" => {
            let (name, wanted) = (call.arg("project"), call.arg("view"));
            let key = match project(call, name) {
                Ok(key) => key,
                Err(code) => return Some(code),
            };
            let done = update(call, |tickets| {
                let follows = record_mut(&mut tickets["follows"]);
                let names: Vec<Value> = follows
                    .get(key)
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|n| !n.as_str().is_some_and(|n| same(n, wanted)))
                    .collect();
                if names.is_empty() {
                    follows.remove(key);
                } else {
                    follows.insert(key.to_owned(), Value::Array(names.clone()));
                }
                Ok(Value::Array(names))
            });
            settle(done, |names| following(json, key, names))
        }
        "tickets tracker" => {
            let name = call.arg("project");
            let given = call.one("provider").filter(|p| !p.is_empty());
            let (key, tracker) = match given {
                Some(id) => {
                    let tracker = match provider_of(json, id) {
                        Ok(t) => t,
                        Err(code) => return Some(code),
                    };
                    let key = match project(call, name) {
                        Ok(key) => key,
                        Err(code) => return Some(code),
                    };
                    let done = update(call, |tickets| {
                        tickets["trackers"][key] = json!(tracker);
                        Ok(())
                    });
                    if let Err(code) = done {
                        return Some(code);
                    }
                    (key, Some(tracker.to_owned()))
                }
                None => {
                    let key = match project(call, name) {
                        Ok(key) => key,
                        Err(code) => return Some(code),
                    };
                    let tickets = match read(call).expect("INFALLIBLE: read always answers") {
                        Ok(t) => t,
                        Err(code) => return Some(code),
                    };
                    (key, tracker_of(&tickets, key))
                }
            };
            let text = match &tracker {
                Some(t) => format!("{key} tracks work in {t}"),
                None => format!("{key} has no tracker yet; see mesa tickets tracker {key} jira"),
            };
            Some(say_data(
                json,
                &json!({"project": key, "tracker": tracker}),
                &text,
            ))
        }
        "tickets defaults" => {
            let name = call.arg("project");
            let start = call.values.value("start");
            if start.is_some_and(|s| s != "worktree" && s != "checkout") {
                return Some(usage_error(json, "--start is worktree or checkout"));
            }
            let kind = match crate::sources::imports::kind_of(call)? {
                Ok(kind) => kind,
                Err(code) => return Some(code),
            };
            let mut change = Map::new();
            for flag in ["notes", "assign", "progress"] {
                match call.values.value(flag) {
                    None => {}
                    Some("on") => drop(change.insert(flag.into(), json!(true))),
                    Some("off") => drop(change.insert(flag.into(), json!(false))),
                    Some(_) => {
                        return Some(usage_error(json, &format!("--{flag} is on or off")));
                    }
                }
            }
            if let Some(start) = start {
                change.insert("start".into(), json!(start));
            }
            if let Some(kind) = kind {
                change.insert("kind".into(), json!(kind));
            }
            let set = if change.is_empty() {
                let tickets = match read(call).expect("INFALLIBLE: read always answers") {
                    Ok(t) => t,
                    Err(code) => return Some(code),
                };
                if let Err(code) = project(call, name) {
                    return Some(code);
                }
                tickets["defaults"][name].clone()
            } else {
                let key = match project(call, name) {
                    Ok(key) => key,
                    Err(code) => return Some(code),
                };
                let done = update(call, |tickets| {
                    let defaults = record_mut(&mut tickets["defaults"]);
                    let mut next = defaults.get(key).cloned().unwrap_or(json!({}));
                    for (k, v) in &change {
                        next[k] = v.clone();
                    }
                    defaults.insert(key.to_owned(), next.clone());
                    Ok(next)
                });
                match done {
                    Ok(next) => next,
                    Err(code) => return Some(code),
                }
            };
            let data = defaults_of(&json!({"defaults": {name: set}}), name);
            let on = |k: &str| if data[k] == true { "on" } else { "off" };
            let place = if data["start"] == "worktree" {
                "a new worktree"
            } else {
                "the main checkout"
            };
            let text = format!(
                "notes {}, assign {}, progress {}, start in {place} as {}",
                on("notes"),
                on("assign"),
                on("progress"),
                str_of(&data["kind"])
            );
            Some(say_data(json, &data, &text))
        }
        "tickets prompt" => {
            let clear = call.values.given("clear");
            let given_project = call.values.value("project");
            if call.one("name").is_some() == clear {
                return Some(usage_error(json, "name a saved prompt, or pass --clear"));
            }
            let prompt = if clear {
                None
            } else {
                let name = call.arg("name");
                if let Err(code) = crate::profile::config::loaded(call) {
                    return Some(code);
                }
                let file = crate::profile::context::path_of(call, "prompts");
                let Some(saved) = crate::profile::prompts::list(std::path::Path::new(&file)) else {
                    return Some(
                        crate::profile::fresh::unread(std::path::Path::new(&file)).answer(json),
                    );
                };
                let Some(found) = saved
                    .iter()
                    .find(|p| p["name"].as_str().is_some_and(|n| same(n, name)))
                else {
                    let message = format!("no saved prompt {name}; see mesa prompts");
                    return Some(fail(json, "not_found", &message));
                };
                Some(str_of(&found["name"]).to_owned())
            };
            let key = match given_project {
                None => None,
                Some(p) => match project(call, p) {
                    Ok(key) => Some(key),
                    Err(code) => return Some(code),
                },
            };
            let done = update(call, |tickets| {
                let (map, at) = match key {
                    None => (record_mut(tickets), "prompt"),
                    Some(key) => (record_mut(&mut tickets["prompts"]), key),
                };
                match &prompt {
                    None => drop(map.remove(at)),
                    Some(p) => drop(map.insert(at.to_owned(), json!(p))),
                }
                Ok(())
            });
            if let Err(code) = done {
                return Some(code);
            }
            let scope = key.unwrap_or("the profile");
            let text = match &prompt {
                Some(p) => format!("Ticket prompt for {scope}: {p}"),
                None => format!("Cleared {scope}'s ticket prompt"),
            };
            Some(say_data(
                json,
                &json!({"project": key, "prompt": prompt}),
                &text,
            ))
        }
        // INFALLIBLE: profile_paths sends only the names above here.
        _ => None,
    }
}

/// `tickets.list` up to its first read of a tracker: a project with no tracker, or following none
/// of its views; the tracker's own read (tickets/service.rs) when there are views to read.
pub fn listed(call: &Call) -> Option<ExitCode> {
    let key = match project(call, call.arg("project")) {
        Ok(key) => key,
        Err(code) => return Some(code),
    };
    let tickets = match read(call).expect("INFALLIBLE: read always answers") {
        Ok(t) => t,
        Err(code) => return Some(code),
    };
    let (tracker, followed) = read_views(&tickets, key);
    if tracker.is_some() && !followed.is_empty() {
        return crate::tickets::service::answer(call);
    }
    let data = json!({
        "project": key,
        "tracker": tracker,
        "prompt": tickets["prompts"].get(key).or(tickets.get("prompt")),
        "projectPrompt": tickets["prompts"].get(key),
        "defaults": defaults_of(&tickets, key),
        "views": [],
        "tickets": [],
    });
    let text = format!("{key} follows no ticket views; see mesa tickets follow");
    Some(say_data(call.json, &data, &text))
}

/// `setFields`'s write: the fields every ticket panel shows, none for only its own.
pub fn set_fields(call: &Call, chosen: Vec<Value>) -> Option<ExitCode> {
    let done = update(call, |tickets| {
        tickets["fields"] = Value::Array(chosen.clone());
        Ok(())
    });
    if let Err(code) = done {
        return Some(code);
    }
    let names: Vec<&str> = chosen.iter().filter_map(|f| f["name"].as_str()).collect();
    let text = if names.is_empty() {
        "Ticket panels show only their own fields".into()
    } else {
        format!("Ticket panels show {}", names.join(", "))
    };
    Some(say_data(call.json, &Value::Array(chosen), &text))
}

/// `store.add`: a checked view added, unless its name is taken.
pub fn add(call: &Call, view: &Value) -> Option<ExitCode> {
    let json = call.json;
    let added = match checked_view(view) {
        Ok(added) => added,
        Err(message) => return Some(usage_error(json, &message)),
    };
    let name = str_of(&added["name"]).to_owned();
    let done = update(call, |tickets| {
        if view_at(tickets, &name).is_some() {
            let message = format!("ticket view {name} already exists");
            return Err(usage_error(json, &message));
        }
        list_mut(&mut tickets["views"]).push(added.clone());
        Ok(())
    });
    if let Err(code) = done {
        return Some(code);
    }
    let data = described(&added);
    let said = format!("Added {name}: {}", str_of(&data["describe"]));
    Some(say_data(json, &data, &said))
}

fn following(json: bool, key: &str, names: Value) -> ExitCode {
    let list: Vec<&str> = names
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let text = if list.is_empty() {
        format!("{key} follows no ticket views")
    } else {
        format!("{key} follows {}", list.join(", "))
    };
    say_data(json, &json!({"project": key, "following": names}), &text)
}

/// An update's answer: its refusal, or `then` on its result.
fn settle<R>(done: Result<R, ExitCode>, then: impl FnOnce(R) -> ExitCode) -> Option<ExitCode> {
    Some(done.map_or_else(|code| code, then))
}
