//! `mesa slack connect` and `disconnect`: the app's tokens proved, then kept, and all of it let go.

use std::io::IsTerminal;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::config_set;
use crate::receipts::write::{Action, record, recorded};
use crate::shared::state;
use crate::shared::untrusted::short;
use crate::slack::tokens::Tokens;
use crate::slack::{agent, api, mark, mentions, settings, status, tokens};

/// What the manifest cannot set and Slack does not tell, so it is said each time; the app's setup
/// says the same (SlackSetupDialog.tsx).
const DELAYED_EVENTS: &str = "In the app's settings, Event Subscriptions, turn on Delayed Events: without it, a mention sent while this Mac is away for more than about 6 minutes is lost. Mesa cannot check it.";

/// Both tokens, typed at hidden prompts or piped in.
fn given() -> Result<Tokens, Failure> {
    let unread = || Failure::internal("the tokens could not be read");
    if !std::io::stdin().is_terminal() {
        let piped = crate::cli::piped::read_stdin().ok_or_else(unread)?;
        return tokens::parse(&String::from_utf8_lossy(&piped));
    }
    let ask = |what: &str| crate::cli::ask_secret::ask(what).ok_or_else(unread);
    let app = ask("App-level token (xapp-): ")?;
    let bot = ask("Bot token (xoxb-): ")?;
    tokens::parse(&format!("{app}\n{bot}"))
}

/// A refused check of the token `what`, as it is said.
fn refused(what: &str, refused: &api::Refused) -> Failure {
    let code = &refused.code;
    match refused.token() {
        true => Failure::usage(format!(
            "Slack refused the {what}: {code}; nothing was saved"
        )),
        false => Failure::internal(format!(
            "Slack did not check the {what}: {code}; nothing was saved"
        )),
    }
}

/// What Slack says of both tokens, as the config's `slack`.
fn proved(tokens: &Tokens, me: &str, before: Option<&Value>) -> Result<Value, Failure> {
    let who = api::call("auth.test", &tokens.bot, &[]).map_err(|r| refused("bot token", &r))?;
    api::call("apps.connections.open", &tokens.app, &[])
        .map_err(|r| refused("app-level token", &r))?;
    let text = |key: &str| {
        let value = who[key].as_str().filter(|v| !v.is_empty());
        value.ok_or_else(|| {
            let message = format!("Slack's answer has no {key}; nothing was saved");
            Failure::internal(message)
        })
    };
    let bot = text("user_id")?;
    if me == bot {
        let message = "--me is your own member id, not the bot's: in Slack, open your profile, then Copy member ID";
        return Err(Failure::usage(message));
    }
    let mut slack = json!({
        "teamId": text("team_id")?,
        "team": short(text("team")?, 80).unwrap_or_default(),
        "url": format!("{}/", text("url")?.trim_end_matches('/')),
        "botUserId": bot,
        "me": me,
        "askers": [],
        "asks": true,
    });
    // Those allowed in this workspace stay so.
    if let Some(before) = before.filter(|b| b["teamId"] == slack["teamId"]) {
        slack["asks"] = before["asks"].clone();
        slack["askers"] = before["askers"].clone();
    }
    if let Some(bot) = before.and_then(|b| b.get("defaultBot")) {
        slack["defaultBot"] = bot.clone();
    }
    // Only bots.info names the app, and an app without users:read cannot call it.
    if let Some(id) = who["bot_id"].as_str()
        && let Ok(info) = api::call("bots.info", &tokens.bot, &[("bot", id)])
        && let Some(app) = info["bot"]["app_id"].as_str()
    {
        slack["appId"] = json!(app);
    }
    Ok(slack)
}

fn receipt(call: &Call, done: &str, team: &Value) -> (Value, Option<String>) {
    let action = Action {
        kind_type: "action",
        kind: "connection",
        summary: format!("{done} Slack"),
        inputs: json!({"source": "slack"}),
        outputs: json!({"source": "slack", "sites": [team]}),
        ..Default::default()
    };
    record(call, action).unwrap_or_else(|| {
        let warning = "no receipt: the receipt could not be written";
        (Value::Null, Some(warning.to_owned()))
    })
}

pub(crate) fn connect(call: &Call) -> Result<ExitCode, Failure> {
    let me = call.flag("me").trim();
    if !settings::member_id(me) {
        let message = "--me is your Slack member id, as U012AB3CD: in Slack, open your profile, then Copy member ID";
        return Err(Failure::usage(message));
    }
    let before = settings::read(call)?;
    let tokens = given()?;
    let slack = proved(&tokens, me, before.as_ref())?;
    // Another workspace's mentions are not this one's.
    if before.is_some_and(|before| before["teamId"] != slack["teamId"]) {
        state::remove(&mentions::file(call)).ok_or_else(|| {
            Failure::internal("the last workspace's mentions could not be removed")
        })?;
    }
    tokens::write(&crate::profile::context::current(call), &tokens)?;
    config_set::put(call, "slack", Some(slack.clone()))?;
    let kept = receipt(call, "Connected", &slack["team"]);
    let mut row = status::row(&slack);
    row["token"] = json!("ok");
    let mut text = status::text(&row);
    let installed = agent::install(call, true);
    row["installed"] = json!(installed.is_ok());
    if let Err(failure) = installed {
        let why = failure.message;
        text.push_str(&format!(
            "\nnot listening: {why}; try mesa slack serve --install"
        ));
        row["listenerError"] = json!(why);
    }
    text.push_str(&format!("\n{DELAYED_EVENTS}"));
    Ok(recorded(call.json, row, &text, kept))
}

pub(crate) fn disconnect(call: &Call) -> Result<ExitCode, Failure> {
    let slack = settings::read(call)?;
    let mut removed = agent::uninstall(call)?;
    removed |= tokens::remove(&crate::profile::context::current(call))?;
    for file in [mark::file(call), mentions::file(call)] {
        state::remove(&file).ok_or_else(|| {
            let message = format!("{} could not be removed", file.display());
            Failure::internal(message)
        })?;
    }
    if slack.is_some() {
        config_set::put(call, "slack", None)?;
    }
    if !removed && slack.is_none() {
        let data = json!({"removed": false, "receipt": null});
        let text = "Slack was not connected";
        return Ok(crate::cli::output::say_data(call.json, &data, text));
    }
    let team = slack.map_or(Value::Null, |slack| slack["team"].clone());
    let kept = receipt(call, "Disconnected", &team);
    let data = json!({"removed": true});
    Ok(recorded(call.json, data, "disconnected Slack", kept))
}
