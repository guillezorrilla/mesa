//! A finding records evidence for the person. It is independent of what a bot may do.

use serde_json::{Value, json};

use crate::bots::crew::{self, Crew};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::tasks::{
    activity,
    file::{is_closed, is_open},
};

pub(super) fn next(item: &mut Value, text: &str) -> Result<(), Failure> {
    item["nextStep"] = json!(super::checked(text, "the suggested next step", 1000)?);
    Ok(())
}

pub(super) fn kind(item: &mut Value, value: &str) -> Result<(), Failure> {
    if !is_open(item) || !matches!(value, "finding" | "planned") {
        return Err(Failure::usage(
            "set kind to finding or planned on an open item",
        ));
    }
    item["itemKind"] = json!(value);
    super::stale::touch(item);
    Ok(())
}

/// Both --ready commands use the same classification as Home, before limiting the batch.
pub(crate) fn ready(call: &Call, mut tasks: Vec<Value>) -> Result<Vec<Value>, Failure> {
    tasks.retain(|t| t["state"] == "ready");
    if tasks
        .iter()
        .any(|t| activity::is_item(t) && t.get("itemKind").is_none())
    {
        recognize(call, &Crew::load(call)?, &mut tasks, |_| true);
    }
    tasks.retain(|t| t["itemKind"] != "finding" && !super::hand::is_persons(t));
    Ok(tasks)
}

pub(super) fn added_by(item: &Value) -> Option<&str> {
    let added = activity::entries(item)
        .iter()
        .find(|e| e["kind"] == "added")?;
    added["by"].as_str()
}

fn author<'a>(crew: &'a Crew, item: &Value) -> Option<&'a Value> {
    added_by(item).and_then(|id| crew.record(id))
}

/// The separate chat `item` came from, itself or a worker of it adding it: the session it goes on
/// in now, and its title.
pub(super) fn chat(crew: &Crew, item: &Value) -> Option<Value> {
    let chat = crew
        .chat_of(added_by(item)?)
        .filter(|r| crew::is_separate(r))?;
    let now = crew.record(crew.heir(chat["id"].as_str()?)).unwrap_or(chat);
    Some(json!({"session": now["id"], "title": now["name"]}))
}

/// The project a finding not yet closed is likely fixed in: its reporting session may have worked in a
/// different one from the bot's Home.
pub(super) fn fix_project(crew: &Crew, item: &Value, bot: Option<&Value>) -> Option<String> {
    if is_closed(item) || item["itemKind"] != "finding" {
        return None;
    }
    author(crew, item)
        .into_iter()
        .chain(bot)
        .filter_map(|source| source["project"].as_str())
        .find(|p| !p.is_empty() && *p != crate::sessions::record::store::GENERAL_PROJECT)
        .map(str::to_owned)
}

/// Older monitors shared Home. Match the send immediately preceding creation to a
/// recorded monitor delivery, never to a bot's current permissions or rules.
pub(super) fn recognize(
    call: &Call,
    crew: &Crew,
    tasks: &mut [Value],
    wanted: impl Fn(&Value) -> bool,
) {
    let mut ledger = None;
    for item in tasks
        .iter_mut()
        .filter(|t| activity::is_item(t) && wanted(t) && t.get("itemKind").is_none())
    {
        let Some(author) = author(crew, item) else {
            continue;
        };
        if crew::is_check(author) {
            item["itemKind"] = json!("finding");
            continue;
        }
        if !crew::is_home(author) || item["deps"].as_array().is_some_and(|v| !v.is_empty()) {
            continue;
        }
        let created = item["createdAt"].as_str().unwrap_or_default();
        let mut sends = author["events"]
            .as_array()
            .into_iter()
            .flatten()
            .rev()
            .filter(|e| e["type"] == "send" && e["at"].as_str().is_some_and(|at| at <= created));
        let Some(sent) = sends.next().filter(|s| s.get("from").is_none()) else {
            continue;
        };
        let previous = sends.next().and_then(|s| s["at"].as_str());
        // Missing history must not prevent reading or closing an item.
        let runs = ledger.get_or_insert_with(|| {
            let file = crate::profile::context::path_of(call, "automationState");
            crate::automations::scheduler::run_ledger(std::path::Path::new(&file))
                .and_then(|mut state| state.shift_remove("runs"))
                .unwrap_or_default()
        });
        if runs.as_array().into_iter().flatten().any(|run| {
            run["result"]["session"] == author["id"]
                && run["rule"]["monitor"].is_object()
                && delivered(run, sent, previous, author["view"] != "structured")
        }) {
            item["itemKind"] = json!("finding");
        }
    }
}

fn delivered(run: &Value, sent: &Value, previous: Option<&str>, terminal: bool) -> bool {
    let (Some(start), Some(end), Some(at)) = (
        run["result"]["at"].as_str(),
        run["endedAt"].as_str(),
        sent["at"].as_str(),
    ) else {
        return false;
    };
    if at < start {
        return false;
    }
    // A Terminal hook logs a send only upon dequeue. Match only the first such
    // delivery and its recorded character count, never the next unrelated turn.
    at <= end
        || (terminal
            && previous.is_none_or(|prev| prev < start)
            && sent["chars"].as_u64() == Some(crate::automations::monitor::home_chars(run) as u64))
}
