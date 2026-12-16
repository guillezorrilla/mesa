//! `mesa slack status`: whether Slack is connected and its token still works.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::slack::{api, settings, tokens};

/// The connected app `slack`, as every Slack command shows it.
pub(crate) fn row(slack: &Value) -> Value {
    let mut row = json!({
        "connected": true,
        "status": "connected",
        "team": {"id": slack["teamId"], "name": slack["team"], "url": slack["url"]},
        "bot": {"id": slack["botUserId"]},
        "me": slack["me"],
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
    if row["token"] == "unchecked" {
        lines.push(format!("token not checked: {}", text(&row["error"])));
    }
    lines.join("\n")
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
    Ok(say_data(call.json, &row, &text(&row)))
}
