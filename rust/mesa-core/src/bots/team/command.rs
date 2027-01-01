//! `mesa bots team`: a team made with its group, all of it or none, and removed again.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use super::{plan, undo};
use crate::bots::crew::Crew;
use crate::bots::record::remove;
use crate::bots::{groups, note, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, add_warning, say_data};
use crate::shared::formats::js_json::usd;

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    match call.name.as_str() {
        "bots team create" => create(call),
        _ => take_away(call),
    }
}

/// The team of `team` in data and in words, `made` or not.
fn said(team: &plan::Team, made: bool) -> (Value, String) {
    let rows: Vec<&Value> = team.members.iter().map(|m| &m.row).collect();
    // None as soon as one is not known: a part of it would read as the whole.
    let expected: Option<f64> = rows.iter().map(|r| r["expectedUsdPerWeek"].as_f64()).sum();
    let data = json!({"made": made, "name": team.name, "rules": team.rules, "members": rows,
        "sharedBudgetUsdPerWeek": team.shared, "expectedUsdPerWeek": expected});
    let mut lines = vec![match made {
        true => format!("made {} with {} bots", team.name, rows.len()),
        false => format!(
            "{} would have {} bots; nothing is made yet",
            team.name,
            rows.len()
        ),
    }];
    for row in rows {
        let text = |key: &str| row[key].as_str().unwrap_or_default();
        if let Some(problem) = row["problem"].as_str() {
            lines.push(format!("  cannot make {problem}"));
            continue;
        }
        let workers = match row["readOnly"] == true {
            true => "only reads, no workers".to_owned(),
            false => format!("at most {} workers", row["maxWorkers"]),
        };
        let budget = row["budgetUsdPerWeek"]
            .as_f64()
            .map(|b| format!(", {} a week", usd(b, Some(2))));
        lines.push(format!(
            "  {} ({}): {}, {}, permission mode {}, {workers}{}",
            text("name"),
            text("role"),
            text("agent"),
            row["model"].as_str().unwrap_or("its default model"),
            text("permissionMode"),
            budget.unwrap_or_default()
        ));
    }
    if let Some(shared) = team.shared {
        lines.push(format!(
            "  together at most {} a week",
            usd(shared, Some(2))
        ));
    }
    lines.push(match expected {
        Some(cost) => format!(
            "  going by your other bots on the same models, about {} a week",
            usd(cost, Some(2))
        ),
        None => "  what it costs is unknown until it has worked".to_owned(),
    });
    (data, lines.join("\n"))
}

fn create(call: &Call) -> Result<ExitCode, Failure> {
    let config = crate::profile::config::opened(call)?;
    let team = plan::team(call, &config)?;
    if call.values.given("dry-run") {
        let (data, text) = said(&team, false);
        return Ok(say_data(call.json, &data, &text));
    }
    let (mut data, mut text) = said(&team, true);
    // Each of them before any is made.
    let mut plans = Vec::new();
    for member in team.members {
        plans.push((member.role, member.name, member.plan?));
    }
    let (mut made, mut roles, mut names) = (Vec::new(), Map::new(), Vec::new());
    let mut warnings = Vec::new();
    let all = || {
        for (role, name, plan) in plans {
            let file = note::vault(&config).join(note::path(&name));
            let (bot, _) = plan.said();
            made.push(undo::Before {
                name: name.clone(),
                note: std::fs::read_to_string(file).ok(),
                rules: bot["rules"].as_array().cloned().unwrap_or_default(),
            });
            let (bot, _, (_, warning)) = plan.made(call, &config)?;
            roles.insert(
                bot["id"].as_str().unwrap_or_default().to_owned(),
                json!(role),
            );
            store::edit(call, &bot["id"], |bot| {
                bot.insert("leavesMerge".into(), json!(true));
            })?;
            names.push(name);
            warnings.extend(warning);
        }
        let more = json!({"team": roles, "budgetUsdPerWeek": team.shared});
        groups::store::create(call, &team.name, &names.join(","), None, &team.rules, &more)
    };
    let group = all().map_err(|mut failure| {
        let left = undo::undo(call, &config, &made);
        failure.message = match left.is_empty() {
            true => format!("no bot was made: {}", failure.message),
            false => format!("{}; {}", failure.message, left.join("; ")),
        };
        failure
    })?;
    data["id"] = group["id"].clone();
    if let Some(missing) = crate::automations::scheduler::missing(call, false) {
        warnings.push(missing);
    }
    let warning = (!warnings.is_empty()).then(|| warnings.join("; "));
    add_warning(&mut data, &mut text, warning);
    Ok(say_data(call.json, &data, &text))
}

/// The bots a team was made with that are still in its group, then the group.
fn take_away(call: &Call) -> Result<ExitCode, Failure> {
    let group = groups::store::get(call, call.arg("group"))?;
    let name = group["name"].as_str().unwrap_or_default();
    let Some(roles) = group["team"].as_object() else {
        return Err(Failure::usage(format!(
            "{name} was not made as a team, so its bots stay: mesa bots groups remove \"{name}\""
        )));
    };
    let bots = store::list(call)?;
    let members = group["members"].as_array().into_iter().flatten();
    let members = members.filter(|id| id.as_str().is_some_and(|id| roles.contains_key(id)));
    let members: Vec<&Value> = members.filter_map(|id| store::by_id(&bots, id)).collect();
    let names: Vec<&str> = members.iter().filter_map(|b| b["name"].as_str()).collect();
    let stop = call.values.given("stop");
    // All of it is asked before any of it goes.
    let crew = Crew::load(call)?;
    for bot in &members {
        remove::refused(&crew, &bots, bot, stop)?;
    }
    if call.values.given("dry-run") {
        let sessions: Vec<&str> = names
            .iter()
            .flat_map(|name| crew.live(name))
            .filter_map(|r| r["id"].as_str())
            .collect();
        let data =
            json!({"removed": false, "group": group["id"], "bots": names, "sessions": sessions});
        let text = format!("would remove {name} and {}", names.join(", "));
        return Ok(say_data(call.json, &data, &text));
    }
    let mut warnings = Vec::new();
    for bot in &members {
        let (gone, _) = remove::removed(call, bot, stop)?;
        warnings.extend(gone["warning"].as_str().map(str::to_owned));
    }
    warnings.extend(groups::command::removed(call, &group)?);
    let mut data = json!({"removed": true, "group": group["id"], "bots": names});
    let mut text = format!(
        "removed {name} and {}; their notes stay in the vault",
        names.join(", ")
    );
    add_warning(
        &mut data,
        &mut text,
        (!warnings.is_empty()).then(|| warnings.join("; ")),
    );
    Ok(say_data(call.json, &data, &text))
}
