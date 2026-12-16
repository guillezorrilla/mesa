//! `mesa bots list`: every bot with what it cost over the last 7 days.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::cost::Costs;
use crate::bots::crew::Crew;
use crate::bots::{fields, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

pub(crate) fn list(call: &Call) -> Result<ExitCode, Failure> {
    let bots = store::list(call)?;
    // A ledger that does not read leaves the costs unknown, and the bots listed.
    let costs = match bots.is_empty() {
        true => None,
        false => Costs::load(call).ok().zip(Crew::load(call).ok()),
    };
    let weeks: Vec<Option<f64>> = bots
        .iter()
        .map(|b| {
            let (costs, crew) = costs.as_ref()?;
            crate::bots::usage::week_usd(costs, crew, b["name"].as_str()?)
        })
        .collect();
    let said: Vec<String> = weeks
        .iter()
        .map(|week| match week {
            Some(usd) => format!("{} in 7 days", crate::shared::js_json::usd(*usd, Some(2))),
            None => String::new(),
        })
        .collect();
    let rows: Vec<Vec<&str>> = bots
        .iter()
        .zip(&said)
        .map(|(b, said)| {
            let text = |key: &str| b[key].as_str();
            vec![
                text("name").unwrap_or_default(),
                text("agent").unwrap_or_default(),
                text("project").unwrap_or("General"),
                text("model").unwrap_or_default(),
                said,
            ]
        })
        .collect();
    let text = if rows.is_empty() {
        "no bots".to_owned()
    } else {
        crate::cli::columns::columns(&rows).join("\n")
    };
    let bots: Vec<Value> = bots
        .into_iter()
        .zip(weeks)
        .map(|(bot, week)| {
            let mut bot = fields::settled(bot);
            bot["cost7dUsd"] = json!(week.map(crate::shared::js_json::number));
            bot
        })
        .collect();
    Ok(say_data(call.json, &json!(bots), &text))
}
