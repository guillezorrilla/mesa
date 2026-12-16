//! `mesa bots heartbeat` and `mesa bots checkins`: the rules Mesa makes for a bot that works toward
//! its goals by itself, and how each is doing.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::automations::{cron, rules, scheduler};
use crate::bots::cost::{self, Costs};
use crate::bots::{goals, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::sessions::record::store::GENERAL_PROJECT;

/// How often a Heartbeat can come, the default second.
const EVERY: &[(&str, &str)] = &[
    ("30m", "*/30 * * * *"),
    ("1h", "0 * * * *"),
    ("2h", "0 */2 * * *"),
    ("4h", "0 */4 * * *"),
];
const WEEKDAYS: &[&str] = &[
    "sunday",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
];

fn usage(message: impl Into<String>) -> Failure {
    Failure::new("usage", message)
}

/// Whether `text`, the value of `what`, is on.
fn on(text: &str, what: &str) -> Result<bool, Failure> {
    match text {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(usage(format!("{what} is on or off, not {text}"))),
    }
}

/// The preset of `bot` among `rules`.
fn rule_of<'a>(rules: &'a [Value], bot: &Value, preset: &str) -> Option<&'a Value> {
    let own = |r: &&Value| r["bot"] == bot["name"] && r["preset"] == preset;
    rules.iter().find(own)
}

pub(crate) fn heartbeat(call: &Call) -> Result<ExitCode, Failure> {
    let bot = store::get(call, call.arg("name"))?;
    let every = call.values.value("every");
    let cron = if on(call.arg("state"), "a Heartbeat")? {
        let named = |every: &str| EVERY.iter().find(|(name, _)| *name == every);
        let wanted = match every {
            Some(every) => named(every)
                .map(|(_, cron)| (*cron).to_owned())
                .ok_or_else(|| usage(format!("--every is 30m, 1h, 2h or 4h, not {every}")))?,
            None => {
                let rules = rules::of_bot(call, bot["name"].as_str().unwrap_or_default())?;
                let kept = rule_of(&rules, &bot, "heartbeat").and_then(|r| r["cron"].as_str());
                kept.unwrap_or(EVERY[1].1).to_owned()
            }
        };
        Some(wanted)
    } else if every.is_some() {
        return Err(usage("--every goes with on"));
    } else {
        None
    };
    change(call, &bot, &[("heartbeat", cron)])
}

pub(crate) fn checkins(call: &Call) -> Result<ExitCode, Failure> {
    let bot = store::get(call, call.arg("name"))?;
    let mut changes = Vec::new();
    for (preset, cron) in [("daily", "0 9 * * *"), ("monthly", "0 9 1 * *")] {
        if let Some(given) = call.values.value(preset) {
            let cron = on(given, &format!("--{preset}"))?.then(|| cron.to_owned());
            changes.push((preset, cron));
        }
    }
    if let Some(day) = call.values.value("weekly") {
        let cron = match WEEKDAYS.iter().position(|d| *d == day.to_lowercase()) {
            Some(n) => Some(format!("0 9 * * {n}")),
            None if day == "off" => None,
            None => {
                let message = format!("--weekly is a weekday, such as monday, or off, not {day}");
                return Err(usage(message));
            }
        };
        changes.push(("weekly", cron));
    }
    if changes.is_empty() {
        return Err(usage("give --daily, --weekly or --monthly"));
    }
    change(call, &bot, &changes)
}

/// Each preset of `changes` made or changed to its cron, or taken away with none; said with what
/// those turned on will cost.
fn change(
    call: &Call,
    bot: &Value,
    changes: &[(&str, Option<String>)],
) -> Result<ExitCode, Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    if changes.iter().any(|(_, cron)| cron.is_some()) && !goals::any(bot) {
        let message = format!("{name} has no active goal to work toward: give it one first");
        return Err(usage(message));
    }
    let file = crate::profile::context::path_of(call, "automations");
    rules::update(Path::new(&file), |rules| {
        for (preset, cron) in changes {
            let at = rules
                .iter()
                .position(|r| r["bot"] == name && r["preset"] == *preset);
            match (at, cron) {
                (Some(at), Some(cron)) => {
                    rules[at]["cron"] = json!(cron);
                    rules[at]["enabled"] = json!(true);
                }
                (Some(at), None) => {
                    rules.remove(at);
                }
                (None, Some(cron)) => rules.push(json!({
                    "name": rules::preset_name(name, preset),
                    "project": bot["project"].as_str().unwrap_or(GENERAL_PROJECT),
                    "enabled": true,
                    "when": "cron",
                    "cron": cron,
                    "run": "ask",
                    "bot": name,
                    "preset": preset,
                    "guardrail": "allow",
                })),
                (None, None) => {}
            }
        }
        Ok(())
    })?;
    let costs = Costs::load(call).ok();
    let block = block(call, bot, costs.as_ref())?;
    let mut lines: Vec<String> = changes
        .iter()
        .map(|(preset, cron)| match cron {
            Some(_) => format!(
                "{name}'s {preset} is on; {}",
                cost::words(&block[preset]["weeklyCost"])
            ),
            None => format!("{name}'s {preset} is off"),
        })
        .collect();
    if changes.iter().any(|(_, cron)| cron.is_some()) && !scheduler::installed(call)? {
        lines.push("nothing runs until the scheduler is on: mesa automations install".to_owned());
    }
    let data = json!({"bot": name, "proactive": block});
    Ok(say_data(call.json, &data, &lines.join("\n")))
}

/// Each preset of `bot`: on or off, when it comes, its next run, how the last went and what it
/// costs a week.
pub(crate) fn block(call: &Call, bot: &Value, costs: Option<&Costs>) -> Result<Value, Failure> {
    let rules = rules::of_bot(call, bot["name"].as_str().unwrap_or_default())?;
    let file = crate::profile::context::path_of(call, "automationState");
    let ledger = scheduler::ledger(Path::new(&file))?;
    let now = crate::shared::state::now_ms();
    let mut block = Map::new();
    for preset in rules::PRESETS {
        let rule = rule_of(&rules, bot, preset);
        let on = rule.is_some_and(|r| r["enabled"] == true);
        let expression = rule.and_then(|r| r["cron"].as_str());
        let runs = ledger["runs"].as_array().into_iter().flatten().rev();
        let last = runs
            .filter(|r| r["rule"]["bot"] == bot["name"] && r["rule"]["preset"] == *preset)
            .find(|r| r["status"] != "queued" && r["status"] != "pending")
            .map(|r| {
                let at = r.get("endedAt").or(r.get("startedAt"));
                let at = at.unwrap_or(&r["trigger"]["at"]);
                json!({"status": r["status"], "at": at, "reason": r.get("reason")})
            });
        let next = expression
            .filter(|_| on && ledger["installed"] == true)
            .and_then(|expression| cron::next(expression, now))
            .map(crate::shared::state::iso);
        let mut shown = json!({"on": on, "next": next, "last": last});
        match *preset {
            "heartbeat" => {
                let every = EVERY.iter().find(|(_, cron)| Some(*cron) == expression);
                shown["every"] = json!(every.map(|(name, _)| name));
            }
            "weekly" => {
                let day = expression.and_then(|e| e.rsplit(' ').next()?.parse::<usize>().ok());
                shown["weekday"] = json!(day.and_then(|day| WEEKDAYS.get(day)));
            }
            _ => {}
        }
        shown["weeklyCost"] = match (rule, costs) {
            (Some(rule), Some(costs)) => costs.a_week(rule),
            _ => Value::Null,
        };
        block.insert((*preset).to_owned(), shown);
    }
    Ok(Value::Object(block))
}
