//! `mesa bots usage`: what a bot's Home sessions, its workers and the runs of its rules used, summed
//! over the usage ledger, which is the only count there is.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::cost::Costs;
use crate::bots::crew::Crew;
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::formats::js_json::{number_text, usd};
use crate::usage::summary::{by_model, totals};

const DAY_MS: i64 = 86_400_000;

/// When the last `days` local days began, today among them.
pub(crate) fn since(days: i64) -> i64 {
    let now = crate::shared::state::now_ms();
    crate::shared::local_time::day_number(now)
        .and_then(|today| crate::shared::local_time::midnight(today - (days - 1)))
        .unwrap_or(now - days * DAY_MS)
}

/// What the bot `name` cost over the last 7 days: none when none of it has a known price.
pub(crate) fn week_usd(costs: &Costs, crew: &Crew, name: &str) -> Option<f64> {
    let rows = costs.rows_of(&crew.all(name), since(7));
    totals(&rows, &[])["estimatedCostUsd"].as_f64()
}

/// Whether `bot` has spent what its `budgetUsdPerWeek` allows over the last 7 days, or its team all that
/// it shares.
pub(crate) fn over_budget(call: &Call, bot: &Value) -> Result<bool, Failure> {
    let limit = |of: &Value| of["budgetUsdPerWeek"].as_f64().filter(|b| *b > 0.0);
    let mut groups = crate::bots::groups::store::list(call)?;
    groups.retain(|g| {
        limit(g).is_some()
            && g["members"]
                .as_array()
                .is_some_and(|m| m.contains(&bot["id"]))
    });
    if limit(bot).is_none() && groups.is_empty() {
        return Ok(false);
    }
    let (costs, crew) = (Costs::fresh(call)?, Crew::load(call)?);
    let spent = |bot: &Value| {
        let name = bot["name"].as_str().unwrap_or_default();
        week_usd(&costs, &crew, name).unwrap_or_default()
    };
    if limit(bot).is_some_and(|budget| spent(bot) >= budget) {
        return Ok(true);
    }
    let bots = store::list(call)?;
    Ok(groups.iter().any(|group| {
        let members = group["members"].as_array().into_iter().flatten();
        let members = members.filter_map(|id| store::by_id(&bots, id));
        limit(group).is_some_and(|budget| members.map(spent).sum::<f64>() >= budget)
    }))
}

/// What a bot like `new` may cost in a week: what those of `bots` on the same agent and model did, on
/// average. None when none of them has a known cost.
pub(crate) fn like(costs: &Costs, crew: &Crew, bots: &[Value], new: &Value) -> Option<f64> {
    let same = |b: &&Value| {
        ["agent", "model"]
            .iter()
            .all(|key| b.get(*key) == new.get(*key))
    };
    let weeks: Vec<f64> = bots
        .iter()
        .filter(same)
        .filter_map(|bot| week_usd(costs, crew, bot["name"].as_str()?))
        .filter(|usd| *usd > 0.0)
        .collect();
    (!weeks.is_empty()).then(|| weeks.iter().sum::<f64>() / weeks.len() as f64)
}

pub(crate) fn usage(call: &Call) -> Result<ExitCode, Failure> {
    let bot = store::get(call, call.arg("name"))?;
    let name = bot["name"].as_str().unwrap_or_default();
    let days = match call.values.value("days").unwrap_or("7") {
        "1" => 1,
        "7" => 7,
        "30" => 30,
        other => {
            let message = format!("--days is 1, 7 or 30, not {other}");
            return Err(Failure::usage(message));
        }
    };
    let costs = Costs::fresh(call)?;
    let crew = Crew::load(call)?;
    let (sessions, from) = (crew.all(name), since(days));
    let rows = costs.rows_of(&sessions, from);
    let last = costs.rows_of(&sessions, i64::MIN);
    let last = last.iter().map(|r| r.at.as_str()).max();
    let turns: usize = sessions
        .iter()
        .map(|id| {
            costs
                .prompts(id)
                .into_iter()
                .filter(|at| *at >= from)
                .count()
        })
        .sum();
    let total = totals(&rows, &[]);
    let data = json!({
        "bot": name,
        "days": days,
        "input": total["input"],
        "output": total["output"],
        "cacheRead": total["cacheRead"],
        "cacheWrite": total["cacheWrite"],
        "estimatedCostUsd": total["estimatedCostUsd"],
        // Its sessions with usage of no known price, which the cost leaves out.
        "excluded": total["excluded"],
        "turns": turns,
        "lastUsed": last,
        "models": by_model(&rows),
    });
    let count = |value: &Value| value.as_f64().map_or("?".to_owned(), number_text);
    let price = |value: &Value| match value.as_f64() {
        Some(cost) => usd(cost, Some(2)),
        None => "cost unknown".to_owned(),
    };
    let line = |what: &str, t: &Value| {
        format!(
            "{what}: {}, {} input, {} output, {} cache read, {} cache write",
            price(&t["estimatedCostUsd"]),
            count(&t["input"]),
            count(&t["output"]),
            count(&t["cacheRead"]),
            count(&t["cacheWrite"]),
        )
    };
    let mut lines = vec![
        line(&format!("{name}, last {days} days"), &total),
        format!("{turns} turns, last used {}", last.unwrap_or("never")),
    ];
    let models = data["models"].as_array().into_iter().flatten();
    lines.extend(models.map(|m| line(m["model"].as_str().unwrap_or_default(), &m["totals"])));
    Ok(say_data(call.json, &data, &lines.join("\n")))
}
