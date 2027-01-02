//! What waits for a paused bot: the messages kept on its record in bots.yaml, so that each is
//! either typed or held, and the queued runs of its rules.

use serde_json::{Map, Value, json};

use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::input::send::{self, Flags};
use crate::sessions::record::store::GENERAL_PROJECT;

/// The bot whose Home or Slack thread the session record `r` is, when it is paused.
pub(crate) fn paused_home(call: &Call, r: &Value) -> Result<Option<Value>, Failure> {
    let Some(name) = r["bot"].as_str() else {
        return Ok(None);
    };
    let bots = store::list(call)?;
    let found = bots.into_iter().find(|b| b["name"] == name);
    Ok(found.filter(store::is_paused))
}

/// Why nothing reaches the paused bot `name`.
pub(crate) fn refusal(name: &str) -> String {
    format!("{name} is paused: nothing reaches it until mesa bots resume {name}")
}

/// A message to session `id` held when that is a paused bot's Home: its answer, else none.
pub(crate) fn to_session(
    call: &Call,
    id: &str,
    text: &str,
    flags: &Flags,
) -> Result<Option<Map<String, Value>>, Failure> {
    let sessions = crate::bots::crew::sessions(call);
    let Some(record) = crate::sessions::record::store::get(&sessions, id) else {
        return Ok(None);
    };
    let record = record.into();
    match paused_home(call, &record)? {
        // Held, one to a Slack thread would reach the Home: the send refuses it.
        Some(bot) if crate::bots::crew::is_home(&record) => hold(call, &bot, None, text, flags),
        _ => Ok(None),
    }
}

/// `text` held for `bot` while it is paused, for its chat `to` or else its Home, checked as a send
/// checks it: its answer, or none when the bot is not paused and takes it now.
pub(crate) fn hold(
    call: &Call,
    bot: &Value,
    to: Option<&str>,
    text: &str,
    flags: &Flags,
) -> Result<Option<Map<String, Value>>, Failure> {
    if !store::is_paused(bot) {
        return Ok(None);
    }
    let name = bot["name"].as_str().unwrap_or_default();
    if !flags.images.is_empty() {
        let message = format!("bot {name} is paused, and a held message takes no image");
        return Err(Failure::usage(message));
    }
    let typed = crate::shared::text::untrusted::typeable(text);
    if crate::shared::formats::schema::js_trim(&typed).is_empty() {
        let message = "nothing to send: the prompt is empty";
        return Err(Failure::usage(message));
    }
    let sessions = crate::bots::crew::sessions(call);
    let sender = send::sender(call, &sessions, flags)
        .ok_or_else(|| Failure::internal("the record of this window's session does not read"))??
        .sender;
    let checked = [flags.force, flags.yes, flags.asks];
    let (check, gate) = crate::decisions::guardrail::gate::pass_with(
        call,
        "send",
        name,
        &typed,
        bot["project"].as_str(),
        checked,
    )
    .ok_or_else(|| Failure::internal("the guardrail does not answer"))?;
    if let crate::decisions::guardrail::gate::Gate::Blocked(message) = gate {
        return Err(Failure::new("guardrail_blocked", message).with(check.value()));
    }
    let mut message = json!({"text": typed, "at": crate::shared::state::now_iso()});
    if let Some(sender) = &sender {
        message["from"] = sender["id"].clone();
    }
    if let Some(to) = to {
        message["to"] = json!(to);
    }
    let held = store::edit(call, &bot["id"], |kept| {
        let paused = kept.get_mut("paused")?;
        if paused.get("waiting").is_none() {
            paused["waiting"] = json!([]);
        }
        if let Some(waiting) = paused["waiting"].as_array_mut() {
            waiting.push(message.clone());
        }
        Some(())
    })?;
    // Resumed meanwhile: it is typed as any message is.
    if held.flatten().is_none() {
        return Ok(None);
    }
    let answer = json!({
        "sent": false,
        "bot": name,
        "from": message.get("from"),
        "chars": typed.chars().count(),
        // Readers that know no paused bot show it as a message still to be typed, which it is.
        "queued": true,
        "waiting": "paused",
    });
    Ok(answer.as_object().cloned())
}

/// What a person reads of a held message.
pub(crate) fn said(name: &str) -> String {
    format!("{name} is paused: it gets this once you resume it (mesa bots resume {name})")
}

/// A held message as it is typed: after the line that names the session it is from.
pub(crate) fn as_typed(call: &Call, message: &Value) -> String {
    let text = message["text"].as_str().unwrap_or_default();
    let Some(from) = message["from"].as_str() else {
        return text.to_owned();
    };
    let record = crate::sessions::record::store::get(&crate::bots::crew::sessions(call), from);
    let project = record.and_then(|r| r.get("project").cloned());
    let sender = json!({"id": from, "project": project.unwrap_or(GENERAL_PROJECT.into())});
    format!("{}\n{text}", send::header(&sender))
}

/// What waits for `bot`, oldest first: the held messages, and the queued runs of its rules.
pub(crate) fn waiting(call: &Call, bot: &Value) -> Result<Vec<Value>, Failure> {
    let messages = bot["paused"]["waiting"].as_array().into_iter().flatten();
    let mut waiting: Vec<Value> = messages
        .map(|m| {
            let from = m["from"].as_str().unwrap_or("person");
            json!({"kind": "message", "text": m["text"], "from": from, "since": m["at"]})
        })
        .collect();
    let file = crate::profile::context::path_of(call, "automationState");
    let ledger = crate::automations::scheduler::ledger(std::path::Path::new(&file))?;
    let runs = ledger["runs"].as_array().into_iter().flatten();
    for run in runs.filter(|r| r["status"] == "queued" && r["rule"]["bot"] == bot["name"]) {
        let rule = &run["rule"];
        let asked = run["trigger"]
            .get("excerpt")
            .or(run["trigger"].get("ticket"))
            .filter(|_| rule["when"] != "once");
        let text = asked.or(rule.get("prompt")).or(rule.get("preset"));
        waiting.push(json!({"kind": "run", "text": text, "from": rule["name"],
            "since": run["trigger"]["at"], "run": run["id"]}));
    }
    waiting.sort_by_key(|w| w["since"].as_str().unwrap_or_default().to_owned());
    Ok(waiting)
}
