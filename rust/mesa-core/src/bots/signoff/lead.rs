//! Which bots are leads, which lead a session's pull requests wait for, and what a lead's own
//! sessions may not do.

use serde_json::{Map, Value};

use crate::agents::command::{lead_deny, review_deny};
use crate::bots::crew::Crew;
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// What a lead never does: its verdict is all it has.
const NEVER: &[&str] = &["git push", "merge", "prs merge", "prs publish", "prs start"];

/// Whether `bot` is a lead: it has a limit of lines it signs off by itself.
pub(crate) fn is_lead(bot: &Value) -> bool {
    bot.get("signoffLines").is_some()
}

/// Puts the lead of `bot` as it is named in `bots`; refused for one that is no lead, or itself.
pub(crate) fn checked(bot: &mut Value, bots: &[Value]) -> Result<(), Failure> {
    let Some(named) = bot["signoff"].as_str().map(str::to_owned) else {
        return Ok(());
    };
    let usage = |message: String| Failure::new("usage", message);
    let lead = &bots[store::position(bots, &named).ok_or_else(|| store::unknown(&named))?];
    if lead["id"] == bot["id"] {
        return Err(usage(format!("{named} cannot sign off its own work")));
    }
    if !is_lead(lead) {
        return Err(usage(format!(
            "{named} is no lead: make one with mesa bots create <name> --template eng-lead, or give it a limit (mesa bots set {named} signoffLines 400)"
        )));
    }
    bot["signoff"] = lead["name"].clone();
    Ok(())
}

/// The bots of `bots` whose pull requests wait for the lead `name`.
pub(crate) fn led_by<'a>(bots: &'a [Value], name: &str) -> Vec<&'a str> {
    let led = bots.iter().filter(|bot| bot["signoff"] == name);
    led.filter_map(|bot| bot["name"].as_str()).collect()
}

/// The bot of session `id` and the lead its pull requests wait for, when it has one.
pub(crate) fn of_session(
    call: &Call,
    crew: &Crew,
    id: &str,
) -> Result<Option<(Value, Value)>, Failure> {
    let Some(name) = crew.bot_of(id) else {
        return Ok(None);
    };
    let mut bots = store::list(call)?;
    let Some(bot) = store::position(&bots, name).map(|at| bots[at].clone()) else {
        return Ok(None);
    };
    let lead = bot["signoff"].as_str();
    let lead = lead.and_then(|lead| store::position(&bots, lead));
    Ok(lead.map(|at| (bot, bots.swap_remove(at))))
}

/// The lead this command runs as, when a lead's session runs it.
pub(crate) fn caller(call: &Call, crew: &Crew) -> Result<Option<Value>, Failure> {
    let Some(name) = crew.caller_bot() else {
        return Ok(None);
    };
    Ok(store::list(call)?
        .into_iter()
        .find(|bot| bot["name"] == name && is_lead(bot)))
}

/// Refuses `call` from a lead's session when it would merge, publish or push.
pub(crate) fn guard(call: &Call) -> Result<(), Failure> {
    if !NEVER.contains(&call.name.as_str()) || crate::profile::context::window_id().is_none() {
        return Ok(());
    }
    let Some(lead) = caller(call, &Crew::load(call)?)? else {
        return Ok(());
    };
    let message = format!(
        "{}, a lead, never merges, approves or pushes: its verdict is mesa bots signoff record",
        lead["name"].as_str().unwrap_or_default()
    );
    Err(Failure::new("usage", message))
}

/// What Claude Code refuses in a session of `bot`, or of none, with the `review` on its record.
pub(crate) fn deny(agent: &str, bot: Option<&Value>, review: Option<&Value>) -> Vec<String> {
    match bot.is_some_and(is_lead) {
        true => lead_deny(agent),
        false => review_deny(agent, review),
    }
}

/// `deny` for the session `record`, started again or copied.
pub(crate) fn deny_again(call: &Call, agent: &str, record: &Map<String, Value>) -> Vec<String> {
    // Only a bot's session has one (bots/workers.rs).
    let bot = || {
        record.get("permissionMode")?;
        let crew = Crew::load(call).ok()?;
        store::get(call, crew.bot_of(record.get("id")?.as_str()?)?).ok()
    };
    deny(agent, bot().as_ref(), record.get("review"))
}
