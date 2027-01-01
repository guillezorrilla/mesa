//! `mesa bots list`: every bot with what it cost over the last 7 days and what of it waits on the
//! person.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::advisor::store as advice;
use crate::bots::cost::Costs;
use crate::bots::crew::{Crew, guard};
use crate::bots::items::view::View;
use crate::bots::proposals::store as proposals;
use crate::bots::record::fields;
use crate::bots::{items, projects, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

/// Open proposals of `bot` and questions left by it as an advisor that wait on the person. Of a
/// pull request reviewed again only the last review waits.
pub(crate) fn to_settle<'a>(
    bot: &'a Value,
    proposals: &'a [Value],
    advice: &'a [Value],
) -> impl Iterator<Item = &'a Value> {
    let open = proposals.iter().filter(|p| p["bot"] == bot["id"]);
    let left = advice.iter().enumerate().filter(|(at, entry)| {
        let same = |e: &Value| e["pr"] == entry["pr"] && e["project"] == entry["project"];
        entry["advisor"] == bot["id"]
            && advice::needs_person(entry)
            && !(entry["pr"].is_number() && advice[at + 1..].iter().any(same))
    });
    open.chain(left.map(|(_, entry)| entry))
}

/// What `item_view::glance` says of each of `bots`; None when the items do not read, which leaves
/// the bots listed.
fn glances(call: &Call, bots: &[Value]) -> Option<Vec<(Value, Vec<Value>)>> {
    let view = View::still(call).ok()?;
    let (proposals, advice) = (proposals::open(call).ok()?, advice::list_all(call).ok()?);
    let of = |bot| items::view::glance(&view, bot, to_settle(bot, &proposals, &advice).count());
    Some(bots.iter().map(of).collect())
}

/// The registered projects, when an advisor of `bots` advises any by itself; none to read else.
fn advised_projects(call: &Call, bots: &[Value]) -> Result<Vec<String>, Failure> {
    if !bots.iter().any(|bot| bot.get("advises").is_some()) {
        return Ok(Vec::new());
    }
    let file = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry_read(std::path::Path::new(&file))?;
    Ok(registry
        .iter()
        .filter_map(|entry| entry["name"].as_str().map(str::to_owned))
        .collect())
}

pub(crate) fn list(call: &Call) -> Result<ExitCode, Failure> {
    let bots = store::list(call)?;
    // A ledger that does not read leaves the costs unknown, and the bots listed.
    let costs = match bots.is_empty() {
        true => None,
        false => {
            let week = Costs::kept(call, crate::bots::usage::since(7));
            week.ok().zip(Crew::load(call).ok())
        }
    };
    let weeks: Vec<Option<f64>> = bots
        .iter()
        .map(|b| {
            let (costs, crew) = costs.as_ref()?;
            crate::bots::usage::week_usd(costs, crew, b["name"].as_str()?)
        })
        .collect();
    // What another bot does is told to a bot only once the person lets it see that.
    let crew = Crew::load(call).ok();
    let sees = crew
        .as_ref()
        .is_none_or(|crew| guard::sees_others(crew, &bots));
    let own = crew
        .as_ref()
        .and_then(|crew| crew.caller_bot().map(str::to_owned));
    let glances = match bots.is_empty() {
        true => None,
        false => glances(call, &bots),
    };
    let needs: Vec<String> = (0..bots.len())
        .map(|at| {
            let glance = glances.as_ref().and_then(|all| all.get(at));
            match glance.map_or(0, |(needs, _)| needs["count"].as_u64().unwrap_or_default()) {
                0 => String::new(),
                1 => "1 needs you".to_owned(),
                n => format!("{n} need you"),
            }
        })
        .collect();
    let said: Vec<String> = weeks
        .iter()
        .map(|week| match week {
            Some(usd) => format!(
                "{} in 7 days",
                crate::shared::formats::js_json::usd(*usd, Some(2))
            ),
            None => String::new(),
        })
        .collect();
    let places: Vec<String> = bots
        .iter()
        .map(|bot| match projects::of(bot) {
            none if none.is_empty() => "General".to_owned(),
            projects => projects.join(", "),
        })
        .collect();
    let rows: Vec<Vec<&str>> = bots
        .iter()
        .zip(&places)
        .zip(said.iter().zip(&needs))
        .map(|((b, place), (said, needs))| {
            let text = |key: &str| b[key].as_str();
            vec![
                text("name").unwrap_or_default(),
                text("agent").unwrap_or_default(),
                place,
                text("model").unwrap_or_default(),
                said,
                needs,
            ]
        })
        .collect();
    let text = if rows.is_empty() {
        "no bots".to_owned()
    } else {
        crate::cli::columns::columns(&rows).join("\n")
    };
    let registered = advised_projects(call, &bots)?;
    let registered: Vec<&str> = registered.iter().map(String::as_str).collect();
    let advising: Vec<Vec<&str>> = bots
        .iter()
        .map(|bot| crate::bots::advisor::advises::advising(&bots, bot, &registered))
        .collect();
    let automations = crate::profile::context::path_of(call, "automations");
    let mut monitors = crate::automations::rules::rules(std::path::Path::new(&automations))?;
    monitors.retain(|r| r["enabled"] == true && r.get("monitor").is_some());
    let bots: Vec<Value> = bots
        .into_iter()
        .zip(weeks)
        .enumerate()
        .map(|(at, (bot, week))| {
            let mut bot = fields::settled(bot);
            bot["cost7dUsd"] = json!(week.map(crate::shared::formats::js_json::number));
            bot["monitors"] = monitors
                .iter()
                .filter(|r| r["bot"] == bot["name"])
                .map(|r| r["name"].clone())
                .collect();
            if !advising[at].is_empty() {
                bot["advising"] = json!(advising[at]);
            }
            let told = sees || own.as_deref() == bot["name"].as_str();
            let glance = glances.as_ref().and_then(|all| all.get(at));
            if let Some((needs, titles)) = glance.filter(|_| told) {
                bot["needsYou"] = needs.clone();
                bot["items"] = json!(titles);
            }
            bot
        })
        .collect();
    Ok(say_data(call.json, &json!(bots), &text))
}
