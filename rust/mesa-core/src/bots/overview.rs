//! `mesa bots overview`: how the person's bots stand, for the person and for a bot they let see it. Titles
//! and states only: no chat, no memory and no words of another bot.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::crew::{self, Crew, guard};
use crate::bots::items::view::home::Waits;
use crate::bots::{items, store, usage};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::sessions::record::store::title;
use crate::shared::text::untrusted::short;

const TITLE_CHARS: usize = 120;

/// What a need is called where its own words are the bot's or the person's.
fn waits_for(need: &Value) -> Value {
    match need["kind"].as_str() {
        Some("item" | "prompt") => need["title"].clone(),
        Some("question") => json!("A worker's question"),
        Some("proposal") => json!("A change it proposes"),
        Some("advice") => json!("Advice for you to settle"),
        _ => json!("Changes from your company"),
    }
}

fn row(title: &Value, at: &Value) -> Value {
    let title = short(title.as_str().unwrap_or_default(), TITLE_CHARS);
    json!({"title": title, "at": at})
}

/// How `bot` stands, and what it finished or failed after `since`.
fn of(call: &Call, waits: &Waits, board: &[Value], bot: &Value, since: &str) -> Value {
    let (needs, items_on) = waits.of(bot);
    let waiting: Vec<Value> = needs.iter().map(|n| row(&waits_for(n), &n["at"])).collect();
    let mut working: Vec<Value> = items_on
        .iter()
        .map(|item| row(&item["title"], &Value::Null))
        .collect();
    let on_item: Vec<&Value> = items_on.iter().map(|item| &item["session"]).collect();
    let (mut done, mut stuck) = (Vec::new(), Vec::new());
    let (closed, its_workers) = waits.closed(&items::graph(bot), since);
    for (item, at) in closed {
        let entry = row(&item["title"], &at);
        match item["state"] == "failed" {
            true => stuck.push(entry),
            false => done.push(entry),
        }
    }
    let own = |r: &&Value| r["managed"] == true && r["bot"] == bot["name"];
    for session in board.iter().filter(own).filter(|r| !crew::is_over(r)) {
        let id = session["id"].as_str().unwrap_or_default();
        let named = match session["home"] == true {
            true => json!("Its Home chat"),
            false => json!(title(session, id)),
        };
        let (state, report) = (&session["lastState"], waits.report(id));
        if on_item.contains(&&session["id"]) || its_workers.contains(&id) {
            continue;
        }
        if state["state"] == "working" {
            working.push(row(&named, &state["at"]));
        } else if state["state"] == "failed" || report["kind"] == "failed" {
            stuck.push(row(&named, &state["at"]));
        } else if report["kind"] == "done" && report["at"].as_str() >= Some(since) {
            done.push(row(&named, &report["at"]));
        }
    }
    let paused = store::is_paused(bot);
    let spent = usage::over_budget(call, bot).unwrap_or_default();
    let state = match () {
        () if !waiting.is_empty() => "waiting",
        () if !stuck.is_empty() => "stuck",
        () if paused => "paused",
        () if !working.is_empty() => "working",
        () => "idle",
    };
    json!({"bot": bot["name"], "project": bot["project"], "state": state, "paused": paused,
        "overBudget": spent, "waiting": waiting, "stuck": stuck, "working": working, "done": done})
}

pub(crate) fn overview(call: &Call) -> Result<ExitCode, Failure> {
    let now = crate::shared::state::now_ms();
    let since = call.values.value("since").unwrap_or("24h");
    let since = crate::logs::cloud::since::since_time(since, now)
        .map_err(|(code, message, _)| Failure::new(code, message))?;
    let bots = store::list(call)?;
    let crew = Crew::load(call)?;
    if !guard::sees_others(&crew, &bots) {
        let own = crew.caller_bot().unwrap_or_default();
        return Err(Failure::usage(format!(
            "{own} may not see how the other bots stand: the person turns that on in its settings (mesa bots set {own} overview true)"
        )));
    }
    let own = crew.caller_bot().map(str::to_owned);
    let passes = own.as_deref().and_then(|own| store::position(&bots, own));
    let passes = passes.and_then(|at| bots[at]["passTo"].as_array());
    let board = crew::marked(call, crew::board(call)?, true)?;
    let waits = Waits::read(call, &bots, board.clone())?;
    let me = own
        .as_deref()
        .and_then(|own| store::position(&bots, own))
        .map(|at| &bots[at]);
    let others = bots
        .iter()
        .filter(|bot| me.is_none_or(|me| guard::may_reach(me, bot).is_ok()))
        .filter(|bot| bot["name"].as_str() != own.as_deref());
    let rows: Vec<Value> = others
        .map(|bot| {
            let mut row = of(call, &waits, &board, bot, &since);
            if own.is_some() {
                row["mayPass"] = json!(passes.is_some_and(|ids| ids.contains(&bot["id"])));
            }
            row
        })
        .collect();
    let mut lines = Vec::new();
    for row in &rows {
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        lines.push(format!("{}  {}", text(&row["bot"]), text(&row["state"])));
        for group in ["waiting", "stuck", "working", "done"] {
            let of = row[group].as_array().into_iter().flatten();
            lines.extend(of.map(|each| format!("  {group}: {}", text(&each["title"]))));
        }
    }
    let text = match lines.is_empty() {
        true => "no other bots".to_owned(),
        false => lines.join("\n"),
    };
    Ok(say_data(
        call.json,
        &json!({"since": since, "bots": rows}),
        &text,
    ))
}
