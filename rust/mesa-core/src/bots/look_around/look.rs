//! One look around, by hand or on a schedule: Mesa reads what waits, the bot's agent picks from it with
//! no tools, and what it picked is kept for the person.

use std::path::Path;

use serde_json::{Value, json};

use crate::automations::cron;
use crate::bots::look_around::{gather, reply, store};
use crate::bots::{note, own_run, store as bots, usage};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::iso_ms;
use crate::shared::state::{Lock, now_iso};

/// The most of one source that the agent is shown.
// shortcut: the first 25 of each that are new, in the order of their command; rank them if a person
// has more that waits.
const EACH: usize = 25;
const SKILL: &str = "bot-look";
const RULES: &str = include_str!("../../../../../skills/bot-look/SKILL.md");

/// Whether Mesa can hold the agent of `bot` to reading: it then gets no tool at all.
pub(crate) fn reads_only(bot: &Value) -> bool {
    let agent = bot["agent"].as_str().unwrap_or_default();
    crate::sessions::run::headless::gets_no_tools(SKILL, agent)
}

/// Looks around once for `bot`, or says why not: how it went, as the store keeps it.
pub(crate) fn look(call: &Call, config: &Value, bot: &Value) -> Result<Value, Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    let id = bot["id"].as_str().unwrap_or_default();
    let root = crate::profile::context::path_of(call, "root");
    let _alone = Lock::wait_file(&Path::new(&root).join(format!("bot-look-{id}")), 0)
        .ok_or_else(|| Failure::internal("the lock of the look could not be written"))?
        .map_err(|()| Failure::usage(format!("{name} is looking around already")))?;
    if let Some(why) = skip(call, bot)? {
        return ended(call, bot, "skipped", Some(why), &[]);
    }
    // Before the run, so one that is cut off is not started again at the next tick.
    store::update(call, bot, |entry| entry["since"] = json!(now_iso()))?;
    let waiting = gather::waiting(call, bot);
    let entry = store::update(call, bot, |entry| {
        pass(entry, &waiting);
        entry.clone()
    })?;
    let room = reply::MOST.saturating_sub(store::open(&entry).len());
    if room == 0 {
        return ended(call, bot, "skipped", Some("full"), &waiting.unread);
    }
    let things = fresh(&entry, &waiting.things);
    if things.is_empty() {
        return match waiting.read {
            false => failed(call, bot, Failure::internal(waiting.unread.join("; "))),
            true => ended(call, bot, "nothing", None, &waiting.unread),
        };
    }
    let input =
        input(config, bot, &entry, &things, room).or_else(|failure| failed(call, bot, failure))?;
    let started = |session: &str| {
        let ran = json!({"at": now_iso(), "session": session});
        // Without it only what a look costs stays unknown.
        let _ = store::update(call, bot, |entry| entry["ran"] = ran);
    };
    let found = own_run::answer(call, config, bot, SKILL, input, &started)
        .and_then(|answer| reply::read(&answer, &things, room))
        .or_else(|failure| failed(call, bot, failure))?;
    // Removed while the agent thought.
    bots::by_id(&bots::list(call)?, &bot["id"]).ok_or_else(|| bots::unknown(name))?;
    let outcome = if found.is_empty() { "nothing" } else { "found" };
    store::update(call, bot, |entry| store::add(entry, found))?;
    ended(call, bot, outcome, None, &waiting.unread)
}

/// Why `bot` does not look around now, whether by hand or on a schedule.
fn skip(call: &Call, bot: &Value) -> Result<Option<&'static str>, Failure> {
    Ok(if bots::is_paused(bot) {
        Some("paused")
    } else if !reads_only(bot) {
        Some("agent")
    } else {
        usage::over_budget(call, bot)?.then_some("budget")
    })
}

/// The first `EACH` of each source that `entry` had no suggestion about.
fn fresh(entry: &Value, things: &[Value]) -> Vec<Value> {
    let mut all: Vec<Value> = Vec::new();
    for thing in things.iter().filter(|thing| !store::had(entry, thing)) {
        let of_it = all.iter().filter(|each| each["source"] == thing["source"]);
        if of_it.count() < EACH {
            all.push(thing.clone());
        }
    }
    all
}

/// Lets go of each open suggestion of `entry` whose thing no longer waits as it did.
fn pass(entry: &mut Value, waiting: &gather::Waiting) {
    let all = entry["suggestions"].as_array_mut().into_iter().flatten();
    for each in all.filter(|each| store::is_open(each)) {
        let now = waiting.things.iter().find(|t| t["thing"] == each["thing"]);
        let gone = match now {
            Some(now) => now["stands"] != each["stands"],
            None => waiting.is_gone(each["thing"].as_str().unwrap_or_default()),
        };
        if gone {
            each["answer"] = json!("passed");
        }
    }
}

/// What the agent is given: its rules, the bot's purpose and the person's focus, then what waits as data.
fn input(
    config: &Value,
    bot: &Value,
    entry: &Value,
    things: &[Value],
    most: usize,
) -> Result<String, Failure> {
    let body = note::body(config, bot["name"].as_str().unwrap_or_default())?;
    let redact = crate::vault::save::Redactor::of(config);
    let shown = things.iter().enumerate().map(|(at, thing)| {
        let line = json!({"n": at + 1, "source": thing["source"], "title": thing["title"],
            "facts": thing["facts"]});
        redact.whole(&line.to_string())
    });
    let shown = shown.collect::<Vec<String>>().join("\n");
    let focus = match entry["focus"].as_str() {
        Some(focus) => format!("What the person wants it to look for: {focus}"),
        None => "The person named no focus: anything that waits on them counts.".to_owned(),
    };
    Ok(format!(
        "{}\n\nToday is {}. Suggest at most {most}.\nThe bot's purpose: {}\n{focus}\n\n{}\n",
        own_run::rules(RULES),
        crate::shared::local_time::today(),
        note::text::purpose(&body),
        crate::git::recipes::data_fence("what-waits", &shown)
    ))
}

/// `failure`, kept as how the last look went.
fn failed<T>(call: &Call, bot: &Value, failure: Failure) -> Result<T, Failure> {
    ended(call, bot, "failed", Some(&failure.message), &[])?;
    Err(failure)
}

/// How the last look went, kept with why and what could not be read.
fn ended(
    call: &Call,
    bot: &Value,
    outcome: &str,
    reason: Option<&str>,
    unread: &[String],
) -> Result<Value, Failure> {
    let mut last = json!({"at": now_iso(), "outcome": outcome});
    if let Some(reason) = reason {
        last["reason"] = json!(reason);
    }
    if !unread.is_empty() {
        last["unread"] = json!(unread);
    }
    store::update(call, bot, |entry| {
        entry["since"] = last["at"].clone();
        entry["last"] = last.clone();
    })?;
    Ok(last)
}

/// The scheduler's turn: the first bot whose look is due has it, and the next ones at the next ticks,
/// so that no rule waits for more than one run.
pub(crate) fn scheduled(call: &Call) {
    if !store::file(call).is_file() || !own_run::may_start(call) {
        return;
    }
    if let Err(failure) = turn(call) {
        eprintln!("Look around: {}", failure.message);
    }
}

fn turn(call: &Call) -> Result<(), Failure> {
    let config = crate::profile::config::opened(call)?;
    let (all, now) = (bots::list(call)?, crate::shared::state::scheduler_now());
    for entry in store::all(call)? {
        let Some(bot) = bots::by_id(&all, &entry["bot"]) else {
            continue;
        };
        let since = entry["since"].as_str().and_then(iso_ms).unwrap_or(now);
        let due = store::cron_of(&entry).and_then(|cron| cron::due(&cron, since, now));
        if due.flatten().is_none() {
            continue;
        }
        match look(call, &config, bot) {
            Ok(last) if last["outcome"] == "skipped" => {}
            Ok(_) => break,
            Err(failure) => {
                // One that cannot look waits for its next time, and holds up no other bot.
                store::update(call, bot, |entry| entry["since"] = json!(now_iso()))?;
                return Err(failure);
            }
        }
    }
    Ok(())
}
