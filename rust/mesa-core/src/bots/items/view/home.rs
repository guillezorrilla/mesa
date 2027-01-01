//! A bot's Home on the phone. Like the desktop's openWaits, count an item once even when
//! its worker has several questions, and add only prompts and questions not on an item.

use std::collections::HashSet;

use serde_json::{Value, json};

use super::View;
use crate::agents::reading::turns::first_line_of;
use crate::bots::{advisor, items, list::to_settle, note, proposals};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// Read the profile once across all bots, using the phone listener's current board.
pub(crate) fn list(call: &Call, bots: &[Value], board: Vec<Value>) -> Result<Vec<Value>, Failure> {
    let config = crate::profile::config::opened(call)?;
    let view = View {
        board,
        ..View::still(call)?
    };
    let proposals = proposals::store::open(call)?;
    let advice = advisor::store::list_all(call)?;
    let improvements = crate::library::bots::accept::improvements(call).ok();
    let mut homes = Vec::new();
    for bot in bots {
        let body = note::body(&config, bot["name"].as_str().unwrap_or_default());
        let mut other = to_settle(bot, &proposals, &advice)
            .map(settlement_row)
            .collect::<Vec<_>>();
        if let Some((news, _)) = &improvements
            && news.as_array().into_iter().flatten().any(|n| {
                n["bot"] == bot["name"] && n["waits"].as_array().is_some_and(|w| !w.is_empty())
            })
        {
            other
                .push(json!({"id": "improvements", "title": "Review company changes on your Mac"}));
        }
        let mut row = home(&view, bot, body.as_deref().unwrap_or_default(), other);
        if body.is_err() {
            row["purpose"] = json!("Could not read this bot's note on the Mac.");
        }
        homes.push(row);
    }
    Ok(homes)
}

fn settlement_row(entry: &Value) -> Value {
    if entry["session"].is_string() {
        return json!({"id": entry["id"], "title": entry["reason"], "detail": "Proposal",
            "session": entry["session"]});
    }
    let title = entry
        .get("title")
        .or(entry.get("text"))
        .unwrap_or(&entry["reason"]);
    json!({"id": entry["id"], "title": first_line_of(title.as_str().unwrap_or("Review advice")),
        "detail": "Advisor", "session": entry["author"]["session"]})
}

fn prompt(state: &Value) -> &'static str {
    if state == "waiting-permission" {
        "Asks permission"
    } else {
        "Asks a question"
    }
}

fn home(view: &View, bot: &Value, body: &str, other: Vec<Value>) -> Value {
    let name = bot["name"].as_str().unwrap_or_default();
    let home = view.crew.home(name).and_then(|r| r["id"].as_str());
    let mut needs = Vec::new();
    let mut progress = Vec::new();
    // Every open question and prompt of an item's worker is already in View::needs.
    let mut covered = HashSet::new();
    for item in view.items(&items::graph(bot)) {
        let (group, reasons) = view.group(item);
        if !matches!(group, "needsYou" | "inProgress") {
            continue;
        }
        let worker = item["worker"].as_str();
        let chat = items::findings::chat(&view.crew, item);
        let chat = chat.as_ref().and_then(|chat| chat["session"].as_str());
        let session = worker.or(chat).or(home);
        let mut row = json!({"id": item["id"], "title": item["title"], "session": session});
        // View puts gates first, then questions, then a pending prompt.
        if let Some(first) = reasons.first() {
            covered.extend(worker);
            if first["kind"] == "gate" {
                row["gate"] = first["gate"]["id"].clone();
                row["detail"] = first["gate"]["question"].clone();
            } else if first["kind"] == "question" {
                row["detail"] = first["question"]["text"].clone();
            } else if first["kind"] == "handed" {
                row["detail"] = json!("Handed over to you");
            } else {
                row["detail"] = json!(prompt(&first["state"]));
            }
            needs.push(row);
        } else {
            progress.push(row);
        }
    }
    for q in view.questions_for(bot) {
        if !covered.contains(q["child"].as_str().unwrap_or_default()) {
            needs.push(json!({"id": q["id"], "title": q["text"], "session": q["child"]}));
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
            let detail = prompt(&row["lastState"]["state"]);
            needs.push(json!({"id": id, "title": title, "detail": detail, "session": id}));
        }
    }
    needs.extend(other);
    json!({"id": bot["id"], "name": name, "purpose": first_line_of(note::text::purpose(body)),
        "home": home, "needsYou": needs.len(), "needs": needs, "inProgress": progress})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots::crew::Crew;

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
        };
        let row = home(
            &view,
            &bot,
            "## Purpose\nWatch tides\nMore\n## Memory\nPrivate",
            vec![],
        );
        assert_eq!(row["purpose"], "Watch tides");
        assert_eq!(row["home"], "home0001");
        assert_eq!(row["needsYou"], 4);
        assert_eq!(row["needs"][2]["session"], "helper01");
        assert_eq!(row["needs"][3]["session"], "home0001");
        assert_eq!(row["needs"][0]["gate"], "g1");
        assert_eq!(row["needs"][1]["session"], "work0002");
        assert_eq!(row["needs"][1]["detail"], "When?");
        assert_eq!(row["inProgress"][0]["session"], "work0003");
        assert_eq!(row["inProgress"][1]["session"], "chat0001");
    }
}
