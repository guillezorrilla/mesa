//! `mesa bots items hand`: an open item given to another bot, which is woken, or to the person, who is
//! not. Its links, comments and history stay. A worker at work on it goes on under the bot that started
//! it, so no bot gets a worker that may do more than it may itself; its report still settles the item,
//! and the bot that has the item then is told.

use std::process::ExitCode;

use serde_json::{Value, json};

use super::{bot_of, checked, graph, label, owned, position, view};
use crate::bots::crew::{Crew, guard};
use crate::bots::{groups, home, store, usage};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, add_warning, say_data};
use crate::sessions::input::send;
use crate::tasks::activity::{self, PERSON};
use crate::tasks::commands::{change, peek};
use crate::tasks::file::{is_closed, with_states};

const NOTE_CHARS: usize = 2_000;
/// How often bots hand one item to the same bot before the person has to look at it.
const ROUNDS: usize = 3;

/// Whether the person has `item`: none of its bot's sessions starts it then.
pub(crate) fn is_persons(item: &Value) -> bool {
    item["assignee"] == PERSON
}

/// What a bot's handover of `item` asks of the person; none for one they took themselves.
pub(super) fn need(item: &Value) -> Option<Value> {
    let handed = |e: &&Value| e["kind"] == "handed";
    let last = activity::entries(item).iter().rev().find(handed)?;
    (is_persons(item) && last["by"] != PERSON).then(
        || json!({"kind": "handed", "at": last["at"], "by": last["by"], "text": last["text"]}),
    )
}

/// Who takes an item: a bot, or with none the person.
fn taker(call: &Call) -> Result<Option<Value>, Failure> {
    match (call.values.value("to"), call.values.given("person")) {
        (Some(name), false) => store::get(call, name).map(Some),
        (None, true) => Ok(None),
        _ => Err(Failure::usage("say who takes it: --to <bot> or --person")),
    }
}

pub(super) fn hand(call: &Call) -> Result<ExitCode, Failure> {
    let id = owned(call, call.arg("id"))?;
    let note = call.values.value("note");
    let note = note
        .map(|n| checked(n, "the note", NOTE_CHARS))
        .transpose()?;
    let to = taker(call)?;
    let (tasks, _) = peek(&super::file(call))?;
    let giver = bot_of(call, &tasks[position(&tasks, &id)?])?.unwrap_or_default();
    let crew = Crew::load(call)?;
    // The one who brings it to the person once it went round too often.
    let mut lead = None;
    if let Some(bot) = &to {
        guard::may_give(call, &crew, bot)?;
        if activity::actor() != PERSON && usage::over_budget(call, bot)? {
            return Err(Failure::usage(format!(
                "{} has spent its weekly budget, or its team has: hand the item to the person (--person)",
                bot["name"].as_str().unwrap_or_default()
            )));
        }
        lead = groups::store::lead_of(call, &giver, bot)?;
    }
    let worker = tasks[position(&tasks, &id)?]["worker"].as_str();
    let works_in = worker.and_then(|worker| crew.record(worker)?["project"].as_str());
    if let (Some(bot), Some(project)) = (&to, works_in) {
        crate::bots::projects::keep(bot, project, "take work that runs")?;
    }
    let at_work = change(call, &super::file(call), |mut tasks, gates| {
        let at = position(&tasks, &id)?;
        moved(
            &mut tasks[at],
            &giver,
            to.as_ref(),
            note.as_deref(),
            (&crew, lead.as_deref()),
        )?;
        let worker = tasks[at].get("worker").cloned();
        let at_work =
            worker.filter(|_| matches!(tasks[at]["state"].as_str(), Some("running" | "queued")));
        Ok((with_states(tasks), gates, at_work))
    })?;
    let (mut data, mut line) = view::row_of(call, &id)?;
    let (from, n) = (giver["name"].as_str().unwrap_or_default(), &data["number"]);
    let goes_on = at_work.as_ref().and_then(Value::as_str).map(|worker| {
        format!(
            "its worker {worker} goes on under {from}, and its report settles the item and is passed on"
        )
    });
    let mut handed =
        json!({"from": from, "to": to.as_ref().map(|b| &b["name"]), "worker": at_work});
    let mut warning = None;
    if let Some(bot) = &to {
        let mut message = format!(
            "Item #{n} is yours now, handed over from {from}. Read it first: mesa bots items show {n}."
        );
        if let Some(goes_on) = &goes_on {
            message.push_str(&format!(" Start no other worker on it: {goes_on} to you."));
        }
        if let Some(note) = &note {
            message.push_str(&format!("\n\n{note}"));
        }
        // It is theirs whether or not they could be told now.
        match home::tell(call, bot, None, &message, send::flags(call)) {
            Ok(told) => {
                handed["told"] = told.data("message");
                warning = told.warning;
            }
            Err(failure) => {
                let name = bot["name"].as_str().unwrap_or_default();
                warning = Some(format!("{name} was not told: {}", failure.message));
            }
        }
    }
    line.push_str(&match &to {
        Some(bot) => format!("\nhanded to {}", bot["name"].as_str().unwrap_or_default()),
        None => "\nhanded to the person".to_owned(),
    });
    if let Some(goes_on) = goes_on {
        line.push_str(&format!("; {goes_on}"));
    }
    data["handed"] = handed;
    add_warning(&mut data, &mut line, warning);
    Ok(say_data(call.json, &data, &line))
}

/// How often bots handed `item` to `bot` since the person last did something on it.
fn rounds(item: &Value, bot: &Value) -> usize {
    let since = activity::entries(item)
        .iter()
        .rev()
        .take_while(|e| e["by"] != PERSON);
    since
        .filter(|e| e["kind"] == "handed" && e["bot"] == *bot)
        .count()
}

/// Gives `item` of `giver` to `to`, the person with none.
fn moved(
    item: &mut Value,
    giver: &Value,
    to: Option<&Value>,
    note: Option<&str>,
    (crew, lead): (&Crew, Option<&str>),
) -> Result<(), Failure> {
    let refuse = |why: &str| Err(Failure::usage(format!("{} {why}", label(item))));
    if is_closed(item) {
        return refuse("is closed; only an open item is handed over");
    }
    if let Some(bot) = to
        && activity::actor() != PERSON
        && rounds(item, &bot["name"]) >= ROUNDS
    {
        let whom = lead.map_or("bring it to the person".to_owned(), |lead| {
            format!("{lead} brings it to the person")
        });
        let to = lead.map_or("--person".to_owned(), |lead| format!("--to {lead}"));
        return refuse(&format!(
            "went to {} {ROUNDS} times already; {whom}: mesa bots items hand {} {to} --note \"<what is still open>\"",
            bot["name"].as_str().unwrap_or_default(),
            item["number"]
        ));
    }
    let mut entry = json!({"at": crate::shared::state::now_iso(), "kind": "handed",
        "by": activity::actor(), "fromBot": giver["name"]});
    match to {
        Some(bot) if graph(bot) == item["graph"] && !is_persons(item) => {
            return refuse(&format!(
                "is {}'s already",
                bot["name"].as_str().unwrap_or_default()
            ));
        }
        None if is_persons(item) => return refuse("is the person's already"),
        Some(bot) => {
            entry["bot"] = bot["name"].clone();
            item["graph"] = json!(graph(bot));
            let home = crew.home(bot["name"].as_str().unwrap_or_default());
            if let Some(item) = item.as_object_mut() {
                item.shift_remove("assignee");
                item.shift_remove("coordinator");
                if let Some(home) = home {
                    item.insert("coordinator".into(), home["id"].clone());
                }
            }
        }
        None => item["assignee"] = json!(PERSON),
    }
    // What the bot did itself, nobody does now; a worker is another matter.
    if item["state"] == "running" && item.get("worker").is_none() {
        item["state"] = json!("pending");
    }
    if let Some(note) = note {
        entry["text"] = json!(note);
    }
    activity::add(item, entry);
    Ok(())
}

/// Tells the bot that has the item of the worker `worker` now what that reported to the bot that
/// started it. Best effort: the report itself is kept, and the item says it.
pub(crate) fn pass_on(call: &Call, worker: &str, kind: &str, text: &str) -> Option<()> {
    let (tasks, _) = peek(&super::file(call)).ok()?;
    let on = |t: &&Value| activity::is_item(t) && t["worker"] == worker && !is_closed(t);
    let item = tasks.iter().find(on)?;
    let bot = bot_of(call, item).ok()??;
    if Crew::load(call).ok()?.bot_of(worker) == bot["name"].as_str() {
        return None;
    }
    let message = format!(
        "Item #{}, handed over to you, has news. Its worker reported {kind}: {text}",
        item["number"]
    );
    home::tell(
        call,
        &bot,
        item["coordinator"].as_str(),
        &message,
        send::Flags::default(),
    )
    .ok()?;
    Some(())
}
