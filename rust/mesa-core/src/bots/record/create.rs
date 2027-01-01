//! A new bot: its record and its note, made together by `mesa bots create`, from a template, by a
//! proposal the person applied, and by an import.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::command::{shown, taken, words};
use crate::bots::crew::{self, Crew};
use crate::bots::note::{self, Change, Recorded};
use crate::bots::record::{avatar, fields, name};
use crate::bots::{goals, projects, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// What a new bot is made with.
#[derive(Default)]
pub(crate) struct New<'a> {
    /// None for one made from its goal.
    pub name: Option<&'a str>,
    /// Its first standing goal.
    pub goal: Option<&'a str>,
    pub purpose: Option<&'a str>,
    /// Its other fields, as `mesa bots set` takes them.
    pub fields: Vec<(&'a str, &'a str)>,
}

/// The flags of `mesa bots create` that are fields of the bot, each with the field.
const FLAGS: &[(&str, &str)] = &[
    ("avatar", "avatar"),
    ("project", "project"),
    ("other-projects", "otherProjects"),
    ("only-projects", "onlyProjects"),
    ("agent", "agent"),
    ("model", "model"),
    ("effort", "effort"),
    ("advises", "advises"),
    ("overview", "overview"),
];

impl<'a> New<'a> {
    /// What the flags of `call` say, for the bot `name`.
    pub fn given(call: &'a Call, name: Option<&'a str>) -> New<'a> {
        let flag = |flag: &'a str| call.values.value(flag);
        New {
            name,
            goal: flag("goal"),
            purpose: flag("purpose"),
            fields: FLAGS
                .iter()
                .filter_map(|(f, field)| Some((*field, flag(f)?)))
                .collect(),
        }
    }
}

/// The agent a new bot runs on with none given: its project's, else the profile's, when a bot
/// can run on it.
pub(crate) fn default_agent(
    call: &Call,
    config: &Value,
    project: Option<&str>,
) -> Result<String, Failure> {
    let own = match project.filter(|p| !p.is_empty()) {
        Some(project) => {
            let dir = crate::receipts::record_scope::project_path(call, project)?;
            crate::projects::registry::project_full(&dir)?["agent"].clone()
        }
        None => Value::Null,
    };
    let agent = own.as_str().or(config["defaultAgent"].as_str());
    let agent = agent.filter(|a| crate::profile::config::AGENTS.contains(a));
    Ok(agent.unwrap_or("claude").to_owned())
}

/// The record of the bot `new` beside `bots`, checked as a whole.
pub(crate) fn record(
    call: &Call,
    config: &Value,
    new: &New,
    bots: &[Value],
) -> Result<Value, Failure> {
    let field = |key: &str| new.fields.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    let name = match (new.name, new.goal) {
        (Some(name), _) => name.to_owned(),
        (None, Some(goal)) => name::from_goal(goal, bots),
        (None, None) => {
            let message = "give the bot a name, or a goal to name it after (--goal)";
            return Err(Failure::usage(message));
        }
    };
    if store::position(bots, &name).is_some() {
        return Err(taken(&name));
    }
    let id = crate::shared::state::uuid().ok_or_else(|| Failure::internal("no random id"))?;
    let mut bot = json!({"id": id});
    fields::put(&mut bot, "name", &name)?;
    if field("agent").is_none() {
        let agent = default_agent(call, config, field("project"))?;
        fields::put(&mut bot, "agent", &agent)?;
    }
    for (key, value) in &new.fields {
        fields::put(&mut bot, key, value)?;
    }
    projects::settle(&mut bot);
    // One made for several projects is kept to them, unless the person says otherwise.
    if field("onlyProjects").is_none() && !projects::others(&bot).is_empty() {
        bot["onlyProjects"] = json!(true);
    }
    if bot.get("avatar").is_none() {
        let taken = avatar::taken(bots);
        let taken: Vec<&str> = taken.iter().map(String::as_str).collect();
        bot["avatar"] = json!(avatar::pick(&name, &taken));
    }
    if let Some(goal) = new.goal {
        goals::change(&mut bot, |goals| goals::add(goals, goal, "active"))?;
    }
    fields::check(call, &bot)?;
    Ok(bot)
}

/// The bot `new` made: its record, whether its note was there already, and the receipt. `more`
/// changes the record and the note before they are written.
pub(crate) fn made(
    call: &Call,
    config: &Value,
    new: &New,
    more: impl FnOnce(&mut Value, &mut String),
) -> Result<(Value, bool, Recorded), Failure> {
    let purpose = new
        .purpose
        .map(|text| note::checked_purpose(config, text))
        .transpose()?;
    store::update(call, |bots| {
        let mut bot = record(call, config, new, bots)?;
        let name = words(&bot["name"]);
        let kept = note::exists(config, &name);
        let of = Change {
            bot: &name,
            renamed: None,
            said: &format!("Made bot {name}"),
        };
        let ((), recorded) = note::change(call, config, &of, |body| {
            if let Some(purpose) = &purpose {
                note::text::set_purpose(body, purpose);
            }
            // One that knows what it is for needs no first chat about it.
            if note::text::purpose(body).is_empty() {
                bot["setup"] = json!("pending");
            }
            more(&mut bot, body);
            Ok(())
        })?;
        bots.push(bot.clone());
        Ok((bot, kept, recorded))
    })
}

pub(crate) fn create(call: &Call) -> Result<ExitCode, Failure> {
    let config = crate::profile::config::opened(call)?;
    crew::refuse_from_a_bot(&Crew::load(call)?, "making a bot")?;
    let like = call.values.value("like");
    if let Some(id) = call.values.value("template").filter(|_| like.is_none()) {
        return crate::bots::templates::command::create(call, &config, id);
    }
    if let Some(flag) = [
        "enable",
        "dry-run",
        "advises",
        "advisor-mode",
        "view",
        "watch",
        "schedules",
        "update-tickets",
        "sources",
        "channel",
    ]
    .iter()
    .find(|f| call.values.given(f))
    {
        let message = format!("--{flag} goes with --template");
        return Err(Failure::usage(message));
    }
    if let Some(like) = like {
        return crate::bots::record::like::create(call, &config, like);
    }
    let new = New::given(call, call.one("name"));
    let (bot, kept, recorded) = made(call, &config, &new, |_, _| {})?;
    let data = shown(&config, bot)?;
    let (name, path) = (words(&data["name"]), words(&data["note"]));
    let mut text = if kept {
        format!("made bot {name}; it keeps the memory in {path}, which was there already")
    } else {
        format!("made bot {name}; its purpose and memory are in {path}")
    };
    if let Some(missing) = crate::automations::scheduler::missing(call, false) {
        text.push_str(&format!("\n{missing}"));
    }
    Ok(crate::receipts::write::recorded(
        call.json, data, &text, recorded,
    ))
}
