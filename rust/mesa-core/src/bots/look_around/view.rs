//! `mesa bots look`: when a bot looks around, how the last look went, what it costs a week, and what it
//! suggests.

use serde_json::{Value, json};

use crate::automations::cron;
use crate::bots::cost::{self, Costs};
use crate::bots::look_around::{look, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::iso_ms;

pub(super) fn shown(call: &Call, bot: &Value) -> Result<Value, Failure> {
    let entry = store::KEPT.of(call, bot)?;
    let now = crate::shared::state::now_ms();
    let installed = crate::automations::scheduler::installed(call).unwrap_or(false);
    let cron = store::cron_of(&entry);
    let next = cron
        .as_deref()
        .filter(|_| installed && !crate::bots::store::is_paused(bot));
    let next = next.and_then(|cron| cron::next(cron, now));
    Ok(json!({
        "bot": bot["name"],
        "every": entry["every"],
        "weekdays": entry["weekdays"],
        "focus": entry.get("focus"),
        "next": next.map(crate::shared::state::iso),
        "last": entry.get("last"),
        "weeklyCost": cron.and_then(|cron| a_week(call, &entry, &cron)),
        "readsOnly": look::reads_only(bot),
        "suggestions": store::open(&entry),
    }))
}

/// What looking at `cron` comes to in a week, by the last look that used the agent.
fn a_week(call: &Call, entry: &Value, cron: &str) -> Option<Value> {
    let ran = &entry["ran"];
    let (at, session) = (iso_ms(ran["at"].as_str()?)?, ran["session"].as_str()?);
    let costs = Costs::kept(call, at).ok()?;
    let rows = costs.rows_of(&[session], at);
    (!rows.is_empty()).then(|| cost::week(&rows, cron::a_week(cron).unwrap_or_default()))
}

/// The same in lines.
pub(super) fn said(data: &Value) -> String {
    let word = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let mut lines = vec![setting(data)];
    if let Some(last) = data["last"].as_object() {
        lines.push(format!("last look: {}", went(&json!(last))));
    }
    for each in data["suggestions"].as_array().into_iter().flatten() {
        lines.push(format!("{}  {}", word(&each["id"]), word(&each["title"])));
        lines.push(format!("    {}", word(&each["why"])));
        let link = ["url", "session", "item"]
            .iter()
            .find_map(|key| each[key].as_str());
        lines.extend(link.map(|link| format!("    {link}")));
    }
    lines.join("\n")
}

/// How its schedule is set, with what that costs.
pub(super) fn setting(data: &Value) -> String {
    let name = data["bot"].as_str().unwrap_or_default();
    let when = match data["every"].as_str() {
        Some("4h") => "every 4 hours from 8:00 to 20:00",
        Some("twice") => "twice a day, at 8:00 and 13:00",
        Some("morning") => "each morning at 8:00",
        _ => return format!("{name} does not look around by itself"),
    };
    let days = if data["weekdays"] == true {
        ", on weekdays"
    } else {
        ""
    };
    format!(
        "{name} looks around {when}{days}; {}",
        cost::words(&data["weeklyCost"])
    )
}

/// How the look `last` went, in words.
pub(super) fn went(last: &Value) -> String {
    let reason = last["reason"].as_str().unwrap_or_default();
    let mut said = match (last["outcome"].as_str().unwrap_or_default(), reason) {
        ("found", _) => "found next steps".to_owned(),
        ("nothing", _) => "nothing new waits".to_owned(),
        ("skipped", "paused") => "skipped, the bot is paused".to_owned(),
        ("skipped", "budget") => "skipped, the bot has spent its weekly budget".to_owned(),
        ("skipped", "agent") => "skipped, its agent cannot be held to reading".to_owned(),
        ("skipped", _) => "skipped, its suggestions still wait for an answer".to_owned(),
        _ => format!("failed: {reason}"),
    };
    let unread = last["unread"].as_array().into_iter().flatten();
    let unread: Vec<&str> = unread.filter_map(Value::as_str).collect();
    if !unread.is_empty() {
        said.push_str(&format!("; could not read {}", unread.join("; ")));
    }
    said
}
