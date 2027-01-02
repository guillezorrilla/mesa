//! `mesa bots create <name> --like <bot>`: a bot for other projects with the purpose, the settings and the
//! rules of one there is, its rules off. Its memory, goals, chats, items and Slack channels stay its own,
//! and so does who may ask it.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::automations::rules;
use crate::bots::command::shown;
use crate::bots::record::create::{self, New};
use crate::bots::{note, projects, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// The settings that go along, as `mesa bots set` names them.
const SETTINGS: &[&str] = &[
    "agent",
    "model",
    "effort",
    "permissionMode",
    "usesWorkers",
    "workerModel",
    "workerEffort",
    "maxWorkers",
    "skills",
    "branchPrefix",
    "budgetUsdPerWeek",
    "staleDays",
    "showInSessions",
    "muted",
    "notices",
    "advisor",
    "advisorChecks",
    "advisorMode",
    "advisorLines",
];

/// The settings of `bot` that `given` does not choose itself.
fn settings(bot: &Value, given: &New) -> Vec<(String, String)> {
    let has = |key: &str| given.fields.iter().any(|(k, _)| *k == key);
    let text = |value: &Value| match value {
        Value::String(text) => text.clone(),
        Value::Array(all) => {
            let all: Vec<&str> = all.iter().filter_map(Value::as_str).collect();
            all.join(",")
        }
        other => other.to_string(),
    };
    // A model is its agent's.
    let agent = given.fields.iter().find(|(key, _)| *key == "agent");
    let other = agent.is_some_and(|(_, agent)| bot["agent"] != *agent);
    let models = ["model", "effort", "workerModel", "workerEffort"];
    let keys = SETTINGS.iter().filter(|key| !has(key));
    let keys = keys.filter(|key| !(other && models.contains(key)));
    let mut settings: Vec<(String, String)> = keys
        .filter_map(|key| Some(((*key).to_owned(), text(bot.get(*key)?))))
        .collect();
    // No kind at all is a choice, and an empty value would clear it.
    for (_, none) in settings
        .iter_mut()
        .filter(|(k, v)| k == "notices" && v.is_empty())
    {
        *none = "none".to_owned();
    }
    let off = bot["asksOff"].as_array().into_iter().flatten();
    settings.extend(off.filter_map(Value::as_str).map(|place| {
        let key = match place {
            "all" => "asks".to_owned(),
            place => format!("asks.{place}"),
        };
        (key, "off".to_owned())
    }));
    if projects::only(bot) && has("project") && !has("onlyProjects") {
        settings.push(("onlyProjects".to_owned(), "true".to_owned()));
    }
    settings
}

/// `rule` of `was` as one of `bot`, off, or why it cannot be: each project of `was` is the one in the same
/// place of `bot`'s.
fn moved(was: &Value, bot: &Value, rule: &Value) -> Result<Value, String> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let (old, new) = (text(&was["name"]), text(&bot["name"]));
    let mut rule = rule.clone();
    rule["bot"] = json!(new);
    rule["enabled"] = json!(false);
    let said = text(&rule["name"]);
    let mut name = match said.strip_prefix(&format!("{old} ")) {
        Some(rest) => format!("{new} {rest}"),
        None => format!("{new} {said}"),
    };
    if let Some(view) = rule["savedView"].as_str() {
        return Err(format!("it watches the saved view {view}"));
    }
    let on = text(&rule["project"]);
    let general = crate::sessions::record::store::GENERAL_PROJECT;
    if !crate::bots::advisor::advises::review_rule(&rule) {
        let at = projects::of(was).iter().position(|p| *p == on);
        let at = match at {
            Some(at) => at,
            // One of no project has its rules in General.
            None if projects::of(was).is_empty() && on == general => 0,
            None => {
                return Err(format!(
                    "it is for {on}, which is not one of {old}'s projects"
                ));
            }
        };
        let to = match projects::of(bot).get(at) {
            Some(to) => (*to).to_owned(),
            None if at == 0 => general.to_owned(),
            None => return Err(format!("it is for {on}, and {new} has no project for it")),
        };
        if let Some(start) = name.strip_suffix(&format!(" {on}")) {
            name = format!("{start} {to}");
        }
        rule["project"] = json!(to);
    }
    rule["name"] = json!(name);
    // The channels are the other bot's Slack connection.
    if let Some(monitor) = rule.get_mut("monitor") {
        let rows = match monitor.get_mut("sources") {
            Some(Value::Array(rows)) => rows.iter_mut().collect(),
            _ => vec![monitor],
        };
        for row in rows {
            row.as_object_mut().map(|row| row.shift_remove("channel"));
        }
    }
    Ok(rule)
}

/// The rules of `was` as `bot` gets them, and those it does not with why.
fn rules_for(call: &Call, was: &Value, bot: &Value) -> Result<(Vec<Value>, Vec<String>), Failure> {
    let file = crate::profile::context::path_of(call, "automations");
    let mut all = rules::rules(Path::new(&file))?;
    let (mut made, mut skipped) = (Vec::new(), Vec::new());
    for rule in rules::of_bot(call, was["name"].as_str().unwrap_or_default())? {
        let next = moved(was, bot, &rule).and_then(|next| {
            let name = next["name"].as_str().unwrap_or_default();
            if rules::position(&all, name).is_some() {
                return Err(format!("there is a rule {name} already"));
            }
            rules::valid(call, &next).map_err(|refused| refused.message)
        });
        match next {
            Ok(next) => {
                all.push(next.clone());
                made.push(next);
            }
            Err(why) => skipped.push(format!(
                "{}: {why}",
                rule["name"].as_str().unwrap_or_default()
            )),
        }
    }
    Ok((made, skipped))
}

pub(crate) fn create(call: &Call, config: &Value, like: &str) -> Result<ExitCode, Failure> {
    for flag in ["template", "goal", "purpose"] {
        if call.values.given(flag) {
            return Err(Failure::usage(format!("--like does not go with --{flag}")));
        }
    }
    let name = call.one("name");
    let name = name.ok_or_else(|| Failure::usage("give the new bot a name"))?;
    let was = store::get(call, like)?;
    // A note there already has the memory of another bot.
    note::refuse_taken(config, name)?;
    let body = note::body(config, was["name"].as_str().unwrap_or_default())?;
    let given = New::given(call, Some(name));
    let settings = settings(&was, &given);
    let settings = settings.iter().map(|(k, v)| (k.as_str(), v.as_str()));
    let new = New {
        purpose: Some(note::text::purpose(&body)),
        fields: given.fields.iter().copied().chain(settings).collect(),
        ..given
    };
    let bot = create::record(call, config, &new, &store::list(call)?)?;
    let off = was.get("appsOff");
    let (rules, skipped) = rules_for(call, &was, &bot)?;
    let (bot, _, recorded) = create::made(call, config, &new, |bot, _| {
        if let Some(off) = off {
            bot["appsOff"] = off.clone();
        }
    })?;
    for rule in &rules {
        rules::replaced(call, &Value::Null, rule)?;
    }
    let mut data = shown(config, bot)?;
    let mut text = format!(
        "made bot {name} like {}: its purpose, its settings and {} of its rules, each off",
        was["name"].as_str().unwrap_or_default(),
        rules.len()
    );
    for skipped in &skipped {
        text.push_str(&format!("\nleft out {skipped}"));
    }
    data["rules"] = json!(rules);
    data["skipped"] = json!(skipped);
    Ok(crate::receipts::write::recorded(
        call.json, data, &text, recorded,
    ))
}
