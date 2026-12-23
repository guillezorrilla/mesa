//! A bot's rule run: its prompt asked of the bot in its Home, as `mesa bots ask` does, once that
//! Home is idle.

use serde_json::{Value, json};

use crate::automations::action::Done;
use crate::automations::holder::WAITING;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::input::{idle_delivery, send};

/// How long an agent may take to say that a prompt started its turn.
const TURN_STARTS_MS: i64 = 10_000;

/// Whether the Home of the bot `name` can take a run now: a `WAITING` failure while the bot is
/// paused, and while its Home works or waits on the person, as PR events wait. One that is asleep or not there is opened by the ask.
pub fn ready(call: &Call, name: &str) -> Result<(), Failure> {
    crate::profile::managed::rules::on("bots.enabled")?;
    if crate::bots::store::is_paused(&crate::bots::store::get(call, name)?) {
        return Err(Failure::new(
            WAITING,
            crate::bots::home::held::refusal(name),
        ));
    }
    let Some(home) = crate::bots::home::awake(call, name)? else {
        return Ok(());
    };
    let id = home["id"].as_str().unwrap_or_default();
    let rows = crate::bots::crew::board(call)?;
    let threshold = crate::profile::config::opened(call)?["decisions"]["threshold"]
        .as_f64()
        .unwrap_or_default();
    let row = rows.iter().find(|r| r["id"] == id);
    if row.is_some_and(|row| just_asked(&home, row)) {
        let message = format!("waiting for {name}'s Home, session {id}: it was asked just now");
        return Err(Failure::new(WAITING, message));
    }
    let why = match row.and_then(|row| idle_delivery::idle_placement(row, threshold)) {
        Some(Ok(_)) => return Ok(()),
        Some(Err(waiting)) => {
            let text = |key: &str| waiting.get(key).and_then(Value::as_str);
            match text("reason") {
                Some(reason) => reason.to_owned(),
                None => format!("it is {}", text("state").unwrap_or_default()),
            }
        }
        None => "it has no state yet".to_owned(),
    };
    let message = format!("waiting for {name}'s Home, session {id}: {why}");
    Err(Failure::new(WAITING, message))
}

/// Whether `home` was typed into a moment ago and its state in `row` is still the one before that.
fn just_asked(home: &Value, row: &Value) -> bool {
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
    let asked = crate::bots::home::asked(call, name, text, flags)?;
    let data = json!({"session": asked.session, "home": asked.how, "at": asked.at,
        "receipt": asked.sent.receipt});
    Ok((data, asked.sent.warning))
}
