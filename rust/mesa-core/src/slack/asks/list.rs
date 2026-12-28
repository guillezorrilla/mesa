//! `mesa slack asks` with no state: what bots were asked from Slack, and what came of it.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::crew::Crew;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::slack::asks::{all, bot_name, threads};
use crate::slack::mentions::{self, channel, thread};
use crate::slack::people::names::{label, person};
use crate::slack::settings;

/// An ask as `mesa slack asks --json` gives it: never its words. `session` is the one it was typed
/// into, `threadSession` the one its thread has now.
fn row(slack: &Value, bots: &[Value], crew: &Crew, mention: &Value) -> Value {
    let ask = &mention["ask"];
    let user = mention["user"].as_str().unwrap_or_default();
    let mut row = json!({
        "id": ask["id"],
        "mention": mention["id"],
        "at": mention["at"],
        "state": ask["state"],
        "bot": bot_name(bots, mention),
        "user": person(mention["name"].as_str(), user),
        "channel": {"id": mention["channel"], "url": channel(slack, mention)},
        "thread": thread(mention),
    });
    for key in ["error", "slackError", "sentAt", "answeredAt", "session"] {
        if let Some(value) = ask.get(key) {
            row[key] = value.clone();
        }
    }
    let bot = bot_name(bots, mention).unwrap_or_default();
    if let Some(session) = crew.chat(&bot, &threads::at(mention)) {
        row["threadSession"] = session["id"].clone();
    }
    row
}

/// Every ask, newest first.
pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let slack = settings::connected(call)?;
    let bots = crate::bots::store::list(call)?;
    let crew = Crew::load(call)?;
    let asks = all(&mentions::file(call));
    let rows: Vec<Value> = asks
        .iter()
        .rev()
        .map(|m| row(&slack, &bots, &crew, m))
        .collect();
    let text = |v: &Value| v.as_str().unwrap_or("-").to_owned();
    let cells: Vec<Vec<String>> = rows
        .iter()
        .map(|r| {
            let who = label(r["user"]["name"].as_str(), &text(&r["user"]["id"]));
            let state = match r["error"].as_str() {
                Some(error) => format!("{} ({error})", text(&r["state"])),
                None => text(&r["state"]),
            };
            vec![text(&r["id"]), text(&r["at"]), text(&r["bot"]), state, who]
        })
        .collect();
    let cells: Vec<Vec<&str>> = cells
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    let said = match rows.is_empty() {
        true => "no asks from Slack yet".to_owned(),
        false => crate::cli::columns::columns(&cells).join("\n"),
    };
    Ok(say_data(call.json, &json!(rows), &said))
}
