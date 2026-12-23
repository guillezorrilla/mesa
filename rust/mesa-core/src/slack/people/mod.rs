//! `mesa slack people`: who is in the workspace, so the person picks themselves and looks up no id.

pub mod askers;
pub mod names;

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::slack::people::names::{label, person, shown};
use crate::slack::{api, tokens};

/// Slack takes about 20 of these calls a minute; people past the last page give their id by hand.
const PAGES: usize = 10;

/// The people of the workspace `bot` is in, by name, with no bot and nobody who left.
fn people(bot: &str) -> Result<Vec<Value>, api::Refused> {
    let mut people: Vec<(String, Value)> = Vec::new();
    let mut cursor = String::new();
    for _ in 0..PAGES {
        let page = api::call("users.list", bot, &[("limit", "200"), ("cursor", &cursor)])?;
        for user in page["members"].as_array().into_iter().flatten() {
            let Some(id) = user["id"].as_str() else {
                continue;
            };
            if user["deleted"] == true || user["is_bot"] == true || id == "USLACKBOT" {
                continue;
            }
            let name = shown(user);
            let by = name.as_deref().unwrap_or(id).to_lowercase();
            people.push((by, person(name.as_deref(), id)));
        }
        let next = page["response_metadata"]["next_cursor"].as_str();
        cursor = next.unwrap_or_default().to_owned();
        if cursor.is_empty() {
            break;
        }
    }
    people.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(people.into_iter().map(|(_, person)| person).collect())
}

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let people = people(&tokens::given_bot()?).map_err(|refused| {
        let code = &refused.code;
        // An app with no users:read still connects, with the id given by hand.
        match refused.token() && code != "missing_scope" {
            true => Failure::usage(format!("Slack refused the bot token: {code}")),
            false => Failure::internal(format!("Slack did not list its people: {code}")),
        }
    })?;
    let lines: Vec<String> = people
        .iter()
        .map(|p| label(p["name"].as_str(), p["id"].as_str().unwrap_or_default()))
        .collect();
    Ok(say_data(call.json, &json!(people), &lines.join("\n")))
}
