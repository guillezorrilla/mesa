//! `mesa slack status`: whether Slack is connected, its tokens still work and it is listened to.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::slack::{agent, api, hand, mark, mentions, settings, tokens};

/// The connected app `slack`, as every Slack command shows it.
pub(crate) fn row(slack: &Value) -> Value {
    let mut row = json!({
        "connected": true,
        "status": "connected",
        "team": {"id": slack["teamId"], "name": slack["team"], "url": slack["url"]},
        "bot": {"id": slack["botUserId"]},
        "me": slack["me"],
        "asks": slack["asks"],
        "askers": slack["askers"],
    });
    if let Some(app) = slack.get("appId") {
        row["appId"] = app.clone();
    }
    row
}

pub(crate) fn text(row: &Value) -> String {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let mut lines = vec![match row["status"].as_str() {
        Some("disconnected") => return "not connected; see mesa slack manifest".into(),
        Some("needs-reconnect") => format!(
            "needs reconnect: {} ({})",
            text(&row["team"]["name"]),
            text(&row["error"])
        ),
        _ => format!("connected: {}", text(&row["team"]["name"])),
    }];
    let bot = match row["bot"]["name"].as_str() {
        Some(name) => format!("{name} ({})", text(&row["bot"]["id"])),
        None => text(&row["bot"]["id"]),
    };
    lines.push(format!("bot: {bot}"));
    lines.push(format!("me: {}", text(&row["me"])));
    let askers = row["askers"].as_array().map_or(0, Vec::len);
    lines.push(match row["asks"] == false {
        true => "asks: off, only you can ask".into(),
        false => format!("asks: on, you and {askers} more can ask"),
    });
    if let Some(untold) = row["refusedUntold"].as_u64().filter(|n| *n > 0) {
        lines.push(format!("refused without a notice: {untold}"));
    }
    if row["token"] == "unchecked" {
        lines.push(format!("token not checked: {}", text(&row["error"])));
    }
    if row.get("listening").is_some() {
        lines.push(listens(row));
    }
    if let Some(gap) = row.get("lastGap") {
        let (from, to) = (text(&gap["from"]), text(&gap["to"]));
        lines.push(format!("last gap: {from} to {to}"));
    }
    lines.join("\n")
}

/// Whether mentions are heard, and why not.
fn listens(row: &Value) -> String {
    let why = match row["stopped"]["reason"].as_str() {
        _ if row["listening"] == true => {
            let heard = row["lastEvent"].as_str().unwrap_or("none yet");
            return format!("listening; last mention: {heard}");
        }
        Some("link_disabled") => {
            "Socket Mode is off for the app; turn it on in Slack, then mesa slack serve --install"
        }
        Some(_) => "Slack refused the app-level token; run mesa slack connect",
        None if row["installed"] == false => "run mesa slack serve --install",
        None => "connecting",
    };
    format!("not listening: {why}")
}

/// What Slack says of the bot token now, put in `row`.
fn check(row: &mut Value, bot: Option<&str>) {
    let (token, error) = match bot.map(|bot| api::call("auth.test", bot, &[])) {
        None => ("missing", Some("no_tokens".to_owned())),
        Some(Ok(who)) => {
            if let Some(name) = who["user"].as_str() {
                row["bot"]["name"] = json!(crate::shared::untrusted::short(name, 80));
            }
            ("ok", None)
        }
        Some(Err(refused)) if refused.token() => ("refused", Some(refused.code)),
        Some(Err(refused)) => ("unchecked", Some(refused.code)),
    };
    row["token"] = json!(token);
    if token == "missing" || token == "refused" {
        row["status"] = json!("needs-reconnect");
    }
    if let Some(error) = error {
        row["error"] = json!(error);
    }
}

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let Some(slack) = settings::read(call)? else {
        let data = json!({"connected": false, "status": "disconnected"});
        return Ok(say_data(call.json, &data, &text(&data)));
    };
    let tokens = tokens::read(&crate::profile::context::current(call))?;
    let mut row = row(&slack);
    check(&mut row, tokens.as_ref().map(|t| t.bot.as_str()));
    let agent = agent::agent(call)?;
    agent.update(crate::shared::self_path::me().as_deref());
    row["installed"] = json!(agent.exists());
    for (key, value) in mark::shown(&mark::file(call)) {
        row[key] = value;
    }
    if let Some(bot) = hand::default(&slack, &crate::bots::store::list(call)?) {
        row["defaultBot"] = bot["name"].clone();
    }
    row["refusedUntold"] = json!(mentions::untold(&mentions::file(call)));
    // Only the listener uses the app-level token, so only it knows that one is refused.
    if let Some(reason) = row["stopped"]["reason"].as_str()
        && api::refuses_token(reason)
        && row["status"] == "connected"
    {
        row["error"] = json!(reason);
        row["status"] = json!("needs-reconnect");
    }
    Ok(say_data(call.json, &row, &text(&row)))
}
