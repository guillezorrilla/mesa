//! `mesa bots groups`: the groups, one with what was said in it, and what the person does with one. All
//! of it is the person's (bots/crew/guard.rs): a member takes part by its turns alone.

use std::process::ExitCode;

use serde_json::{Value, json};

use super::round::{self, Team};
use super::{log, store, turns};
use crate::bots::store as bots;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, add_warning, say_data};
use crate::shared::formats::schema::js_trim;

/// How many messages a look at a group gives, the newest, unless it asks for another number.
const SHOWN: usize = 200;
const TEXT_CHARS: usize = 8_000;
/// How much of its last message a list of the groups gives.
const LAST_CHARS: usize = 120;

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    match call.name.as_str() {
        "bots groups" => list(call),
        "bots groups show" => show(call),
        "bots groups create" => {
            crate::profile::managed::rules::on("bots.enabled")?;
            let flag = |name: &str| call.values.value(name);
            let (lead, rules) = (flag("lead"), flag("rules").unwrap_or_default());
            let made = store::create(
                call,
                call.arg("name"),
                call.flag("members"),
                lead,
                rules,
                &Value::Null,
            )?;
            said(call, &made, "made")
        }
        "bots groups set" => {
            let now = store::set(call, call.arg("group"), call.arg("key"), call.arg("value"))?;
            said(call, &now, "changed")
        }
        "bots groups remove" => remove(call),
        "bots groups chat" => {
            let chat = store::start_chat(call, call.arg("group"))?;
            said(call, &chat, "started a new chat in")
        }
        "bots groups post" => post(call),
        "bots groups stop" => {
            let group = store::get(call, call.arg("group"))?;
            let bot = call.values.value("bot");
            let (stopped, warnings) = turns::stop(call, &group, bot)?;
            let mut data = json!({"group": group["id"], "stopped": stopped});
            let mut text = format!("stopped {stopped} turns in {}", name(&group));
            add_warning(&mut data, &mut text, joined(&warnings));
            Ok(say_data(call.json, &data, &text))
        }
        _ => turns::go(call),
    }
}

fn name(group: &Value) -> &str {
    group["name"].as_str().unwrap_or_default()
}

fn joined(warnings: &[String]) -> Option<String> {
    (!warnings.is_empty()).then(|| warnings.join("; "))
}

/// `group` with its bots by name, as they are called now.
fn named(group: &Value, team: &Team) -> Value {
    let names: Vec<&str> = team.members.iter().map(|(_, name)| name.as_str()).collect();
    let lead = (!names.is_empty()).then(|| team.name(&team.lead));
    let id = group["id"].as_str().unwrap_or_default();
    json!({"id": store::group_of(id), "chat": id, "chats": store::chat_rows(group),
        "name": group["name"], "members": names, "lead": lead,
        "replies": group["replies"].as_str().unwrap_or("lead"),
        "rules": group.get("rules"), "budgetUsdPerWeek": group.get("budgetUsdPerWeek"),
        "team": group.get("team").is_some(), "roles": roles(group, team)})
}

/// What each bot of a team is in it, by the bot's name; of another group nothing.
fn roles(group: &Value, team: &Team) -> Value {
    let role = |(id, name): &(String, String)| Some((name.clone(), group["team"].get(id)?.clone()));
    Value::Object(team.members.iter().filter_map(role).collect())
}

fn said(call: &Call, group: &Value, what: &str) -> Result<ExitCode, Failure> {
    let team = store::team(group, &bots::list(call)?);
    let text = format!(
        "{what} {} ({})",
        name(group),
        group["id"].as_str().unwrap_or_default()
    );
    Ok(say_data(call.json, &named(group, &team), &text))
}

/// The turns of `state` not over yet, each with its bot by name.
fn open(state: &Value, team: &Team) -> Vec<Value> {
    let turns = state["turns"].as_array().into_iter().flatten();
    let row = |turn: &Value| {
        json!({"bot": team.name(turn["bot"].as_str().unwrap_or_default()), "state": turn["state"],
            "at": turn.get("at"), "session": turn.get("session")})
    };
    turns.filter(|turn| round::is_open(turn)).map(row).collect()
}

fn list(call: &Call) -> Result<ExitCode, Failure> {
    let all = bots::list(call)?;
    let mut rows = Vec::new();
    for group in store::list(call)? {
        let team = store::team(&group, &all);
        let mut row = named(&group, &team);
        let (mut turns, mut last) = (Vec::new(), Value::Null);
        for chat in store::chats(&group) {
            let state = log::read(call, &chat)?;
            turns.extend(open(&state, &team));
            let newest = state["messages"].as_array().and_then(|all| all.last());
            if let Some(said) = newest.filter(|m| m["at"].as_str() > last["at"].as_str()) {
                let from = said["from"].as_str().unwrap_or_default();
                let text = said["text"].as_str().unwrap_or_default();
                last = json!({"at": said["at"], "chat": chat["id"],
                    "text": crate::shared::text::untrusted::short(text, LAST_CHARS),
                    "bot": team.members.iter().find(|(id, _)| id == from).map(|(_, name)| name)});
            }
        }
        row["open"] = json!(turns);
        row["lastAt"] = last["at"].clone();
        row["last"] = last;
        rows.push(row);
    }
    let line = |row: &Value| {
        let members: Vec<&str> = row["members"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        format!(
            "{}  {}  {}",
            row["id"].as_str().unwrap_or_default(),
            name(row),
            members.join(", ")
        )
    };
    let text = match rows.is_empty() {
        true => "no groups".to_owned(),
        false => rows.iter().map(line).collect::<Vec<_>>().join("\n"),
    };
    Ok(say_data(call.json, &json!({"groups": rows}), &text))
}

fn show(call: &Call) -> Result<ExitCode, Failure> {
    let group = store::get(call, call.arg("group"))?;
    let bots = bots::list(call)?;
    let team = store::team(&group, &bots);
    let state = turns::settled(call, &group)?;
    let all = state["messages"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let count = match call.values.value("count") {
        None => SHOWN,
        Some(text) => (text.parse().ok().filter(|n| *n > 0))
            .ok_or_else(|| Failure::usage(format!("--count is a whole number, not {text}")))?,
    };
    let more = all.len() > count;
    let messages: Vec<Value> = all[all.len().saturating_sub(count)..]
        .iter()
        .map(|message| {
            let mut message = message.clone();
            let from = message["from"].as_str().unwrap_or_default().to_owned();
            if from != "person" && from != "mesa" {
                message["bot"] = json!(team.name(&from));
                message["from"] = json!("bot");
            }
            for to in message["to"].as_array_mut().into_iter().flatten() {
                if to != "everyone" {
                    *to = json!(team.name(to.as_str().unwrap_or_default()));
                }
            }
            message
        })
        .collect();
    let mut data = named(&group, &team);
    data["open"] = json!(open(&state, &team));
    data["link"] = json!(crate::bots::link::of(call, "bot-group", &group["id"]));
    let members: Vec<&Value> = (team.members.iter())
        .filter_map(|(id, _)| bots::by_id(&bots, &json!(id)))
        .collect();
    let work = crate::bots::items::view::group::of(call, &group, &members)?;
    // With the older messages left out, what happened between those is too; what happened before a
    // later chat was started is not of it.
    let started = store::chat_rows(&group)
        .into_iter()
        .find(|chat| chat["id"] == group["id"])
        .and_then(|chat| chat["at"].as_str().map(str::to_owned));
    let first = messages.first().filter(|_| more);
    let since = first.and_then(|m| m["at"].as_str()).or(started.as_deref());
    let since = since.unwrap_or_default();
    data["more"] = json!(more);
    let shown = |e: &&Value| e["at"].as_str().is_some_and(|at| at >= since);
    data["activity"] = work.activity.iter().filter(shown).cloned().collect();
    data["items"] = json!(work.items);
    data["messages"] = json!(messages);
    let line = |m: &Value| {
        let who = m["bot"].as_str().or(m["from"].as_str()).unwrap_or_default();
        format!("{who}: {}", m["text"].as_str().unwrap_or_default())
    };
    let text = match messages.is_empty() {
        true => format!("nothing was said in {} yet", name(&group)),
        false => messages.iter().map(line).collect::<Vec<_>>().join("\n\n"),
    };
    Ok(say_data(call.json, &data, &text))
}

fn post(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::managed::rules::on("bots.enabled")?;
    let text = js_trim(call.arg("text"));
    match text.chars().count() {
        0 => return Err(Failure::usage("nothing to post: the text is empty")),
        n if n > TEXT_CHARS => {
            let message = format!("a post has at most {TEXT_CHARS} characters, not {n}");
            return Err(Failure::usage(message));
        }
        _ => {}
    }
    let group = store::get(call, call.arg("group"))?;
    let team = store::team(&group, &bots::list(call)?);
    if team.members.len() < 2 {
        let message = format!(
            "{} has fewer than 2 bots left: add one with mesa bots groups set",
            name(&group)
        );
        return Err(Failure::usage(message));
    }
    let mut to = Vec::new();
    for asked in crate::tasks::create::comma_list(call.values.value("to").unwrap_or_default()) {
        let asked = asked.trim_start_matches('@');
        if asked == "everyone" {
            to = round::EVERYONE.to_vec();
            break;
        }
        let member = |(_, name): &&(String, String)| name.eq_ignore_ascii_case(asked);
        let (id, _) = (team.members.iter().find(member))
            .ok_or_else(|| Failure::usage(format!("{asked} is not in {}", name(&group))))?;
        if !to.contains(&id.as_str()) {
            to.push(id);
        }
    }
    if to.is_empty() && group["replies"] == "everyone" {
        to = round::EVERYONE.to_vec();
    }
    store::title_chat(call, &group, text)?;
    let waits = log::change(call, &group, |state| {
        round::post(state, &team, &to, text);
        open(state, &team)
    })?;
    turns::begin(call, &group);
    let data = json!({"group": group["id"], "open": waits});
    Ok(say_data(
        call.json,
        &data,
        &format!("posted in {}", name(&group)),
    ))
}

/// The group gone, with what was said in it; its members' chats are archived and their bots stay.
fn remove(call: &Call) -> Result<ExitCode, Failure> {
    let group = store::get(call, store::group_of(call.arg("group")))?;
    let warnings = removed(call, &group)?;
    let mut data = json!({"group": group["id"], "removed": true});
    let mut text = format!("removed {}", name(&group));
    add_warning(&mut data, &mut text, joined(&warnings));
    Ok(say_data(call.json, &data, &text))
}

/// `group` gone: what of it is still there.
pub(crate) fn removed(call: &Call, group: &Value) -> Result<Vec<String>, Failure> {
    let chats = store::chats(group);
    let mut warnings = Vec::new();
    for chat in &chats {
        warnings.extend(turns::stop(call, chat, None)?.1);
    }
    let crew = crate::bots::crew::Crew::load(call)?;
    let of = |r: &Value| chats.iter().any(|chat| chat["id"] == r["botGroup"]);
    let own = |r: &&Value| of(r) && r.get("archivedAt").is_none();
    for id in crew.records().filter(own).filter_map(|r| r["id"].as_str()) {
        if let Err(failure) = crate::sessions::ops::archived(call, id) {
            warnings.push(format!("chat {id} is still there: {}", failure.message));
        }
    }
    store::remove(call, group["id"].as_str().unwrap_or_default())?;
    for chat in &chats {
        log::remove(call, chat)?;
    }
    Ok(warnings)
}
