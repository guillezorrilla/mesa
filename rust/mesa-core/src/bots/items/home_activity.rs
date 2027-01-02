//! What a bot's Home chat shows between its messages (`activity` of `mesa chat`): what happened to
//! the bot's items, and a header for each run one of its rules started.

use std::path::Path;

use serde_json::{Value, json};

use crate::bots::crew::{Crew, is_home};
use crate::bots::items::view;
use crate::bots::{items, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::tasks::activity;

/// The files it is made from, for a follow to look at again when one changes.
pub(crate) const FILES: [&str; 3] = ["tasks", "reports", "automationState"];

/// The entries of the Home `record`, oldest first, as far back as `messages` go when there are
/// `more` before them; none for a session that is no bot's Home.
pub(crate) fn of(
    call: &Call,
    record: &Value,
    messages: &[Value],
    more: bool,
) -> Result<Option<Vec<Value>>, Failure> {
    let Some(name) = record["bot"].as_str().filter(|_| is_home(record)) else {
        return Ok(None);
    };
    let Ok(bot) = store::get(call, name) else {
        // Removed: its Home has ended, and its items are no bot's.
        return Ok(None);
    };
    let first = messages.iter().find_map(|m| m["at"].as_str());
    let started = record["startedAt"].as_str().unwrap_or_default();
    let since = match first {
        Some(first) if more || first < started => first,
        _ => started,
    };
    let until = record["endedAt"].as_str();
    let mut all = item_entries(call, &bot)?;
    all.extend(run_headers(call, record)?);
    all.retain(|e| {
        let at = e["at"].as_str().unwrap_or_default();
        at >= since && until.is_none_or(|until| at <= until)
    });
    all.sort_by_key(|e| e["at"].as_str().unwrap_or_default().to_owned());
    Ok(Some(all))
}

/// Each entry of `bot`'s items, with the item it is of.
fn item_entries(call: &Call, bot: &Value) -> Result<Vec<Value>, Failure> {
    let (tasks, _) = crate::tasks::commands::read(call, &items::file(call))?;
    let crew = Crew::load(call)?;
    let graph = items::graph(bot);
    let own = |t: &&Value| activity::is_item(t) && t["graph"] == graph;
    Ok(tasks
        .iter()
        .filter(own)
        .flat_map(|item| entries(item, &crew))
        .collect())
}

/// What happened to `item` that a chat shows, each with the item it is of.
pub(crate) fn entries(item: &Value, crew: &Crew) -> Vec<Value> {
    let of = json!({"id": item["id"], "number": item["number"], "title": item["title"]});
    let all = view::named(activity::entries(item).to_vec(), crew);
    let mut shown = Vec::new();
    for (at, mut entry) in all.into_iter().enumerate() {
        // Between pending and ready it stays Planned.
        let planned = |key: &str| entry[key] == "pending" || entry[key] == "ready";
        if entry["kind"] == "state" && planned("from") && planned("to") {
            continue;
        }
        // The person's comment is a message of the chat already.
        if entry["kind"] == "comment" && entry["by"] == activity::PERSON {
            continue;
        }
        entry["id"] = json!(format!("{}:{at}", item["number"]));
        entry["item"] = of.clone();
        shown.push(entry);
    }
    shown
}

/// A header for each run of a rule that asked the Home `record`, or one it was resumed from, as
/// their chat is one.
fn run_headers(call: &Call, record: &Value) -> Result<Vec<Value>, Failure> {
    let file = crate::profile::context::path_of(call, "automationState");
    let ledger = crate::automations::scheduler::ledger(Path::new(&file))?;
    let runs = ledger["runs"].as_array().into_iter().flatten();
    let folder = crate::bots::crew::sessions(call);
    let mut ids = vec![record["id"].clone()];
    let mut from = record["resumedFrom"].as_str().map(str::to_owned);
    while let Some(earlier) = from.and_then(|id| crate::sessions::record::store::get(&folder, &id))
    {
        ids.push(earlier["id"].clone());
        from = earlier
            .get("resumedFrom")
            .and_then(Value::as_str)
            .map(str::to_owned);
    }
    let asked = |r: &&Value| r["rule"]["run"] == "ask" && ids.contains(&r["result"]["session"]);
    Ok(runs.filter(asked).map(header).collect())
}

fn header(run: &Value) -> Value {
    let (rule, trigger) = (&run["rule"], &run["trigger"]);
    let at = run["result"].get("at").unwrap_or(&run["startedAt"]);
    let (source, event) = source_and_event(rule, trigger);
    let mut header = json!({"id": format!("run:{}", run["id"].as_str().unwrap_or_default()),
        "at": at, "kind": "run", "source": source, "rule": rule["name"]});
    if let Some(event) = event {
        header["event"] = json!(event);
    }
    for (key, value) in [("preset", rule.get("preset")), ("url", trigger.get("url"))] {
        if let Some(value) = value {
            header[key] = value.clone();
        }
    }
    header
}

/// Where the run came from, and what happened there; a schedule has no event.
fn source_and_event(rule: &Value, trigger: &Value) -> (&'static str, Option<String>) {
    let text = |key: &str| trigger[key].as_str().unwrap_or_default();
    match text("kind") {
        "manual" => ("Manual", None),
        "pr" => {
            let released = text("event") == "released";
            let url = text(if released { "url" } else { "prUrl" });
            let bitbucket = url.starts_with("https://bitbucket.org/");
            let source = if bitbucket { "Bitbucket" } else { "GitHub" };
            if released {
                return (source, Some(format!("Released {}", text("tag"))));
            }
            let event = text("event").replace('-', " ");
            (source, Some(format!("PR #{} {event}", trigger["pr"])))
        }
        "ticket" => {
            let (provider, key) =
                crate::tickets::item::qualified(text("value")).unwrap_or(("", text("value")));
            let mut names = crate::tickets::views::PROVIDERS.iter();
            let source = names.find(|(id, _)| *id == provider);
            let source = source.map_or("Ticket", |(_, name)| name);
            (source, Some(format!("New ticket {key}")))
        }
        "asked" => {
            let on = match trigger["pr"].as_f64() {
                Some(_) => format!("PR #{}", trigger["pr"]),
                None => crate::tickets::item::qualified(text("ticket"))
                    .map_or(text("ticket"), |(_, key)| key)
                    .to_owned(),
            };
            let place = crate::bots::asks::settings::name_of(text("source"));
            (place, Some(format!("Asked on {on}")))
        }
        "once" => ("Wait", Some(crate::bots::waits::wake::outcome(trigger))),
        "file" => {
            let file = rule["file"].as_str().unwrap_or_default();
            ("File", Some(format!("{file} changed")))
        }
        "state" => {
            let event = format!("Session {} is {}", text("session"), text("value"));
            ("Session", Some(event))
        }
        _ => ("Scheduled", None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_says_where_it_came_from() {
        let run = |trigger: Value| {
            let run = json!({"id": "01A", "startedAt": "1", "result": {"at": "2"},
                "rule": {"name": "tides", "file": "tides.md"}, "trigger": trigger});
            let header = header(&run);
            assert_eq!(
                (&header["at"], &header["rule"]),
                (&json!("2"), &json!("tides"))
            );
            let text = |key: &str| header[key].as_str().unwrap_or_default().to_owned();
            (text("source"), text("event"))
        };
        for (trigger, source, event) in [
            (json!({"kind": "cron", "value": "x"}), "Scheduled", ""),
            (
                json!({"kind": "pr", "pr": 7, "event": "check-failed", "prUrl": "https://github.com/acme/web/pull/7"}),
                "GitHub",
                "PR #7 check failed",
            ),
            (
                json!({"kind": "pr", "tag": "v1.1.0", "event": "released", "url": "https://bitbucket.org/ws/web/commits/tag/v1.1.0"}),
                "Bitbucket",
                "Released v1.1.0",
            ),
            (
                json!({"kind": "ticket", "value": "jira:LC-12"}),
                "Jira",
                "New ticket LC-12",
            ),
            (
                json!({"kind": "file", "value": "x"}),
                "File",
                "tides.md changed",
            ),
        ] {
            assert_eq!(run(trigger), (source.to_owned(), event.to_owned()));
        }
    }
}
