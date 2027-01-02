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

/// Whether `text`, the value of `what`, is on.
fn on(text: &str, what: &str) -> Result<bool, Failure> {
    match text {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(Failure::usage(format!("{what} is on or off, not {text}"))),
    }
}

/// The preset of `bot` among `rules`.
fn rule_of<'a>(rules: &'a [Value], bot: &Value, preset: &str) -> Option<&'a Value> {
    let own = |r: &&Value| r["bot"] == bot["name"] && r["preset"] == preset;
    rules.iter().find(own)
}

/// What `cron` is as the choice of `preset`: whether it is `on`, when it comes, and that in the
/// words it was chosen by.
pub(crate) fn choice(preset: &str, cron: &str, on: bool) -> Value {
    let mut choice = json!({"on": on, "cron": cron});
    match preset {
        "heartbeat" => choice["every"] = every_of(Some(cron)),
        "weekly" => choice["weekday"] = weekday_of(Some(cron)),
        _ => {}
    }
    choice
}

fn every_of(cron: Option<&str>) -> Value {
    let every = EVERY
        .iter()
        .find(|(_, expression)| Some(*expression) == cron);
    json!(every.map(|(name, _)| name))
}

fn weekday_of(cron: Option<&str>) -> Value {
    let day = cron.and_then(|e| e.rsplit(' ').next()?.parse::<usize>().ok());
    json!(day.and_then(|day| WEEKDAYS.get(day)))
}

/// The choices of the `presets` of `bot` now: null for one with no rule.
pub(crate) fn choices<'a>(
    call: &Call,
    bot: &Value,
    presets: impl Iterator<Item = &'a str>,
) -> Result<Map<String, Value>, Failure> {
    let rules = rules::of_bot(call, bot["name"].as_str().unwrap_or_default())?;
    let of = |preset: &str| {
        let rule = rule_of(&rules, bot, preset)?;
        Some(choice(
            preset,
            rule["cron"].as_str()?,
            rule["enabled"] == true,
        ))
    };
    Ok(presets
        .map(|preset| (preset.to_owned(), of(preset).unwrap_or_default()))
        .collect())
}

pub(crate) fn heartbeat(call: &Call) -> Result<ExitCode, Failure> {
    let bot = store::get(call, call.arg("name"))?;
    let chosen = heartbeat_choice(call, &bot, call.arg("state"), true)?;
    change(call, &bot, &chosen)
}

/// The Heartbeat `state`, `on` or `off`, and `--every` ask for; a rule that is there but switched off
/// unless `enabled`.
pub(crate) fn heartbeat_choice(
    call: &Call,
    bot: &Value,
    state: &str,
    enabled: bool,
) -> Result<Map<String, Value>, Failure> {
    let every = call.values.value("every");
    let cron = if on(state, "a Heartbeat")? {
        let named = |every: &str| EVERY.iter().find(|(name, _)| *name == every);
        let wanted = match every {
            Some(every) => named(every)
                .map(|(_, cron)| (*cron).to_owned())
                .ok_or_else(|| {
                    Failure::usage(format!("--every is 30m, 1h, 2h or 4h, not {every}"))
                })?,
            None => {
                let rules = rules::of_bot(call, bot["name"].as_str().unwrap_or_default())?;
                let kept = rule_of(&rules, bot, "heartbeat").and_then(|r| r["cron"].as_str());
                kept.unwrap_or(EVERY[1].1).to_owned()
            }
        };
        Some(wanted)
    } else if every.is_some() {
        return Err(Failure::usage("--every goes with on"));
    } else {
        None
    };
    let chosen = cron.map(|cron| choice("heartbeat", &cron, enabled));
    Ok(Map::from_iter([(
        "heartbeat".to_owned(),
        chosen.unwrap_or_default(),
    )]))
}

pub(crate) fn checkins(call: &Call) -> Result<ExitCode, Failure> {
    let bot = store::get(call, call.arg("name"))?;
    change(call, &bot, &checkin_choices(call, true)?)
}

/// The check-ins `--daily`, `--weekly` and `--monthly` ask for; their rules there but switched off
/// unless `enabled`.
pub(crate) fn checkin_choices(call: &Call, enabled: bool) -> Result<Map<String, Value>, Failure> {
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
                return Err(Failure::usage(message));
            }
        };
        changes.push(("weekly", cron));
    }
    if changes.is_empty() {
        return Err(Failure::usage("give --daily, --weekly or --monthly"));
    }
    let chosen = changes.into_iter().map(|(preset, cron)| {
        let chosen = cron.map(|cron| choice(preset, &cron, enabled));
        (preset.to_owned(), chosen.unwrap_or_default())
    });
    Ok(chosen.collect())
}

/// Whether one of `choices` is on.
pub(crate) fn any_on(choices: &Map<String, Value>) -> bool {
    choices.values().any(|choice| choice["on"] == true)
}

/// The rule that is the `preset` of `bot`, coming at `cron`.
pub(crate) fn rule(bot: &Value, preset: &str, cron: &Value) -> Value {
    let name = bot["name"].as_str().unwrap_or_default();
    json!({
        "name": rules::preset_name(name, preset),
        "project": bot["project"].as_str().unwrap_or(GENERAL_PROJECT),
        "enabled": true,
        "when": "cron",
        "cron": cron,
        "run": "ask",
        "bot": name,
        "preset": preset,
        "guardrail": "allow",
    })
}

/// Each preset of `choices` made or changed to what is chosen, or taken away with null; one turned
/// on needs a goal.
pub(crate) fn put(call: &Call, bot: &Value, choices: &Map<String, Value>) -> Result<(), Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    if any_on(choices) {
        goals::needed(bot)?;
    }
    let file = crate::profile::context::path_of(call, "automations");
    rules::update(Path::new(&file), |rules| {
        for (preset, choice) in choices {
            let at = rules
                .iter()
                .position(|r| r["bot"] == name && r["preset"] == preset.as_str());
            match (at, choice.get("cron")) {
                (Some(at), Some(cron)) => {
                    rules[at]["cron"] = cron.clone();
                    rules[at]["enabled"] = choice["on"].clone();
                }
                (Some(at), None) => {
                    rules.remove(at);
                }
                (None, Some(cron)) => {
                    let mut rule = rule(bot, preset, cron);
                    rule["enabled"] = choice["on"].clone();
                    rules.push(rule);
                }
                (None, None) => {}
            }
        }
        Ok(())
    })
}

/// `put`, said with what those turned on will cost.
fn change(call: &Call, bot: &Value, choices: &Map<String, Value>) -> Result<ExitCode, Failure> {
    put(call, bot, choices)?;
    let name = bot["name"].as_str().unwrap_or_default();
    let costs = Costs::of_wakes(call).ok();
    let block = block(call, bot, costs.as_ref())?;
    let mut lines: Vec<String> = choices
        .iter()
        .map(|(preset, choice)| match choice["on"] == true {
            true => format!(
                "{name}'s {preset} is on; {}",
                cost::words(&block[preset]["weeklyCost"])
            ),
            false => format!("{name}'s {preset} is off"),
        })
        .collect();
    if any_on(choices) {
        lines.extend(scheduler::missing(call, true));
    }
    let data = json!({"bot": name, "proactive": block});
    Ok(say_data(call.json, &data, &lines.join("\n")))
}

/// When a bot's rules run, read from the scheduler's ledger.
pub(crate) struct Runs {
    pub(crate) ledger: Map<String, Value>,
    now: i64,
}

impl Runs {
    pub(crate) fn load(call: &Call) -> Result<Runs, Failure> {
        let file = crate::profile::context::path_of(call, "automationState");
        Ok(Runs {
            ledger: scheduler::ledger(Path::new(&file))?,
            now: crate::shared::state::now_ms(),
        })
    }

    /// How the last run of the rule `of` finds went, one still to run left out.
    pub(crate) fn last(&self, of: impl Fn(&Value) -> bool) -> Option<Value> {
        self.last_run(of).map(Self::went)
    }

    pub(crate) fn last_run(&self, of: impl Fn(&Value) -> bool) -> Option<&Value> {
        self.past(of).next()
    }

    /// The runs of the rule `of` finds, the newest first, those still to run left out.
    pub(crate) fn past(&self, of: impl Fn(&Value) -> bool) -> impl Iterator<Item = &Value> {
        let runs = self.ledger["runs"].as_array().into_iter().flatten().rev();
        runs.filter(move |r| of(&r["rule"]) && r["status"] != "queued" && r["status"] != "pending")
    }

    pub(crate) fn went(run: &Value) -> Value {
        let at = run.get("endedAt").or(run.get("startedAt"));
        let at = at.unwrap_or(&run["trigger"]["at"]);
        json!({"status": run["status"], "at": at, "reason": run.get("reason")})
    }

    /// When `rule` of `bot` comes next: none for one that is off or waits for an event, and while the
    /// bot is paused.
    pub(crate) fn next(&self, bot: &Value, rule: &Value) -> Option<String> {
        let on = rule["enabled"] == true
            && self.ledger["installed"] == true
            && !crate::bots::store::is_paused(bot);
        let next = cron::next(rule["cron"].as_str().filter(|_| on)?, self.now)?;
        Some(crate::shared::state::iso(next))
    }
}

/// Each preset of `bot`: on or off, when it comes, its next run, how the last went and what it
/// costs a week.
pub(crate) fn block(call: &Call, bot: &Value, costs: Option<&Costs>) -> Result<Value, Failure> {
    let rules = rules::of_bot(call, bot["name"].as_str().unwrap_or_default())?;
    let runs = Runs::load(call)?;
    let mut block = Map::new();
    for preset in rules::PRESETS {
        let rule = rule_of(&rules, bot, preset);
        let on = rule.is_some_and(|r| r["enabled"] == true);
        let expression = rule.and_then(|r| r["cron"].as_str());
        let last = runs.last(|r| r["bot"] == bot["name"] && r["preset"] == *preset);
        let mut shown =
            json!({"on": on, "next": rule.and_then(|rule| runs.next(bot, rule)), "last": last});
        match *preset {
            "heartbeat" => shown["every"] = every_of(expression),
            "weekly" => shown["weekday"] = weekday_of(expression),
            _ => {}
        }
        shown["weeklyCost"] = match (rule, costs) {
            (Some(rule), Some(costs)) => costs.a_week(rule, bot),
            _ => Value::Null,
        };
        block.insert((*preset).to_owned(), shown);
    }
    Ok(Value::Object(block))
}
