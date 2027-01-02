//! The profile's `bot-groups.yaml`: each group's name, its members by id, its lead and its page of
//! shared rules.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::round::Team;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::*;

const HEADER: &str = "Mesa bot groups: change them with mesa bots groups set.";
pub(crate) const NAME_CHARS: usize = 40;
const TITLE_CHARS: usize = 60;
/// Every turn of every member starts with the rules, so they are one short page.
pub(crate) const RULES_CHARS: usize = 2_000;
const MEMBERS: std::ops::RangeInclusive<usize> = 2..=5;

fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("bot-groups.yaml")
}

fn schema() -> S {
    List(Box::new(obj(vec![
        ("id", filled(200)),
        ("name", filled(200)),
        ("members", List(Box::new(filled(200)))),
        ("lead", filled(200)),
        ("rules", opt(text())),
        // Of a team (bots/team), each bot's role by its id, and what all of it may spend in a week.
        ("team", opt(record(filled(200)))),
        ("budgetUsdPerWeek", opt(num(0.0, f64::MAX))),
        // Who answers a post that names nobody: all of them, else the lead.
        ("replies", opt(Enum(&["everyone"]))),
        // Its chats after the first, whose id has no number (`chat_id`).
        (
            "chats",
            opt(List(Box::new(obj(vec![
                ("n", num(2.0, f64::MAX)),
                ("at", text()),
                ("title", opt(text())),
            ])))),
        ),
    ])))
}

pub(crate) fn list(call: &Call) -> Result<Vec<Value>, Failure> {
    crate::shared::formats::yaml_list::read(&file(call), &schema())
}

/// The id of chat `n` of the group `id`: each chat has its own messages, turns and sessions.
fn chat_id(id: &str, n: &Value) -> String {
    format!("{id}~{n}")
}

/// The group a chat's `id` is of.
pub(crate) fn group_of(id: &str) -> &str {
    id.split_once('~').map_or(id, |(group, _)| group)
}

fn position(groups: &[Value], named: &str) -> Result<usize, Failure> {
    let lower = js_trim(named).to_lowercase();
    let is = |g: &Value| {
        g["id"] == named
            || g["name"]
                .as_str()
                .is_some_and(|n| n.to_lowercase() == lower)
    };
    groups.iter().position(is).ok_or_else(|| {
        Failure::new(
            "not_found",
            format!("no group {named}; see mesa bots groups"),
        )
    })
}

/// The group with the name or the id `named`; with the id of one of its later chats, the group under
/// that id, so that its log, its turns and its sessions are that chat's.
pub(crate) fn get(call: &Call, named: &str) -> Result<Value, Failure> {
    let groups = list(call)?;
    if let Ok(at) = position(&groups, named) {
        return Ok(groups[at].clone());
    }
    let group = &groups[position(&groups, group_of(named))?];
    chats(group)
        .into_iter()
        .find(|chat| chat["id"] == named)
        .ok_or_else(|| Failure::new("not_found", format!("no chat {named} in {}", group["name"])))
}

/// `group` once for each of its chats, under that chat's id, the first one first.
pub(crate) fn chats(group: &Value) -> Vec<Value> {
    let id = group_of(group["id"].as_str().unwrap_or_default());
    let as_chat = |id: String| {
        let mut chat = group.clone();
        chat["id"] = json!(id);
        chat
    };
    let later = group["chats"].as_array().into_iter().flatten();
    std::iter::once(as_chat(id.to_owned()))
        .chain(later.map(|chat| as_chat(chat_id(id, &chat["n"]))))
        .collect()
}

/// Each chat of `group` as a list shows it: its id, its title once something was said, and its start.
pub(crate) fn chat_rows(group: &Value) -> Vec<Value> {
    let id = group_of(group["id"].as_str().unwrap_or_default());
    let later = group["chats"].as_array().into_iter().flatten();
    std::iter::once(json!({"id": id, "title": null, "at": null}))
        .chain(later.map(|chat| {
            json!({"id": chat_id(id, &chat["n"]), "title": chat.get("title"), "at": chat["at"]})
        }))
        .collect()
}

/// A new chat of the group `of`: the group under its id.
pub(crate) fn start_chat(call: &Call, of: &str) -> Result<Value, Failure> {
    let (group, n) = update(call, |groups| {
        let at = position(groups, group_of(of))?;
        let chats = groups[at]["chats"].as_array().cloned().unwrap_or_default();
        let last = chats.iter().filter_map(|chat| chat["n"].as_u64()).max();
        let n = json!(last.unwrap_or(1) + 1);
        let chat = json!({"n": n, "at": crate::shared::state::now_iso()});
        groups[at]["chats"] = chats.into_iter().chain([chat]).collect();
        Ok((groups[at].clone(), n))
    })?;
    get(call, &chat_id(group["id"].as_str().unwrap_or_default(), &n))
}

/// Names the chat `group` is under by what was said first in it, when it has no title yet.
pub(crate) fn title_chat(call: &Call, group: &Value, text: &str) -> Result<(), Failure> {
    let id = group["id"].as_str().unwrap_or_default();
    let Some((base, _)) = id.split_once('~') else {
        return Ok(());
    };
    let first = text.lines().next().unwrap_or_default();
    let title = crate::shared::text::untrusted::short(first, TITLE_CHARS);
    update(call, |groups| {
        let at = position(groups, base)?;
        let chats = groups[at]["chats"].as_array_mut().into_iter().flatten();
        for chat in
            chats.filter(|chat| chat_id(base, &chat["n"]) == id && chat.get("title").is_none())
        {
            chat["title"] = json!(title.as_deref().unwrap_or("Chat"));
        }
        Ok(())
    })
}

pub(crate) fn update<T>(
    call: &Call,
    change: impl FnOnce(&mut Vec<Value>) -> Result<T, Failure>,
) -> Result<T, Failure> {
    crate::shared::formats::yaml_list::update(&file(call), &schema(), HEADER, change)
}

/// Whether the bot `id` is in a team of `groups`.
pub(crate) fn in_team(groups: &[Value], id: &Value) -> bool {
    let has = |g: &Value| g["members"].as_array().is_some_and(|m| m.contains(id));
    groups.iter().any(|g| g.get("team").is_some() && has(g))
}

/// Whether one group of `groups` has both the bots `a` and `b`, by id.
pub(crate) fn share(groups: &[Value], a: &Value, b: &Value) -> bool {
    let has = |g: &Value, id: &Value| g["members"].as_array().is_some_and(|m| m.contains(id));
    groups.iter().any(|g| has(g, a) && has(g, b))
}

/// The name of the lead of the team both the bots `a` and `b` are in, when it is neither of them.
pub(crate) fn lead_of(call: &Call, a: &Value, b: &Value) -> Result<Option<String>, Failure> {
    let mut groups = list(call)?;
    groups
        .retain(|g| g.get("team").is_some() && share(std::slice::from_ref(g), &a["id"], &b["id"]));
    let bots = crate::bots::store::list(call)?;
    let lead = groups.first().and_then(|g| {
        let team = team(g, &bots);
        let lead = team.lead.clone();
        (a["id"] != *lead && b["id"] != *lead).then(|| team.name(&lead).to_owned())
    });
    Ok(lead)
}

/// The members of `group` that are still bots, and its lead: the first of them when that was removed.
pub(crate) fn team(group: &Value, bots: &[Value]) -> Team {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let members: Vec<(String, String)> = group["members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| crate::bots::store::by_id(bots, id))
        .map(|bot| (text(&bot["id"]), text(&bot["name"])))
        .collect();
    let lead = text(&group["lead"]);
    let lead = match members.iter().any(|(id, _)| *id == lead) {
        true => lead,
        false => members
            .first()
            .map(|(id, _)| id.clone())
            .unwrap_or_default(),
    };
    Team { members, lead }
}

/// `name` as a group's, unless another of `groups` than `own` has it.
fn named(groups: &[Value], own: &Value, name: &str) -> Result<String, Failure> {
    let name = crate::shared::text::one_line::one_line(name);
    let name = js_trim(&name).to_owned();
    if name.is_empty() || name.chars().count() > NAME_CHARS {
        return Err(Failure::usage(format!(
            "a group's name has 1 to {NAME_CHARS} characters"
        )));
    }
    match position(groups, &name) {
        Ok(at) if groups[at]["id"] != *own => Err(Failure::usage(format!(
            "there is a group named {name} already"
        ))),
        _ => Ok(name),
    }
}

/// Refused when one of the bots `ids` is kept to its projects and another of them is not of those: all
/// of a group read all that is said in it.
pub(crate) fn together(bots: &[Value], ids: &[Value]) -> Result<(), Failure> {
    let members = || {
        ids.iter()
            .filter_map(|id| crate::bots::store::by_id(bots, id))
    };
    for own in members() {
        for other in members().filter(|other| other["id"] != own["id"]) {
            crate::bots::crew::guard::may_reach(own, other)?;
        }
    }
    Ok(())
}

/// `name` as a new group has it, unless there is one named so.
pub(crate) fn free_name(call: &Call, name: &str) -> Result<String, Failure> {
    named(&list(call)?, &Value::Null, name)
}

/// The ids of the bots `names`, a comma-separated list: 2 to 5 of them.
fn members(bots: &[Value], names: &str) -> Result<Vec<Value>, Failure> {
    let mut ids: Vec<Value> = Vec::new();
    for name in crate::tasks::create::comma_list(names) {
        let at = crate::bots::store::position(bots, &name)
            .ok_or_else(|| crate::bots::store::unknown(&name))?;
        if !ids.contains(&bots[at]["id"]) {
            ids.push(bots[at]["id"].clone());
        }
    }
    match MEMBERS.contains(&ids.len()) {
        true => together(bots, &ids).map(|()| ids),
        false => Err(Failure::usage(format!(
            "a group has {} to {} bots, not {}",
            MEMBERS.start(),
            MEMBERS.end(),
            ids.len()
        ))),
    }
}

fn rules(text: &str) -> Result<Option<Value>, Failure> {
    let text = js_trim(text);
    match text.chars().count() {
        0 => Ok(None),
        n if n > RULES_CHARS => Err(Failure::usage(format!(
            "the shared rules have at most {RULES_CHARS} characters, not {n}"
        ))),
        _ => Ok(Some(json!(text))),
    }
}

/// A new group from the words of a command, its lead the first of `names` when none is given; `more` is
/// what a team keeps on it.
pub(crate) fn create(
    call: &Call,
    name: &str,
    names: &str,
    lead: Option<&str>,
    page: &str,
    more: &Value,
) -> Result<Value, Failure> {
    let bots = crate::bots::store::list(call)?;
    let crew = crate::bots::crew::Crew::load(call)?;
    update(call, |groups| {
        // A removed group's sessions keep its id, and its work would show in another under it.
        let gone = crew.group_chats().map(|id| json!({"id": group_of(id)}));
        let ever: Vec<Value> = groups.iter().cloned().chain(gone).collect();
        let n = crate::shared::formats::yaml_list::next_number(&ever, 'g');
        let mut group = json!({"id": format!("g{n}"), "name": named(groups, &Value::Null, name)?,
            "members": members(&bots, names)?});
        group["lead"] = group["members"][0].clone();
        if let Some(lead) = lead {
            put(&mut group, &bots, "lead", lead)?;
        }
        put(&mut group, &bots, "rules", page)?;
        for (key, value) in more.as_object().into_iter().flatten() {
            if !value.is_null() {
                group[key] = value.clone();
            }
        }
        groups.push(group.clone());
        Ok(group)
    })
}

fn put(group: &mut Value, bots: &[Value], key: &str, value: &str) -> Result<(), Failure> {
    match key {
        "lead" => {
            let at = crate::bots::store::position(bots, value)
                .ok_or_else(|| crate::bots::store::unknown(value))?;
            let id = &bots[at]["id"];
            if !group["members"].as_array().is_some_and(|m| m.contains(id)) {
                return Err(Failure::usage(format!(
                    "{value} is not in the group, so it cannot lead it"
                )));
            }
            group["lead"] = id.clone();
        }
        "members" => {
            let ids = members(bots, value)?;
            // A lead that leaves is followed by the first of those who stay.
            if !ids.contains(&group["lead"]) {
                group["lead"] = ids[0].clone();
            }
            group["members"] = json!(ids);
        }
        "rules" => match rules(value)? {
            Some(page) => group["rules"] = page,
            None => {
                if let Some(group) = group.as_object_mut() {
                    group.shift_remove("rules");
                }
            }
        },
        "budget" => {
            let usd = value.parse::<f64>().ok();
            let usd = usd.filter(|usd| usd.is_finite() && *usd >= 0.0);
            let usd = usd.ok_or_else(|| {
                Failure::usage(format!("budget is dollars a week, 0 for none, not {value}"))
            })?;
            group["budgetUsdPerWeek"] = json!(usd);
        }
        "replies" => match value {
            "everyone" => group["replies"] = json!(value),
            "lead" => {
                if let Some(group) = group.as_object_mut() {
                    group.shift_remove("replies");
                }
            }
            _ => {
                return Err(Failure::usage(format!(
                    "replies is lead or everyone, not {value}"
                )));
            }
        },
        _ => {
            let message = format!("set name, lead, members, rules, budget or replies, not {key}");
            return Err(Failure::usage(message));
        }
    }
    Ok(())
}

/// `key` of the group `of` set to `value`: the group as it is then.
pub(crate) fn set(call: &Call, of: &str, key: &str, value: &str) -> Result<Value, Failure> {
    let bots = crate::bots::store::list(call)?;
    update(call, |groups| {
        let at = position(groups, of)?;
        if key == "name" {
            let name = named(groups, &groups[at]["id"], value)?;
            groups[at]["name"] = json!(name);
        } else {
            put(&mut groups[at], &bots, key, value)?;
        }
        Ok(groups[at].clone())
    })
}

pub(crate) fn remove(call: &Call, of: &str) -> Result<Value, Failure> {
    update(call, |groups| {
        let at = position(groups, of)?;
        Ok(groups.remove(at))
    })
}
