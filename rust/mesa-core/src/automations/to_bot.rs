//! A bot's rule run: its prompt asked of the bot in its Home, as `mesa bots ask` does, once that
//! Home is idle.

use serde_json::{Value, json};

use crate::automations::action::Done;
use crate::automations::holder::WAITING;
use crate::bots::home::thread::Thread;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::input::{idle_delivery, send};

/// How long an agent may take to say that a prompt started its turn.
const TURN_STARTS_MS: i64 = 10_000;

/// Whether the Home of the bot `name`, or its session of `thread`, can take a run now: a `WAITING`
/// failure while the bot is paused, and while that session works or waits on the person, as PR events wait. One that is asleep or not there is opened by the ask.
pub(crate) fn ready(call: &Call, name: &str, thread: Option<&Thread>) -> Result<(), Failure> {
    crate::profile::managed::rules::on("bots.enabled")?;
    if crate::bots::store::is_paused(&crate::bots::store::get(call, name)?) {
        return Err(Failure::new(
            WAITING,
            crate::bots::home::held::refusal(name),
        ));
    }
    let Some(home) = crate::bots::home::awake(call, name, thread)? else {
        return Ok(());
    };
    let id = home["id"].as_str().unwrap_or_default();
    let rows = crate::bots::crew::board(call)?;
    let row = rows.iter().find(|r| r["id"] == id);
    let Some(why) = busy(&home, row, threshold(call)?) else {
        return Ok(());
    };
    let what = thread.map_or("Home", |_| "Slack thread");
    let message = format!("waiting for {name}'s {what}, session {id}: {why}");
    Err(Failure::new(WAITING, message))
}

/// How sure a look must be that a session is idle.
pub(crate) fn threshold(call: &Call) -> Result<f64, Failure> {
    let config = crate::profile::config::opened(call)?;
    Ok(config["decisions"]["threshold"]
        .as_f64()
        .unwrap_or_default())
}

/// Why nothing is typed into the session `record` now, from its `row` on the board; none when it is
/// idle.
pub(crate) fn busy(record: &Value, row: Option<&Value>, threshold: f64) -> Option<String> {
    if row.is_some_and(|row| just_asked(record, row)) {
        return Some("it was asked just now".to_owned());
    }
    Some(
        match row.and_then(|row| idle_delivery::idle_placement(row, threshold)) {
            Some(Ok(_)) => return None,
            Some(Err(waiting)) => {
                let text = |key: &str| waiting.get(key).and_then(Value::as_str);
                match text("reason") {
                    Some(reason) => reason.to_owned(),
                    None => format!("it is {}", text("state").unwrap_or_default()),
                }
            }
            None => "it has no state yet".to_owned(),
        },
    )
}

/// Whether the session `home` was typed into a moment ago and its state in `row` is still the one before that.
pub(crate) fn just_asked(home: &Value, row: &Value) -> bool {
    let ms = |at: &Value| at.as_str().and_then(crate::shared::formats::schema::iso_ms);
    let events = home["events"].as_array().into_iter().flatten();
    let Some(sent) = events.rev().find(|e| e["type"] == "send") else {
        return false;
    };
    ms(&sent["at"]).is_some_and(|sent| {
        crate::shared::state::now_ms() - sent < TURN_STARTS_MS
            && ms(&row["lastState"]["at"]).is_none_or(|state| state < sent)
    })
}

/// `text` asked of the bot `name`, with the run's approval.
pub fn ask(call: &Call, name: &str, text: &str, approved: bool) -> Done {
    let flags = send::Flags {
        yes: approved,
        no_from: true,
        ..Default::default()
    };
    let asked = crate::bots::home::asked(call, name, None, text, flags)?;
    let data = json!({"session": asked.session, "home": asked.how, "at": asked.at,
        "receipt": asked.sent.receipt});
    Ok((data, asked.sent.warning))
}
