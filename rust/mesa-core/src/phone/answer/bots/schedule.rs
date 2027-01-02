//! A bot's Schedule as the phone reads it: each rule with when it runs next and its last runs, what
//! the bot waits for, and when it looks around (`mesa bots show`, `mesa bots look`).

use serde_json::{Value, json};

use super::{command, name};
use crate::automations::words::when_words;
use crate::bots::crew::Crew;
use crate::bots::goals::proactive::Runs;
use crate::bots::{checks, goals};
use crate::cli::dispatch::Call;

/// The last runs of each rule that are sent.
const RUNS: usize = 5;

pub(super) fn of(call: &Call, bot: &str) -> Result<Value, String> {
    let name = name(call, bot)?;
    let mut bot = command(call, &["bots", "show"], &[&name])?;
    let look = command(call, &["bots", "look"], &[&name])?;
    let runs = Runs::load(call).map_err(|e| e.message)?;
    let crew = Crew::load(call).map_err(|e| e.message)?;
    let paused = bot["paused"].is_object();
    // Without a goal at work its Heartbeat and check-ins wake nothing.
    let aimed = goals::any(&bot);
    let rules = bot["rules"].as_array().into_iter().flatten();
    let rules: Vec<Value> = rules
        .map(|rule| {
            let on = rule["enabled"] == true && (aimed || rule.get("preset").is_none());
            let past = runs.past(|of| of["name"] == rule["name"]).take(RUNS);
            json!({"name": rule["name"], "preset": rule.get("preset"), "on": on,
                "when": when_words(rule),
                "timed": rule["when"] == "cron" || rule.get("changes").is_some(),
                "next": if on { &rule["next"] } else { &Value::Null }, "last": rule["last"],
                "runs": past.map(|run| checks::went(&crew, &name, rule, run)).collect::<Vec<Value>>()})
        })
        .collect();
    Ok(
        json!({"paused": paused, "installed": runs.ledger["installed"] == true, "aimed": aimed,
        "rules": rules, "waits": bot["waits"].take(),
        "look": {"every": look["every"], "weekdays": look["weekdays"], "last": look["last"],
            "next": look["next"]}}),
    )
}
