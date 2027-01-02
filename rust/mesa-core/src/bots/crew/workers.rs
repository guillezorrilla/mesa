//! What a session started under a bot gets from it: its permission mode and skills, its workers'
//! agent, model and effort, and a place among `maxWorkers`.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::agents::permission_modes::{AUTO_REVIEW, DEFAULT_BOT_MODE, READ};
use crate::bots::crew::{self, Crew};
use crate::bots::record::fields::uses_workers;
use crate::bots::{home, projects, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::record::store::GENERAL_PROJECT;
use crate::sessions::start::open::{Open, Opened};

/// `open` as the bot that gets the session has it, given that bot; as asked when none does.
pub(crate) fn opened(
    call: &Call,
    asked: &Open,
    open: impl FnOnce(&Open, Option<&Value>) -> Option<Opened>,
) -> Option<Opened> {
    let bot = match bot_for(call, asked) {
        Ok(bot) => bot,
        Err(failure) => return Some(Opened::Refused(failure)),
    };
    let Some(bot) = bot else {
        return open(asked, None);
    };
    if asked.bot.is_some() {
        return open(asked, Some(&bot));
    }
    if let Err(failure) = uses(call) {
        return Some(Opened::Refused(failure));
    }
    let on = std::iter::once(asked.project.unwrap_or(GENERAL_PROJECT));
    for project in on.chain(asked.with.iter().copied()) {
        if let Err(failure) = projects::keep(&bot, project, "start a worker") {
            return Some(Opened::Refused(failure));
        }
    }
    let text = |key: &str| bot[key].as_str();
    let agent = asked.agent.or(text("agent"));
    // The bot's choices for its workers are for its own agent.
    let own = |key: &str| text(key).filter(|_| agent == text("agent"));
    let worker = Open {
        agent,
        model: asked.model.or(own("workerModel")),
        effort: asked.effort.or(own("workerEffort")),
        ..asked.clone()
    };
    let limit = bot["maxWorkers"].as_u64().unwrap_or(0);
    if limit == 0 {
        return open(&worker, Some(&bot));
    }
    // Counted and started by one caller at a time, so two at once do not both take the last place.
    let lock = home::lock(call, &bot, "workers");
    home::one_at_a_time(&lock, "the bot's workers", || {
        room(call, &bot, limit).map(|()| open(&worker, Some(&bot)))
    })
    .unwrap_or_else(|failure| Some(Opened::Refused(failure)))
}

/// Refuses the bot whose session runs this mesa another session while it does code work itself. The
/// person may still start one under it.
pub(crate) fn uses(call: &Call) -> Result<(), Failure> {
    let Some(bot) = crew::caller(call, |bot| !uses_workers(bot))? else {
        return Ok(());
    };
    let name = bot["name"].as_str().unwrap_or_default();
    Err(Failure::usage(format!(
        "{name} uses no workers, so it cannot start another session: do the work yourself, in a worktree made with mesa worktrees create. Only the person changes that: Uses workers for code, under Workers in its settings, or mesa bots set {name} usesWorkers true"
    )))
}

/// The bot the session `asked` starts belongs to, when one does.
fn bot_for(call: &Call, asked: &Open) -> Result<Option<Value>, Failure> {
    if let Some(home) = asked.bot {
        return store::get(call, home).map(Some);
    }
    let mut bots = store::list(call)?;
    if bots.is_empty() {
        return Ok(None);
    }
    let crew = Crew::load(call)?;
    let caller = crew.caller_bot();
    let of = match asked.parent {
        Some(parent) => crew.bot_of(parent),
        None if asked.no_parent => None,
        None => caller.or_else(|| crew.bot_of(asked.after?)),
    };
    if let Some(caller) = caller.filter(|caller| of != Some(caller)) {
        let message = format!(
            "a session {caller} starts is its worker: leave out --no-parent, and name only a parent of its own"
        );
        return Err(Failure::usage(message));
    }
    Ok(of
        .and_then(|name| store::position(&bots, name))
        .map(|at| bots.swap_remove(at)))
}

/// Refuses a worker past `limit`: each session under the Home that has not ended has a place,
/// but for one that sleeps and a plain terminal.
fn room(call: &Call, bot: &Value, limit: u64) -> Result<(), Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    let crew = Crew::load(call)?;
    let open: Vec<&str> = crew
        .live(name)
        .into_iter()
        .filter(|r| {
            r.get("bot").is_none() && r.get("sleeping").is_none() && r["agent"] != "terminal"
        })
        .filter_map(|r| r["id"].as_str())
        .collect();
    if (open.len() as u64) < limit {
        return Ok(());
    }
    let message = format!(
        "{name} has {} of {limit} workers open ({}): stop one that is finished (mesa stop <session>), or wait for a report",
        open.len(),
        open.join(", ")
    );
    Err(Failure::usage(message).with(json!({"open": open, "maxWorkers": limit})))
}

/// Refuses a bot that brings `record`'s session back, or a copy of it, past its limit: a worker
/// woken, resumed, forked or kept beside its successor has a place as a new one does. The person
/// may go past it.
pub(crate) fn place(call: &Call, record: &Map<String, Value>) -> Result<(), Failure> {
    if crate::profile::context::window_id().is_none() || !record.contains_key("permissionMode") {
        return Ok(());
    }
    let crew = Crew::load(call)?;
    let Some(own) = crew.caller_bot() else {
        return Ok(());
    };
    let bot = store::get(call, own)?;
    for project in crate::receipts::record_scope::session_projects(record) {
        projects::keep(&bot, &project, "bring a worker back")?;
    }
    match bot["maxWorkers"].as_u64().unwrap_or(0) {
        0 => Ok(()),
        limit => room(call, &bot, limit),
    }
}

/// The permission mode of `bot`'s sessions.
pub(crate) fn permission(bot: &Value) -> &str {
    bot["permissionMode"].as_str().unwrap_or(DEFAULT_BOT_MODE)
}

/// The fields `bot` puts on the record of each of its sessions.
pub(crate) fn fields(bot: &Value) -> Map<String, Value> {
    let mut fields = Map::new();
    fields.insert("permissionMode".into(), json!(permission(bot)));
    if let Some(skills) = bot.get("skills") {
        fields.insert("skills".into(), skills.clone());
    }
    if let Some(off) = bot.get("appsOff") {
        fields.insert("appsOff".into(), off.clone());
    }
    fields
}

/// The same fields for a session started from `record` (a fork, a resume, a handoff), and the
/// advisor it was started with: its bot's as they are now, else those it had, so one of a removed bot never falls back to the profile's. A share's files go along too.
pub(crate) fn carried(call: &Call, record: &Map<String, Value>) -> Map<String, Value> {
    let mut carried = of_bot(call, record);
    carried.extend(crate::sessions::share::opening::files::carried(record));
    if let Some(advisor) = record.get("advisor") {
        carried.insert("advisor".into(), advisor.clone());
    }
    carried
}

fn of_bot(call: &Call, record: &Map<String, Value>) -> Map<String, Value> {
    let had = || {
        let keys = ["permissionMode", "skills", "appsOff"].into_iter();
        keys.filter_map(|key| Some((key.to_owned(), record.get(key)?.clone())))
            .collect()
    };
    if !record.contains_key("permissionMode") {
        return Map::new();
    }
    let now = || {
        let crew = Crew::load(call).ok()?;
        let bot = store::get(call, crew.bot_of(record.get("id")?.as_str()?)?).ok()?;
        Some(fields(&bot))
    };
    now().unwrap_or_else(had)
}

/// Gives the sessions `live` of a bot the permission mode `mode`: the ids of those that keep the
/// mode they started with, as their agent runs and takes no other now.
pub(crate) fn change_mode(call: &Call, live: &[&Value], mode: &str) -> Vec<String> {
    let sessions = crate::bots::crew::sessions(call);
    let mut keep = Vec::new();
    for record in live.iter().filter(|r| r["permissionMode"] != mode) {
        let id = record["id"].as_str().unwrap_or_default();
        if record.get("permissionMode").is_none() {
            continue;
        }
        if (starts_later(record) || takes_now(call, record, id, mode)) && keeps(&sessions, id, mode)
        {
            continue;
        }
        keep.push(id.to_owned());
    }
    keep
}

fn keeps(sessions: &Path, id: &str, mode: &str) -> bool {
    crate::sessions::record::store::edit(sessions, id, |r| {
        r.insert("permissionMode".into(), json!(mode));
        // One the person set in the session gives way to the bot's.
        r.shift_remove("agentMode");
        true
    })
    .is_some()
}

/// The ids of `live` that would keep their permission mode if the bot's became `mode`.
pub(crate) fn keep_theirs(live: &[&Value], mode: &str) -> Vec<String> {
    live.iter()
        .filter(|r| r["permissionMode"] != mode && r.get("permissionMode").is_some())
        .filter(|r| !starts_later(r) && mode_word(r, mode).is_none())
        .filter_map(|r| r["id"].as_str().map(str::to_owned))
        .collect()
}

/// Whether the agent of `record` reads its mode and its apps when it next starts.
pub(crate) fn starts_later(record: &Value) -> bool {
    record.get("sleeping").is_some() || record["lastState"]["state"] == "queued"
}

/// Whether the running agent of `record` took `mode`, as `mesa sessions mode` gives it.
fn takes_now(call: &Call, record: &Value, id: &str, mode: &str) -> bool {
    mode_word(record, mode)
        .is_some_and(|word| crate::sessions::host::controls::set_mode(call, id, word).is_ok())
}

/// What the running agent of `record` calls `mode`; none when it takes no other mode now.
fn mode_word(record: &Value, mode: &str) -> Option<&'static str> {
    use crate::agents::permission_modes::bot_mode;
    let reviewed = |name: &str| bot_mode(name).is_some_and(|m| m.codex_reviewer == AUTO_REVIEW);
    let had = record["permissionMode"].as_str().unwrap_or_default();
    // What a session that only reads may run and may not is set when it starts.
    if [had, mode].contains(&READ) {
        return None;
    }
    let mode = bot_mode(mode).filter(|_| record["view"] == "structured")?;
    match record["agent"].as_str() {
        Some("claude") => Some(mode.claude),
        Some("antigravity") => Some(mode.antigravity),
        // Codex's reviewer is set when it starts, and only trust has the automatic one.
        Some("codex") if !reviewed(mode.name) && !reviewed(had) => Some(mode.codex),
        _ => None,
    }
}
