//! A bot made from a template: its record, its purpose and its rules, worked out whole first and then
//! written together.

use std::path::Path;

use serde_json::{Value, json};

use crate::agents::command::binary;
use crate::agents::permission_modes::{self, READ};
use crate::automations::{rules, scheduler};
use crate::bots::advisor::advises;
use crate::bots::command::shown;
use crate::bots::note::Recorded;
use crate::bots::record::avatar;
use crate::bots::record::create::{self, New};
use crate::bots::templates::catalog;
use crate::bots::templates::needs::{self, Needs};
use crate::bots::{bot_file, note, projects, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// What a template becomes as a bot; nothing is written yet.
pub(crate) struct Plan {
    bot: Value,
    purpose: String,
    fields: Vec<(String, String)>,
    goals: Vec<Value>,
    rules: Vec<Value>,
    /// What an advisor made for a project that has one already says of it.
    kept: Option<String>,
}

/// The fields `template` gives a bot that `given` does not choose itself; its animal is another one
/// while one of `bots` has it.
fn fields(
    call: &Call,
    config: &Value,
    template: &Value,
    given: &New,
    bots: &[Value],
) -> Vec<(String, String)> {
    let mut fields: Vec<(String, String)> = given
        .fields
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    let has = |fields: &[(String, String)], key: &str| fields.iter().any(|(k, _)| k == key);
    for key in ["permissionMode", "avatar", "advisorLines", "advisorMode"] {
        let value = match &template[key] {
            Value::String(text) if key == "avatar" => {
                let name = given.name.or(template["id"].as_str()).unwrap_or_default();
                avatar::free(Some(text), name, &avatar::taken(bots))
            }
            Value::String(text) => text.clone(),
            Value::Number(number) => number.to_string(),
            _ => continue,
        };
        if !has(&fields, key) {
            fields.push((key.to_owned(), value));
        }
    }
    // A template's `read` needs an agent that can be held to it. The person's own choice stands, and is refused.
    if let Some(at) = fields
        .iter()
        .position(|(key, mode)| key == "permissionMode" && mode == READ)
        && !given.fields.iter().any(|(key, _)| *key == "permissionMode")
    {
        let own = |name: &str| given.fields.iter().find(|(key, _)| *key == name);
        let agent = own("agent").map(|(_, agent)| (*agent).to_owned());
        let project = own("project").map(|(_, project)| *project);
        let agent = agent.or_else(|| create::default_agent(call, config, project).ok());
        if agent.is_some_and(|agent| permission_modes::refusal(&agent, Some(READ)).is_some()) {
            fields[at].1 = "ask".to_owned();
        }
    }
    let skills = template["skills"].as_array().into_iter().flatten();
    let skills: Vec<&str> = skills.filter_map(Value::as_str).collect();
    if !skills.is_empty() {
        fields.push(("skills".to_owned(), skills.join(",")));
    }
    let chosen = has(&fields, "agent") || has(&fields, "model");
    if crate::bots::advisor::link::is_advisor(template) && !chosen {
        let project = given.fields.iter().find(|(key, _)| *key == "project");
        let author = create::default_agent(call, config, project.map(|(_, project)| *project));
        fields.extend(reviewer(config, &author.unwrap_or_default()));
    }
    fields
}

/// The agent and model of an advisor, not those its authors run on by default: Claude Code when it is
/// there, as only its rules also keep a session from pushing or approving.
fn reviewer(config: &Value, author: &str) -> Vec<(String, String)> {
    let there = |agent: &str| {
        binary(agent).is_some_and(|(binary, _)| crate::shared::programs::which::on_path(binary))
    };
    let field = |key: &str, value: &str| (key.to_owned(), value.to_owned());
    if author != "claude" {
        return match there("claude") {
            true => vec![field("agent", "claude")],
            false => Vec::new(),
        };
    }
    let own = config["agents"]["claude"]["model"].as_str();
    let model = match own.is_some_and(|model| model.contains("opus")) {
        true => "sonnet",
        false => "opus",
    };
    vec![field("agent", "claude"), field("model", model)]
}

/// What `template` makes with what the person chose, `given`, and the rules of `enable` on; refused when
/// something it needs is missing, with the fix, unless it is connected `later`: an event rule reads
/// nothing until then, and starts with its first look after.
pub(crate) fn plan(
    call: &Call,
    config: &Value,
    template: &Value,
    given: New,
    enable: &[&str],
    later: bool,
) -> Result<Plan, Failure> {
    let text = |key: &str| template[key].as_str().unwrap_or_default();
    let names = catalog::rule_names(template);
    if names.is_empty() && !enable.is_empty() {
        return Err(Failure::usage(format!(
            "{} has no automation rules to enable",
            text("id")
        )));
    }
    if let Some(unknown) = enable.iter().find(|name| !names.contains(name)) {
        let message = format!(
            "{} has no rule {unknown}; it has {}",
            text("id"),
            names.join(", ")
        );
        return Err(Failure::usage(message));
    }
    let project = given.fields.iter().find(|(key, _)| *key == "project");
    let project = project.map(|(_, project)| *project);
    if let Some(project) = project.filter(|p| !p.is_empty()) {
        crate::projects::registry::registered_failure(call, project)?;
    }
    let others = given.fields.iter().find(|(key, _)| *key == "otherProjects");
    let others = others.map_or(Value::Null, |(_, names)| advises::parsed(names));
    for other in others.as_array().into_iter().flatten() {
        let other = other.as_str().unwrap_or_default();
        crate::projects::registry::registered_failure(call, other)?;
    }
    let more = others.as_array().into_iter().flatten();
    let more = more.filter_map(Value::as_str).collect();
    let states = Needs::on(call, project).and(more).of(template);
    // A saved view identifies its tracker even when the chat is in General.
    let waits = later && (project.is_some_and(|p| !p.is_empty()) || call.values.given("view"));
    if let [missing, ..] = needs::missing(&states)[..]
        && !waits
    {
        let message = format!("{} needs {}", text("name"), needs::said(missing));
        return Err(Failure::usage(message).with(json!({"needs": states})));
    }
    let mut fields = fields(call, config, template, &given, &store::list(call)?);
    // An advisor advises its project at once, unless the project has an advisor already.
    let mut kept = None;
    let advises = crate::bots::advisor::link::is_advisor(template)
        && !fields.iter().any(|(k, _)| k == "advises");
    if let Some(project) = project.filter(|p| advises && !p.is_empty()) {
        match crate::bots::advisor::advises::already(call, config, project)? {
            Some(other) => {
                kept = Some(format!(
                    "{project} keeps its advisor {other}; make this one advise it in its settings (Advises)"
                ))
            }
            None => fields.push(("advises".to_owned(), "this".to_owned())),
        }
    }
    let name = given.name.unwrap_or(text("id"));
    let new = New {
        name: Some(name),
        fields: borrowed(&fields),
        ..New::default()
    };
    let bots = store::list(call)?;
    let mut bot = create::record(call, config, &new, &bots)?;
    let mut goals = bot_file::goals(template)?;
    if let Some(goal) = given.goal {
        goals[0]["text"] = json!(crate::bots::goals::line("a goal", goal)?);
    }
    bot["goals"] = json!(goals);
    let purpose = given.purpose.unwrap_or(text("purpose"));
    let purpose = note::checked_purpose(config, purpose)?;

    let here = rules::rules(Path::new(&crate::profile::context::path_of(
        call,
        "automations",
    )))?;
    let mut schedules: std::collections::BTreeMap<String, String> = call
        .values
        .value("schedules")
        .map(serde_json::from_str)
        .transpose()
        .map_err(|_| {
            Failure::usage("--schedules needs a JSON object of rule names and cron expressions")
        })?
        .unwrap_or_default();
    let mut made = Vec::new();
    for (mut rule, short) in catalog::rules_of(template, &bot).into_iter().zip(names) {
        if let Some(schedule) = schedules.remove(short) {
            let field = if rule.get("changes").is_some() {
                "changes"
            } else if rule["when"] == "cron" {
                "cron"
            } else {
                return Err(Failure::usage(format!("{short} has no schedule")));
            };
            rule[field] = json!(schedule);
        }
        rule["enabled"] = json!(enable.contains(&short));
        for rule in on_each(&bot, rule) {
            let name = rule["name"].as_str().unwrap_or_default();
            if rules::position(&here, name).is_some() {
                return Err(Failure::usage(format!(
                    "there is a rule {name} already: name the bot something else"
                )));
            }
            made.push(rules::valid(call, &rule)?);
        }
    }
    if let Some(name) = schedules.keys().next() {
        return Err(Failure::usage(format!("Unknown scheduled rule {name}")));
    }
    Ok(Plan {
        bot,
        purpose,
        fields,
        goals,
        rules: made,
        kept,
    })
}

/// `rule` for the main project of `bot` and, when it waits for a pull request or a ticket there, one like it
/// for each other project.
fn on_each(bot: &Value, rule: Value) -> Vec<Value> {
    let own = ["pr", "ticket"].iter().any(|when| rule["when"] == *when)
        && rule.get("view").is_none()
        && rule.get("savedView").is_none()
        && !advises::review_rule(&rule);
    let others = projects::others(bot).into_iter().filter(|_| own);
    let others: Vec<Value> = others
        .map(|project| {
            let mut other = rule.clone();
            let name = format!("{} {project}", rule["name"].as_str().unwrap_or_default());
            other["name"] = json!(name);
            other["project"] = json!(project);
            other
        })
        .collect();
    std::iter::once(rule).chain(others).collect()
}

fn borrowed(fields: &[(String, String)]) -> Vec<(&str, &str)> {
    fields
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect()
}

impl Plan {
    /// The command that turns on the rules that are off; none when every one is on.
    fn enable_line(&self) -> Option<String> {
        let off = self.rules.iter().filter(|rule| rule["enabled"] != true);
        let each: Vec<String> = off
            .map(|rule| {
                let name = rule["name"].as_str().unwrap_or_default();
                format!("mesa automations enable \"{name}\"")
            })
            .collect();
        (!each.is_empty()).then(|| each.join(" && "))
    }

    /// `data`, the bot, with the rules it comes with and how to turn them on.
    fn with_rules(&self, mut data: Value) -> Value {
        data["rules"] = json!(self.rules);
        data["enable"] = json!(self.enable_line());
        data
    }

    /// What would be written, as data and in words.
    pub fn said(&self) -> (Value, String) {
        let mut bot = self.bot.clone();
        bot["purpose"] = json!(self.purpose);
        let mut data = self.with_rules(bot);
        if let Some(data) = data.as_object_mut() {
            // Drawn again when the bot is made.
            data.shift_remove("id");
        }
        for rule in data["rules"].as_array_mut().into_iter().flatten() {
            crate::automations::monitor::checks::describe(rule, &Value::Null, &Default::default());
        }
        data["made"] = json!(false);
        let text = crate::shared::formats::yaml::write(&data, None);
        (data, text.trim_end().to_owned())
    }

    /// The bot, its note and its rules written: the bot as it is then, that in words, and the receipt of its
    /// note.
    pub fn made(self, call: &Call, config: &Value) -> Result<(Value, String, Recorded), Failure> {
        let new = New {
            name: self.bot["name"].as_str(),
            purpose: Some(&self.purpose),
            fields: borrowed(&self.fields),
            ..New::default()
        };
        let (bot, _, recorded) = create::made(call, config, &new, |bot, _| {
            bot["goals"] = json!(self.goals);
        })?;
        for rule in &self.rules {
            rules::replaced(call, &Value::Null, rule)?;
        }
        let name = bot["name"].as_str().unwrap_or_default().to_owned();
        let data = self.with_rules(shown(config, bot)?);
        let mut text = format!("made bot {name}");
        match (&self.kept, data["advises"].as_array()) {
            (Some(kept), _) => text.push_str(&format!("; {kept}")),
            (None, Some(projects)) if !projects.is_empty() => {
                let names = projects
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|choice| match choice {
                        "this" => data["project"].as_str().unwrap_or_default(),
                        "all" => "all projects",
                        name => name,
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                text.push_str(&format!("; new sessions in {names} ask it for decisions"));
            }
            _ => {}
        }
        if let Some(mode) = data["advisorMode"].as_str() {
            text.push_str(&format!(" (advisor mode: {mode})"));
        }
        match self.enable_line() {
            Some(line) => {
                text.push_str(&format!("; it runs by itself once you turn it on: {line}"))
            }
            None if self.rules.is_empty() => {}
            None => text.push_str("; its rules are on"),
        }
        let on = self.rules.iter().any(|rule| rule["enabled"] == true);
        if let Some(missing) = scheduler::missing(call, on) {
            text.push_str(&format!("\n{missing}"));
        }
        Ok((data, text, recorded))
    }
}
