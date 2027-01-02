//! What of a bot waits on the person: its Home on the phone, and every bot's in one list (`mesa bots
//! needs`). Like the desktop's openWaits, count an item once even when its worker has several
//! questions, and add only prompts and questions not on an item.

use std::collections::HashSet;
use std::process::ExitCode;

use serde_json::{Value, json};

use super::View;
use crate::agents::reading::turns::first_line_of;
use crate::bots::{advisor, crew, items, list::to_settle, note, proposals, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::tasks::file::is_closed;

/// What only the app's cards answer a need with, and the list orders it by.
const CARD: [&str; 9] = [
    "bot",
    "kind",
    "at",
    "item",
    "question",
    "advice",
    "proposal",
    "improvements",
    "state",
];

/// What tells what waits on the person, read once across all bots.
pub(crate) struct Waits {
    pub(crate) view: View,
    pub(crate) bots: Vec<Value>,
    proposals: Vec<Value>,
    advice: Vec<Value>,
    improvements: Option<Value>,
}

impl Waits {
    /// With the sessions as `board` shows them now.
    pub(crate) fn read(call: &Call, bots: &[Value], board: Vec<Value>) -> Result<Waits, Failure> {
        Ok(Waits {
            view: View {
                board,
                ..View::still(call)?
            },
            bots: bots.to_vec(),
            proposals: proposals::store::open(call)?,
            advice: advisor::store::list_all(call)?,
            improvements: crate::library::bots::accept::improvements(call)
                .ok()
                .map(|(news, _)| news),
        })
    }

    /// What every bot waits for, the oldest first.
    pub(crate) fn all(&self) -> Vec<Value> {
        let mut all: Vec<Value> = self.bots.iter().flat_map(|bot| self.of(bot).0).collect();
        all.sort_by_key(|need| need["at"].as_str().unwrap_or_default().to_owned());
        all
    }

    /// What `bot` waits on the person for, and its items in progress.
    pub(crate) fn of(&self, bot: &Value) -> (Vec<Value>, Vec<Value>) {
        let view = &self.view;
        let name = bot["name"].as_str().unwrap_or_default();
        let home = view.crew.home(name).and_then(|r| r["id"].as_str());
        let mut needs = Vec::new();
        let mut progress = Vec::new();
        // Every open question and prompt of an item's worker is already in View::needs.
        let mut covered = HashSet::new();
        for item in view.items(&items::graph(bot)) {
            let (group, reasons) = view.group(item);
            let worker = item["worker"].as_str();
            if super::aside(item, &reasons).is_some() {
                covered.extend(worker);
                continue;
            }
            if !matches!(group, "needsYou" | "inProgress") {
                continue;
            }
            let chat = items::findings::chat(&view.crew, item);
            let chat = chat.as_ref().and_then(|chat| chat["session"].as_str());
            let session = worker.or(chat).or(home);
            let mut row = json!({"id": item["id"], "number": item["number"],
                "title": item["title"], "session": session});
            // View puts gates first, then questions, then a pending prompt.
            if let Some(first) = reasons.first() {
                covered.extend(worker);
                let mut at = &first[first["kind"].as_str().unwrap_or_default()]["at"];
                if first["kind"] == "gate" {
                    row["gate"] = first["gate"]["id"].clone();
                    row["detail"] = first["gate"]["question"].clone();
                } else if first["kind"] == "question" {
                    row["detail"] = first["question"]["text"].clone();
                } else if first["kind"] == "handed" {
                    row["detail"] = json!("Handed over to you");
                    at = &first["at"];
                } else {
                    row["detail"] = json!(prompt(&first["state"]));
                    let session = view.session(&first["session"]);
                    at = session.map_or(&Value::Null, |r| &r["lastState"]["at"]);
                }
                row["at"] = at.clone();
                row["kind"] = json!("item");
                row["item"] = view.row(item);
                needs.push(row);
            } else {
                progress.push(row);
            }
        }
        for q in view.questions_for(bot) {
            if !covered.contains(q["child"].as_str().unwrap_or_default()) {
                needs.push(
                    json!({"id": q["id"], "title": q["text"], "session": q["child"],
                    "at": q["at"], "kind": "question", "question": q}),
                );
            }
        }
        for row in &view.board {
            let id = row["id"].as_str().unwrap_or_default();
            if row["managed"] == true
                && crate::sessions::input::send::waiting(row)
                && view.crew.bot_of(id) == Some(name)
                && !covered.contains(id)
            {
                let title = if Some(id) == home {
                    "Home chat".to_owned()
                } else {
                    crate::sessions::record::store::title(row, id)
                };
                let state = &row["lastState"];
                needs.push(
                    json!({"id": id, "title": title, "detail": prompt(&state["state"]),
                    "session": id, "at": state["at"], "kind": "prompt", "state": state["state"]}),
                );
            }
        }
        let settles = to_settle(bot, &self.proposals, &self.advice);
        needs.extend(settles.map(|entry| self.settlement(bot, entry)));
        let news = self.improvements.as_ref().and_then(Value::as_array);
        let news = news.into_iter().flatten().find(|n| {
            n["bot"] == bot["name"] && n["waits"].as_array().is_some_and(|w| !w.is_empty())
        });
        if let Some(news) = news {
            needs.push(
                json!({"id": "improvements", "title": "Review company changes on your Mac",
                "at": news["at"], "kind": "improvements", "improvements": news}),
            );
        }
        for need in &mut needs {
            need["bot"] = bot["name"].clone();
        }
        (needs, progress)
    }

    /// The items of `graph` that closed after `since`, each with when, and the sessions that worked on them.
    pub(crate) fn closed(&self, graph: &str, since: &str) -> (Vec<(&Value, Value)>, Vec<&str>) {
        let items = self.view.items(graph).filter(|t| is_closed(t));
        let items = items.map(|item| (item, super::closed_at(item)));
        let items: Vec<(&Value, Value)> =
            items.filter(|(_, at)| at.as_str() >= Some(since)).collect();
        let workers = items.iter().filter_map(|(item, _)| item["worker"].as_str());
        let workers = workers.collect();
        (items, workers)
    }

    /// What the worker `id` reported last.
    pub(crate) fn report(&self, id: &str) -> &Value {
        &self.view.reports["latest"][id]
    }

    /// A proposal of `bot`, or a question left by it as an advisor.
    fn settlement(&self, bot: &Value, entry: &Value) -> Value {
        if entry["session"].is_string() {
            return json!({"id": entry["id"], "title": entry["reason"], "detail": "Proposal",
                "session": entry["session"], "at": entry["at"], "kind": "proposal",
                "proposal": proposals::command::named(bot, entry)});
        }
        let title = entry
            .get("title")
            .or(entry.get("text"))
            .unwrap_or(&entry["reason"]);
        json!({"id": entry["id"], "title": first_line_of(title.as_str().unwrap_or("Review advice")),
            "detail": "Advisor", "session": entry["author"]["session"], "at": entry["at"],
            "kind": "advice", "advice": advisor::log::shown(entry, &self.bots)})
    }
}

/// Every bot's Home on the phone, with the phone listener's current board.
pub(crate) fn list(call: &Call, bots: &[Value], board: Vec<Value>) -> Result<Vec<Value>, Failure> {
    let config = crate::profile::config::opened(call)?;
    let waits = Waits::read(call, bots, board)?;
    let home = |bot: &Value| {
        let body = note::body(&config, bot["name"].as_str().unwrap_or_default());
        let mut row = home(&waits, bot, body.as_deref().unwrap_or_default());
        if body.is_err() {
            row["purpose"] = json!("Could not read this bot's note on the Mac.");
        }
        row
    };
    Ok(bots.iter().map(home).collect())
}

/// `mesa bots needs`: what waits on the person from every bot, the oldest first.
pub(crate) fn needs(call: &Call) -> Result<ExitCode, Failure> {
    let bots = store::list(call)?;
    let needs = match bots.is_empty() {
        true => Vec::new(),
        false => {
            proposals::store::expire(call)?;
            let mut needs = Waits::read(call, &bots, crew::board(call)?)?.all();
            for need in needs.iter_mut().filter(|need| need["kind"] == "proposal") {
                proposals::command::staled(call, &bots, &mut need["proposal"])?;
            }
            needs
        }
    };
    let line = |need: &Value| {
        let text = |key: &str| need[key].as_str().unwrap_or_default();
        let short =
            |key: &str| crate::shared::text::untrusted::short(text(key), 120).unwrap_or_default();
        let detail = match need["detail"].is_string() {
            true => format!(": {}", short("detail")),
            false => String::new(),
        };
        format!(
            "{}  {}  {}{detail}",
            text("at"),
            text("bot"),
            short("title")
        )
    };
    let text = match needs.is_empty() {
        true => "nothing waits on you".to_owned(),
        false => needs.iter().map(line).collect::<Vec<_>>().join("\n"),
    };
    Ok(say_data(call.json, &json!({"needs": needs}), &text))
}

pub(crate) fn prompt(state: &Value) -> &'static str {
    if state == "waiting-permission" {
        "Asks permission"
    } else {
        "Asks a question"
    }
}

fn home(waits: &Waits, bot: &Value, body: &str) -> Value {
    let name = bot["name"].as_str().unwrap_or_default();
    let home = waits.view.crew.home(name).map(|r| &r["id"]);
    let (mut needs, progress) = waits.of(bot);
    for need in needs.iter_mut().filter_map(Value::as_object_mut) {
        need.retain(|key, _| !CARD.contains(&key.as_str()));
    }
    json!({"id": bot["id"], "name": name, "purpose": first_line_of(note::text::purpose(body)),
        "home": home, "paused": store::is_paused(bot), "needsYou": needs.len(), "needs": needs,
        "inProgress": progress})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots::crew::Crew;
    use std::collections::HashMap;

    #[test]
    fn phone_bot_home_counts_each_item_once_and_opens_its_gate_or_worker() {
        let bot = json!({"name": "scout", "id": "b1"});
        let task = |number, worker| {
            json!({"graph":"bot-b1", "number":number, "id":format!("t{number}"),
            "title":"Check tides", "state":"running", "worker":worker})
        };
        let view = View {
            tasks: vec![
                task(1, "work0001"),
                task(2, "work0002"),
                task(3, "work0003"),
                json!({"graph":"bot-b1", "number":4, "id":"t4", "title":"Count boats", "state":"running",
                    "activity":[{"kind":"added", "by":"chat0001"}]}),
            ],
            gates: vec![json!({"id":"g1","task":"t1","question":"Ship?"})],
            reports: json!({"questions":[{"id":"q1","parent":"home0001","child":"work0002","text":"When?"},
                {"id":"q2","parent":"work0002","child":"helper01","text":"Wind?"},
                {"id":"q3","parent":"other001","child":"helper02","text":"Rain?"}]}),
            crew: Crew::of(vec![
                json!({"id":"home0001", "bot":"scout"}),
                json!({"id":"work0002", "parent":"home0001"}),
                json!({"id":"chat0001", "bot":"scout", "botChat":true, "name":"Boats"}),
            ]),
            board: vec![
                json!({"managed":true,"id":"work0002","lastState":{"state":"waiting-permission"}}),
                json!({"managed":true,"id":"home0001","lastState":{"state":"waiting-question"}}),
                json!({"managed":true,"id":"other001","lastState":{"state":"waiting-question"}}),
            ],
            waits: vec![],
            stale: HashMap::new(),
        };
        let waits = Waits {
            view,
            bots: vec![bot.clone()],
            proposals: vec![
                json!({"id": "p1", "bot": "b1", "reason": "Less often", "session": "home0001",
                "kind": "heartbeat", "from": null, "to": {}, "at": "2026-01-01T08:00:00.000Z"}),
            ],
            advice: Vec::new(),
            improvements: None,
        };
        let row = home(
            &waits,
            &bot,
            "## Purpose\nWatch tides\nMore\n## Memory\nPrivate",
        );
        assert_eq!(row["purpose"], "Watch tides");
        assert_eq!(row["home"], "home0001");
        assert_eq!(row["needsYou"], 5);
        // What the app answers it with stays off the phone.
        assert!(row["needs"][0].get("item").is_none() && row["needs"][0].get("at").is_none());
        // Its number tells the phone which rows are items.
        assert_eq!(row["needs"][0]["number"], 1);
        assert!(row["needs"][2].get("number").is_none() && row["paused"] == false);
        assert_eq!(row["needs"][2]["session"], "helper01");
        assert_eq!(row["needs"][3]["session"], "home0001");
        assert_eq!(row["needs"][0]["gate"], "g1");
        assert_eq!(row["needs"][1]["session"], "work0002");
        assert_eq!(row["needs"][1]["detail"], "When?");
        assert_eq!(row["needs"][4]["detail"], "Proposal");
        let all = waits.all();
        let kinds: Vec<&Value> = all.iter().map(|n| &n["kind"]).collect();
        // The gate has no time of its own here, so it is the oldest.
        assert_eq!(kinds[0], "item");
        assert!(all.iter().all(|n| n["bot"] == "scout"));
        assert_eq!(all.last().unwrap()["proposal"]["bot"], "scout");
        assert_eq!(row["inProgress"][0]["session"], "work0003");
        assert_eq!(row["inProgress"][1]["session"], "chat0001");
    }
}
