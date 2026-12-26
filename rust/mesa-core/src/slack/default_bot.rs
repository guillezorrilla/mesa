//! `mesa slack default`: the bot asked when a mention names none.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::profile::config_set;
use crate::slack::settings;

/// The default bot among `bots`, none when none is set or it is gone.
pub(crate) fn of<'a>(slack: &Value, bots: &'a [Value]) -> Option<&'a Value> {
    store::by_id(bots, slack.get("defaultBot")?)
}

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let slack = settings::connected(call)?;
    let name = match call.one("name") {
        Some(name) => {
            // By its id, which a rename leaves as it is.
            let bot = store::get(call, name)?;
            config_set::put(call, "slack.defaultBot", Some(bot["id"].clone()))?;
            Some(bot["name"].clone())
        }
        None => of(&slack, &store::list(call)?).map(|bot| bot["name"].clone()),
    };
    let text = match name.as_ref().and_then(|name| name.as_str()) {
        Some(name) => format!("{name} is asked when a mention names no bot"),
        None => "no default bot: a mention must name one".to_owned(),
    };
    Ok(say_data(call.json, &json!({"defaultBot": name}), &text))
}
