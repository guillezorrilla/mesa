//! Memory upkeep: a run of the bot's agent that proposes a tidier memory, by hand or on a schedule.
//! The agent has no tools and only answers; Mesa checks the answer and changes the note.

use std::cell::RefCell;
use std::path::Path;

use serde_json::{Value, json};

use crate::automations::{cron, holder, to_bot};
use crate::bots::memory::reply::{self, Line};
use crate::bots::memory::{archive, changes, log};
use crate::bots::note::{self, Change, Recorded, text};
use crate::bots::{crew, home::brief, store, usage};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::run::skill::{self, RunInput};
use crate::sessions::start::launch::GENERAL;
use crate::shared::formats::schema::iso_ms;
use crate::shared::state::{Lock, now_iso};

pub(crate) const SKILL: &str = "bot-memory";
const RULES: &str = include_str!("../../../../../skills/bot-memory/SKILL.md");

/// When the upkeep of `entry` is due; none while it is off.
pub(crate) fn cron_of(entry: &Value) -> Option<&'static str> {
    match entry["every"].as_str() {
        Some("nightly") => Some("20 3 * * *"),
        Some("weekly") => Some("20 3 * * 0"),
        _ => None,
    }
}

/// Why `bot` is not tidied now, whether by hand or on a schedule.
fn skip(
    call: &Call,
    bot: &Value,
    entry: &Value,
    lines: &[String],
) -> Result<Option<&'static str>, Failure> {
    if store::is_paused(bot) {
        return Ok(Some("paused"));
    }
    if entry.get("seen").is_some() && lines.iter().all(|line| log::has(entry, "seen", line)) {
        return Ok(Some("unchanged"));
    }
    match to_bot::ready(call, bot["name"].as_str().unwrap_or_default(), None) {
        Err(failure) if failure.code == holder::WAITING => return Ok(Some("busy")),
        ready => ready?,
    }
    Ok(usage::over_budget(call, bot)?.then_some("budget"))
}

/// What the agent is given: its rules, then the memory as data.
fn input(lines: &[Line], left_out: usize, most: usize) -> String {
    let rules = RULES.splitn(3, "---\n").last().unwrap_or_default().trim();
    let shown = lines.iter().enumerate().map(|(at, line)| {
        let keep = if line.fixed { " (keep)" } else { "" };
        format!("{}{keep}. {}", at + 1, line.text)
    });
    let shown = shown.collect::<Vec<String>>().join("\n");
    let fits = match left_out {
        0 => "All of them fit.".to_owned(),
        n => format!("The oldest {n} no longer fit."),
    };
    format!(
        "{rules}\n\nToday is {}. The memory has {} lines. {fits} Move at most {most}.\n\n{}\n",
        crate::shared::local_time::today(),
        lines.len(),
        crate::git::recipes::data_fence("memory", &shown)
    )
}

/// The agent's answer. Its session is the bot's, so what it costs counts as the bot's.
fn asked(call: &Call, config: &Value, bot: &Value, input: String) -> Result<String, Failure> {
    let run = RunInput {
        skill: SKILL,
        project: Some(GENERAL),
        session: None,
        agent: bot["agent"].as_str(),
        args: &[],
        input: Some(input),
        code: None,
        model: None,
        flags: false,
        detached: false,
        yes: false,
        automation: None,
    };
    let owned = |id: &str| {
        // Without it the answer is as good, and only the bot's usage misses the run.
        let _ = crate::sessions::record::store::edit(&crew::sessions(call), id, |record| {
            record.insert("bot".into(), bot["name"].clone());
            true
        });
        Some(())
    };
    let ran = skill::run_text(call, config.clone(), &run, &owned)
        .ok_or_else(|| Failure::internal("the run did not start"))??;
    let text = |key: &str| ran.get(key).and_then(Value::as_str).unwrap_or_default();
    match ran.get("ok") == Some(&json!(true)) {
        true => Ok(text("output").to_owned()),
        false => Err(Failure::internal(format!(
            "the run failed: {}",
            text("reason")
        ))),
    }
}

/// Tidies the memory of `bot` once, or says why not: how it went, as the log keeps it.
pub(crate) fn tidy(call: &Call, config: &Value, bot: &Value) -> Result<(Value, Recorded), Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    let id = bot["id"].as_str().unwrap_or_default();
    let root = crate::profile::context::path_of(call, "root");
    let _alone = Lock::wait_file(&Path::new(&root).join(format!("bot-memory-{id}")), 0)
        .ok_or_else(|| Failure::internal("the lock of the tidy-up could not be written"))?
        .map_err(|()| Failure::usage(format!("{name}'s memory is being tidied already")))?;
    let entry = log::of(call, bot)?;
    let before = changes::lines(&note::body(config, name)?);
    if let Some(why) = skip(call, bot, &entry, &before)? {
        if why == "busy" && entry["last"]["reason"] == why {
            // Looked at every tick until it is idle, and said once.
            return Ok((entry["last"].clone(), Default::default()));
        }
        return Ok((ended(call, bot, "skipped", Some(why))?, Default::default()));
    }
    writable(note::vault(config), name).or_else(|failure| failed(call, bot, failure))?;
    // Before the run, so one that is cut off is not started again at the next tick.
    log::update(call, bot, |entry| entry["since"] = json!(now_iso()))?;
    let lines: Vec<Line> = before
        .iter()
        .map(|line| Line {
            text: line.clone(),
            fixed: text::parts(line).0.is_none() || log::has(&entry, "kept", line),
        })
        .collect();
    if lines.iter().filter(|line| !line.fixed).count() < 2 {
        return Ok((ended(call, bot, "nothing", None)?, Default::default()));
    }
    let left_out = brief::left_out(call, config, bot)?;
    let most = lines.len().div_ceil(5).max(left_out);
    let steps = asked(call, config, bot, input(&lines, left_out, most))
        .and_then(|answer| reply::read(&answer, &lines, most));
    let steps = steps.or_else(|failure| failed(call, bot, failure))?;
    // Renamed or removed while the agent thought.
    let bots = store::list(call)?;
    let bot = store::by_id(&bots, &bot["id"]).ok_or_else(|| store::unknown(name))?;
    save(call, config, bot, &entry, &before, &steps).or_else(|failure| failed(call, bot, failure))
}

/// `failure`, kept as how the last tidy-up went.
fn failed<T>(call: &Call, bot: &Value, failure: Failure) -> Result<T, Failure> {
    ended(call, bot, "failed", Some(&failure.message))?;
    Err(failure)
}

/// Whether Mesa may change the note and its archive, asked before an agent runs for nothing.
fn writable(vault: &Path, name: &str) -> Result<(), Failure> {
    for path in [note::path(name), archive::path(name)] {
        if let Some((fields, _)) = note::there(vault, &path)? {
            crate::vault::save::refuse_foreign(&vault.join(&path), &fields)?;
        }
    }
    Ok(())
}

/// `steps` made to the note as it is now, in which what was changed since `before` was read stays.
fn save(
    call: &Call,
    config: &Value,
    bot: &Value,
    entry: &Value,
    before: &[String],
    steps: &[changes::Step],
) -> Result<(Value, Recorded), Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    let of = Change {
        bot: name,
        renamed: None,
        said: &format!("Tidied the memory of bot {name}"),
    };
    let vault = note::vault(config);
    let today = crate::shared::local_time::today();
    // What the archive has and the note may not have lost.
    let archived = RefCell::new(Vec::new());
    let edit = |body: &mut String| {
        let (took, gave) = changes::apply(body, steps);
        // Before the note, so that a line is never in neither.
        if !took.is_empty() {
            archive::keep(vault, name, &took, &today, false)?;
        }
        *archived.borrow_mut() = took.clone();
        Ok((took, gave, changes::lines(body)))
    };
    let done = note::change_then(call, config, &of, edit, |(took, gave, now)| {
        archived.borrow_mut().clear();
        // A line written meanwhile is new to the next tidy-up.
        let known = |line: &&String| before.contains(line) || gave.contains(&json!(line));
        let seen: Vec<String> = now
            .iter()
            .filter(known)
            .map(|line| log::mark(line))
            .collect();
        let new = |line: &&String| !log::has(entry, "seen", line);
        let learned = before.iter().filter(new).count();
        let change = match took.is_empty() {
            true => None,
            false => {
                let mut change = json!({"how": "tidied", "by": "upkeep", "took": took,
                    "gave": gave, "day": today});
                if learned > 0 {
                    change["learned"] = json!(learned);
                }
                Some(log::add(call, bot, change)?)
            }
        };
        log::update(call, bot, |entry| {
            let kept = now.iter().filter(|line| log::has(entry, "kept", line));
            entry["kept"] = kept.map(|line| log::mark(line)).collect();
            entry["seen"] = json!(seen);
        })?;
        Ok(change)
    });
    let (change, recorded) = done.inspect_err(|_| {
        let took = archived.take();
        if !took.is_empty() {
            // A line then stays in both, which loses nothing.
            let back = || archive::keep(vault, name, &took, &today, true);
            let _ = crate::vault::lock::with_vault_lock(vault, back);
        }
    })?;
    let last = match change {
        Some(id) => ended(call, bot, "tidied", Some(&id))?,
        None => ended(call, bot, "nothing", None)?,
    };
    Ok((last, recorded))
}

/// How the last tidy-up went, kept: `said` is its change, or why there is none.
fn ended(call: &Call, bot: &Value, outcome: &str, said: Option<&str>) -> Result<Value, Failure> {
    let mut last = json!({"at": now_iso(), "outcome": outcome});
    if let Some(said) = said {
        last[if outcome == "tidied" {
            "change"
        } else {
            "reason"
        }] = json!(said);
    }
    log::update(call, bot, |entry| {
        // A bot that is busy is looked at again at the next tick.
        if said != Some("busy") {
            entry["since"] = last["at"].clone();
        }
        entry["last"] = last.clone();
    })?;
    Ok(last)
}

/// The scheduler's turn: the first bot whose upkeep is due is tidied, and the next ones at the next
/// ticks, so that no rule waits for more than one run.
pub(crate) fn scheduled(call: &Call) {
    if !log::file(call).is_file()
        || !crate::automations::scheduler::installed(call).unwrap_or(false)
        || crate::profile::managed::rules::off("bots.enabled")
        || crate::signin::may_work().is_err()
    {
        return;
    }
    if let Err(failure) = turn(call) {
        eprintln!("Memory upkeep: {}", failure.message);
    }
}

fn turn(call: &Call) -> Result<(), Failure> {
    let config = crate::profile::config::opened(call)?;
    let (bots, now) = (store::list(call)?, crate::shared::state::scheduler_now());
    for entry in log::all(call)? {
        let Some(bot) = store::by_id(&bots, &entry["bot"]) else {
            continue;
        };
        let since = entry["since"].as_str().and_then(iso_ms).unwrap_or(now);
        let due = cron_of(&entry).and_then(|cron| cron::due(cron, since, now));
        if due.flatten().is_none() {
            continue;
        }
        match tidy(call, &config, bot) {
            Ok((last, _)) if last["outcome"] == "skipped" => {}
            Ok(_) => break,
            Err(failure) => {
                // One that cannot be tidied waits for its next time, and holds up no other bot.
                log::update(call, bot, |entry| entry["since"] = json!(now_iso()))?;
                return Err(failure);
            }
        }
    }
    Ok(())
}
