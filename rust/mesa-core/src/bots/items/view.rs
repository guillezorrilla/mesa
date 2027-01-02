//! `mesa bots items` and `mesa bots items show`: a bot's items as the person reads them, by what
//! each needs, and one with everything that happened to it.

pub(crate) mod group;
pub(crate) mod home;

use std::collections::HashMap;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::crew::{self, Crew};
use crate::bots::{items, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::tasks::activity::{self, is_item};
use crate::tasks::file::is_closed;

/// How many closed items are listed without `--all`.
const CLOSED: usize = 12;
/// Each group's key and what a person reads above it.
const GROUPS: [(&str, &str); 5] = [
    ("needsYou", "Needs you"),
    ("inProgress", "In progress"),
    ("findings", "Findings"),
    ("planned", "Planned"),
    ("closed", "Closed"),
];

/// What an item's row is made of, read once.
pub(crate) struct View {
    tasks: Vec<Value>,
    gates: Vec<Value>,
    reports: Value,
    crew: Crew,
    board: Vec<Value>,
    /// What the bots wait for that holds an item up (bots/waits).
    waits: Vec<Value>,
    /// After how many days without a change each bot's items are stale, by their graph.
    stale: HashMap<String, i64>,
}

impl View {
    /// The profile's tasks, and what the sessions on those that `wanted` takes are doing.
    fn load(call: &Call, wanted: impl Fn(&Value) -> bool) -> Result<View, Failure> {
        let read = crate::tasks::commands::read(call, &items::file(call))?;
        let mut view = View::of(call, read, &wanted)?;
        super::findings::recognize(call, &view.crew, &mut view.tasks, wanted);
        Ok(view)
    }

    fn of(
        call: &Call,
        (tasks, gates): (Vec<Value>, Vec<Value>),
        wanted: impl Fn(&Value) -> bool,
    ) -> Result<View, Failure> {
        let running = |t: &Value| !is_closed(t) && t["worker"].is_string();
        // Only the board's look knows that a session waits on the person now.
        let board = match tasks.iter().any(|t| is_item(t) && wanted(t) && running(t)) {
            true => crew::board(call)?,
            false => Vec::new(),
        };
        let file = crate::profile::context::path_of(call, "reports");
        let file = std::path::Path::new(&file);
        let reports = match crate::reports::ledger::read(file) {
            Some(Ok(state)) => state.unwrap_or_default(),
            Some(Err(message)) => return Err(Failure::new("invalid_config", message)),
            None => return Err(crate::profile::fresh::unread(file)),
        };
        let bots = store::list(call)?;
        let stale = bots.iter().filter_map(|bot| {
            Some((
                items::graph(bot),
                bot["staleDays"].as_i64().filter(|n| *n > 0)?,
            ))
        });
        Ok(View {
            stale: stale.collect(),
            tasks,
            gates,
            reports,
            crew: Crew::load(call)?,
            board,
            waits: crate::bots::waits::of_items(call)?,
        })
    }

    fn items(&self, graph: &str) -> impl Iterator<Item = &Value> {
        self.tasks
            .iter()
            .filter(move |t| is_item(t) && t["graph"] == graph)
    }

    /// Session `id` as its board row, else as its record.
    fn session(&self, id: &Value) -> Option<&Value> {
        let row = self.board.iter().find(|r| r["id"] == *id);
        row.or_else(|| self.crew.record(id.as_str()?))
    }

    /// What `item` waits on the person for.
    fn needs(&self, item: &Value) -> Vec<Value> {
        if is_closed(item) {
            return Vec::new();
        }
        let gates = self.gates.iter();
        let gates = gates.filter(|g| g["task"] == item["id"] && g.get("resolvedAt").is_none());
        let mut needs: Vec<Value> = gates.map(|g| json!({"kind": "gate", "gate": g})).collect();
        needs.extend(items::hand::need(item));
        if !item["worker"].is_string() {
            return needs;
        }
        let worker = &item["worker"];
        let asked = crate::reports::ledger::open_questions(&self.reports);
        needs.extend(
            asked
                .filter(|q| q["child"] == *worker)
                .map(|q| json!({"kind": "question", "question": q})),
        );
        if let Some(row) = self
            .session(worker)
            .filter(|r| crate::sessions::input::send::waiting(r))
        {
            let state = &row["lastState"]["state"];
            needs.push(json!({"kind": "prompt", "session": worker, "state": state}));
        }
        needs
    }

    /// The sessions that worked on `item`, the one on it last.
    fn workers(&self, item: &Value) -> Vec<Value> {
        let earlier = item["attempts"].as_array().into_iter().flatten();
        let ids = earlier.map(|a| &a["worker"]).chain(item.get("worker"));
        ids.map(|id| {
            let session = self.session(id);
            json!({"id": id, "name": session.and_then(crate::reports::ledger::name_of),
                "state": session.map(|s| &s["lastState"]["state"])})
        })
        .collect()
    }

    /// The Home groups on desktop and phone, with the reasons each item needs the person.
    fn group(&self, item: &Value) -> (&'static str, Vec<Value>) {
        let needs = self.needs(item);
        let group = match item["state"].as_str() {
            _ if is_closed(item) => "closed",
            _ if !needs.is_empty() && aside(item, &needs).is_none() => "needsYou",
            Some("running" | "queued") => "inProgress",
            // One put aside with its gate open.
            Some("blocked") if item["worker"].is_string() => "inProgress",
            _ if item["itemKind"] == "finding" => "findings",
            _ => "planned",
        };
        (group, needs)
    }

    /// For how many days nothing changed on `item`, when its bot marks those stale: not one that
    /// waits on something, is put aside, or is worked on.
    fn stale(&self, item: &Value, row: &Value) -> Option<i64> {
        let after = self.stale.get(item["graph"].as_str()?)?;
        let held = ["snoozedUntil", "waiting"]
            .iter()
            .any(|key| row.get(key).is_some());
        let works = self
            .session(&item["worker"])
            .is_some_and(|r| r["lastState"]["state"] == "working");
        let quiet = matches!(
            row["group"].as_str(),
            Some("inProgress" | "findings" | "planned")
        );
        if !quiet || held || works || row["fix"]["state"] == "open" {
            return None;
        }
        items::stale::days(item, *after)
    }

    fn row(&self, item: &Value) -> Value {
        let (group, needs) = self.group(item);
        let until = aside(item, &needs).map(str::to_owned);
        let mut row = json!({"id": item["id"], "number": item["number"], "title": item["title"],
            "group": group, "state": item["state"], "doneMeans": item["doneMeans"],
            "deps": item["deps"], "links": item.get("links").unwrap_or(&json!([])),
            "workers": self.workers(item), "needs": needs, "createdAt": item["createdAt"],
            "unread": activity::unread(item)});
        for key in [
            "reason", "outcome", "follows", "worker", "nextStep", "itemKind", "assignee",
        ] {
            if let Some(value) = item.get(key) {
                row[key] = value.clone();
            }
        }
        if let Some(chat) = items::findings::chat(&self.crew, item) {
            row["chat"] = chat;
        }
        if group == "closed" {
            row["closedAt"] = closed_at(item);
            let of = self.tasks.iter().find(|t| t["id"] == item["duplicateOf"]);
            if let Some(of) = of {
                row["duplicateOf"] = of["number"].clone();
            }
        }
        let wait = self.waits.iter().find(|w| w["item"] == item["id"]);
        if let Some(wait) = wait.filter(|_| group != "closed") {
            row["waiting"] = wait.clone();
        }
        if let Some(fix) = items::fix::standing(&self.crew, item) {
            row["fix"] = fix;
        }
        if items::fix::pending(item) {
            row["fixPending"] = json!(true);
        }
        if let Some(back) = items::outcome::came_back(item) {
            row["cameBack"] = back;
        }
        if items::recheck::is_open_finding(item) {
            if let Some(confirmed) = item.get("confirmed") {
                row["confirmed"] = confirmed.clone();
            }
            if let Some(missed) = items::recheck::unconfirmed(item) {
                row["unconfirmed"] = json!(missed);
            }
        }
        if let Some(until) = until {
            row["snoozedUntil"] = json!(until);
        }
        if let Some(days) = self.stale(item, &row) {
            row["stale"] = json!(days);
        }
        row
    }
}

/// Until when the person put `item` aside: a prompt its worker waits on, or a question it asked since,
/// brings it back meanwhile, as an ask its activity has does for good (tasks/activity.rs).
fn aside<'a>(item: &'a Value, needs: &[Value]) -> Option<&'a str> {
    let asks = |need: &Value| match need["kind"].as_str() {
        Some("prompt") => true,
        Some("question") => items::snooze::asked_since(item, &need["question"]),
        _ => false,
    };
    items::snooze::until(item).filter(|_| !needs.iter().any(asks))
}

fn closed_at(item: &Value) -> Value {
    let mut moves = activity::entries(item).iter().rev();
    moves
        .find(|e| e["kind"] == "state")
        .map_or(Value::Null, |e| e["at"].clone())
}

fn line(row: &Value) -> String {
    let text = |key: &str| row[key].as_str().unwrap_or_default();
    let new = if row["unread"] == true { "  (new)" } else { "" };
    let mut line = format!(
        "{}  {}  {}  {}{new}",
        items::label(row),
        text("id"),
        items::outcome::said(row).unwrap_or(text("state")),
        text("title")
    );
    // Whoever compares what it sees now with what was closed needs to know why.
    if row["group"] == "closed" && row["reason"].is_string() {
        line.push_str(&format!("  ({})", activity::line(&row["reason"])));
    }
    if row["duplicateOf"].is_number() {
        line.push_str(&format!("  (of #{})", row["duplicateOf"]));
    }
    if let Some(until) = row["snoozedUntil"].as_str() {
        line.push_str(&format!("  (snoozed until {until})"));
    }
    if let Some(days) = row["stale"].as_i64() {
        line.push_str(&format!("  (stale: no change for {days} days)"));
    }
    if let Some(missed) = row["unconfirmed"].as_u64() {
        line.push_str(&format!("  (not seen by the last {missed} checks)"));
    }
    if items::hand::is_persons(row) {
        line.push_str("  (the person's)");
    }
    if let Some(why) = row["waiting"]["reason"].as_str() {
        line.push_str(&format!("  ({why})"));
    }
    if let Some(title) = row["chat"]["title"].as_str() {
        line.push_str(&format!("  (from the chat {title})"));
    }
    if row["fix"].is_object() {
        line.push_str(&format!("  ({})", items::fix::line(&row["fix"])));
    }
    line
}

/// What of `bot` waits on the person beside a prompt its sessions show: how many things, and the
/// sessions on the items among them, whose prompts are not one more. With it the titles of its
/// items, the closed ones the list shows among them.
pub(crate) fn glance(view: &View, bot: &Value, others: usize) -> (Value, Vec<Value>) {
    let graph = items::graph(bot);
    let own = view.items(&graph);
    let (mut closed, open): (Vec<&Value>, Vec<&Value>) = own.partition(|t| is_closed(t));
    closed.sort_by_key(|t| std::cmp::Reverse(closed_at(t).as_str().unwrap_or_default().to_owned()));
    let mut count = others;
    let mut sessions = Vec::new();
    let mut asked = Vec::new();
    for item in &open {
        let needs = view.needs(item);
        if needs.iter().all(|need| need["kind"] == "prompt") {
            continue;
        }
        // What one put aside asks is no thing of its own either.
        if aside(item, &needs).is_none() {
            count += 1;
            sessions.extend(item["worker"].as_str());
        }
        asked.extend(
            needs
                .iter()
                .filter_map(|need| need["question"]["id"].as_str())
                .map(str::to_owned),
        );
    }
    count += view
        .questions_for(bot)
        .filter(|q| {
            q["id"]
                .as_str()
                .is_none_or(|id| !asked.iter().any(|a| a == id))
        })
        .count();
    let titles = open.iter().chain(closed.iter().take(CLOSED));
    let titles = titles.map(|t| t["title"].clone()).collect();
    (json!({"count": count, "sessions": sessions}), titles)
}

impl View {
    /// Include coordinators and earlier Home sessions belonging to this bot.
    fn questions_for<'a>(&'a self, bot: &'a Value) -> impl Iterator<Item = &'a Value> {
        crate::reports::ledger::open_questions(&self.reports).filter(move |q| {
            q["parent"]
                .as_str()
                .and_then(|id| self.crew.bot_of(id))
                .is_some_and(|name| bot["name"] == name)
        })
    }

    /// The profile's items, with no look at what their sessions do now.
    pub(crate) fn still(call: &Call) -> Result<View, Failure> {
        let (read, _) = crate::tasks::commands::look(call, &items::file(call))?;
        View::of(call, read, |_| false)
    }
}

pub(crate) fn list(call: &Call) -> Result<ExitCode, Failure> {
    let bot = store::get(call, call.arg("name"))?;
    let graph = items::graph(&bot);
    let view = View::load(call, |t| t["graph"] == graph)?;
    let words = call.values.value("search").map(str::to_lowercase);
    let words: Option<Vec<&str>> = words.as_deref().map(|w| w.split_whitespace().collect());
    let found = |t: &&Value| words.as_deref().is_none_or(|words| matches(t, words));
    let own = view.items(&graph).filter(found);
    let mut rows: Vec<Value> = own.map(|t| view.row(t)).collect();
    let mut data = json!({"bot": bot["name"]});
    let mut lines = Vec::new();
    for (group, said) in GROUPS {
        let mut of: Vec<Value> = rows.extract_if(.., |r| r["group"] == group).collect();
        let count = of.len();
        if group == "closed" {
            of.sort_by_key(|r| {
                let at = r["closedAt"].as_str().unwrap_or_default().to_owned();
                std::cmp::Reverse((at, r["number"].as_u64()))
            });
            if !call.values.given("all") && words.is_none() {
                of.truncate(CLOSED);
            }
            data["closedCount"] = json!(count);
        }
        if count > 0 {
            lines.push(format!("{said} ({count})"));
            lines.extend(of.iter().map(|r| format!("  {}", line(r))));
            if of.len() < count {
                lines.push("  (--all lists the rest)".to_owned());
            }
        }
        data[group] = json!(of);
    }
    if lines.is_empty() {
        lines.push(
            if words.is_some() {
                "no item has those words"
            } else {
                "no items"
            }
            .to_owned(),
        );
    }
    Ok(say_data(call.json, &data, &lines.join("\n")))
}

/// Whether `item` has each of `words`, in small letters, in its number, its title or its texts.
fn matches(item: &Value, words: &[&str]) -> bool {
    let links = item["links"].as_array().into_iter().flatten();
    let entries = activity::entries(item).iter();
    let texts = ["title", "doneMeans", "nextStep", "reason"].map(|key| &item[key]);
    let texts = texts.into_iter().chain(links.map(|l| &l["url"]));
    let said = entries.flat_map(|e| [&e["text"], &e["option"]]);
    let mut all = items::label(item);
    for text in texts.chain(said).filter_map(Value::as_str) {
        all.push('\n');
        all.push_str(&text.to_lowercase());
    }
    words.iter().all(|word| all.contains(word))
}

/// The item `id` as a command that changed it answers, and its line.
pub(super) fn row_of(call: &Call, id: &str) -> Result<(Value, String), Failure> {
    let view = View::load(call, |t| t["id"] == id)?;
    let row = view.row(&view.tasks[items::position(&view.tasks, id)?]);
    let line = line(&row);
    Ok((row, line))
}

pub(crate) fn said(call: &Call, id: &str) -> Result<ExitCode, Failure> {
    let (row, line) = row_of(call, id)?;
    Ok(say_data(call.json, &row, &line))
}

/// What the item `id` waits on the person for.
pub(super) fn needs_of(call: &Call, id: &str) -> Result<Vec<Value>, Failure> {
    let view = View::load(call, |t| t["id"] == id)?;
    Ok(view.needs(&view.tasks[items::position(&view.tasks, id)?]))
}

pub(crate) fn show(call: &Call) -> Result<ExitCode, Failure> {
    let id = call.arg("id");
    let (tasks, _) = crate::tasks::commands::peek(&items::file(call))?;
    let wanted = tasks[items::position(&tasks, id)?]["id"].clone();
    let view = View::load(call, |t| t["id"] == wanted)?;
    let item = &view.tasks[items::position(&view.tasks, id)?];
    let owner = items::bot_of(call, item)?;
    let bot = owner.as_ref().map(|b| b["name"].clone());
    if let Some(own) = view.crew.caller_bot().filter(|own| bot != Some(json!(own))) {
        let message = format!(
            "{own}, a bot, cannot read another bot's items, and {} is one",
            items::label(item)
        );
        return Err(Failure::usage(message));
    }
    let mut data = view.row(item);
    data["bot"] = json!(bot);
    data["link"] = json!(crate::bots::link::of(call, "bot-item", &item["id"]));
    if let Some(project) = items::findings::fix_project(&view.crew, item, owner.as_ref()) {
        data["fixProject"] = json!(project);
    }
    let on = |dep: &Value| view.tasks.iter().find(|t| t["id"] == *dep);
    let deps = item["deps"].as_array().into_iter().flatten();
    data["dependencies"] = deps
        .filter_map(on)
        .map(|d| json!({"id": d["id"], "number": d["number"], "title": d["title"], "state": d["state"]}))
        .collect();
    data["gates"] = view
        .gates
        .iter()
        .filter(|g| g["task"] == item["id"])
        .cloned()
        .collect();
    data["activity"] = named(activity::oldest_first(item), &view.crew).into();
    let text = crate::shared::formats::yaml::write(&data, None);
    Ok(say_data(call.json, &data, text.trim_end()))
}

/// `entries`, each that names a worker with what that session is called.
pub(crate) fn named(mut entries: Vec<Value>, crew: &Crew) -> Vec<Value> {
    for entry in &mut entries {
        let worker = entry["worker"].as_str().and_then(|id| crew.record(id));
        if let Some(name) = worker.and_then(crate::reports::ledger::name_of) {
            entry["workerName"] = json!(name);
        }
    }
    entries
}
