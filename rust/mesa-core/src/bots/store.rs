//! The profile's `bots.yaml`: each bot's record as its schema reads it, changed under the file's
//! lock. A bot's purpose and memory are its vault note's (bots/note/mod.rs).

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::agents::permission_modes::BOT_MODE_NAMES;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::*;

const HEADER: &str = "Mesa bots: change them with mesa bots set.";
pub(crate) const NAME_CHARS: usize = 40;

fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("bots.yaml")
}

/// Whether `name` can name a bot: a slug, as its vault note and its branch are named by it.
pub(crate) fn is_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= NAME_CHARS && crate::shared::text::slug::slugify(name) == name
}

fn schema() -> S {
    let line = || filled(200);
    let bot = obj(vec![
        ("id", line()),
        ("name", Pattern(is_name, "a bot's name is a slug")),
        // One this version does not know shows as the name's (bots/record/avatar.rs).
        ("avatar", opt(line())),
        ("project", opt(line())),
        // The others it works on, and whether Mesa keeps it to them all (bots/projects.rs).
        ("otherProjects", opt(List(Box::new(line())))),
        ("onlyProjects", opt(Bool)),
        ("agent", Enum(crate::profile::config::AGENTS)),
        ("model", opt(line())),
        ("effort", opt(line())),
        ("permissionMode", opt(Enum(BOT_MODE_NAMES))),
        // False: it does code work itself (bots/home/brief.rs).
        ("usesWorkers", opt(Bool)),
        ("workerModel", opt(line())),
        ("workerEffort", opt(line())),
        ("maxWorkers", opt(int(0.0, f64::MAX))),
        ("skills", opt(List(Box::new(line())))),
        // The apps its sessions start without, and when that was last changed (bots/apps.rs).
        ("appsOff", opt(apps_off())),
        ("appsAt", opt(Time)),
        ("branchPrefix", opt(line())),
        ("budgetUsdPerWeek", opt(num(0.0, f64::MAX))),
        // After how many days without a change its items say so (bots/items/stale.rs).
        ("staleDays", opt(int(1.0, 365.0))),
        ("showInSessions", opt(Bool)),
        // Its place among the pinned ones (bots/pins.rs).
        ("pin", opt(PosInt)),
        // One of a team, whose work only the person merges (bots/team).
        // Its notices make no banner, sound or phone push (notifications/muted.rs).
        ("muted", opt(Bool)),
        // The kinds of notices that do, all when it does not say.
        (
            "notices",
            opt(List(Box::new(Enum(crate::notifications::muted::KINDS)))),
        ),
        // Whether it may see how the person's other bots stand, and by id those it may pass work to.
        ("overview", opt(Bool)),
        ("passTo", opt(List(Box::new(line())))),
        // Its advisor and what that checks, both when it does not say; and of an advisor, the most
        // lines it signs off without the person (bots/advisor/).
        ("advisor", opt(line())),
        (
            "advisorChecks",
            opt(crate::shared::formats::schema::list(Enum(
                crate::bots::advisor::link::CHECKS,
            ))),
        ),
        ("advisorMode", opt(Enum(crate::bots::advisor::mode::MODES))),
        ("advisorLines", opt(PosInt)),
        // Of an advisor, the projects it advises by itself: this, all, or their names (advises.rs).
        ("advises", opt(List(Box::new(line())))),
        // Where it cannot be asked, and who may ask it beside the person (bots/asks).
        (
            "asksOff",
            opt(List(Box::new(Enum(crate::bots::asks::settings::OFF)))),
        ),
        ("askers", opt(List(Box::new(line())))),
        // The branch its Home's worktree is on, once made (bots/home/worktree.rs).
        ("branch", opt(line())),
        ("paused", opt(paused())),
        ("goals", opt(crate::bots::goals::schema())),
        // What it waits for once (bots/waits).
        ("waits", opt(crate::bots::waits::schema())),
        // Its first chat still asks for what is missing (bots/home/setup_brief.rs).
        ("setup", opt(Enum(&["pending"]))),
    ]);
    refine(
        List(Box::new(bot)),
        vec![(unique, "bot names must be unique", &[])],
    )
}

/// Each app as its agent named it, a Codex connector with its id (agents/apps).
pub(crate) fn apps_off() -> S {
    List(Box::new(obj(vec![
        ("name", filled(200)),
        ("connector", opt(filled(200))),
    ])))
}

/// Since when a bot is paused, what the pause stopped, and the messages that came since
/// (bots/home/held.rs).
fn paused() -> S {
    let stopped = obj(vec![
        ("session", text()),
        ("what", Enum(&["turn", "worker"])),
        ("task", opt(text())),
    ]);
    let message = obj(vec![
        ("text", text()),
        ("from", opt(text())),
        // The separate chat it is for; none for the Home.
        ("to", opt(text())),
        ("at", Time),
    ]);
    obj(vec![
        ("at", Time),
        (
            "stopped",
            opt(crate::shared::formats::schema::list(stopped)),
        ),
        (
            "waiting",
            opt(crate::shared::formats::schema::list(message)),
        ),
    ])
}

fn unique(bots: &Value) -> bool {
    let bots = bots.as_array().map(Vec::as_slice).unwrap_or_default();
    (0..bots.len())
        .all(|i| position(&bots[..i], bots[i]["name"].as_str().unwrap_or_default()).is_none())
}

/// Every bot, the pinned first, then in the order they were made; none with no file.
pub(crate) fn list(call: &Call) -> Result<Vec<Value>, Failure> {
    let mut bots = crate::shared::formats::yaml_list::read(&file(call), &schema())?;
    bots.sort_by_key(crate::bots::pins::place);
    Ok(bots)
}

/// Where the bot named `name` is in `bots`, case aside.
pub(crate) fn position(bots: &[Value], name: &str) -> Option<usize> {
    let lower = js_trim(name).to_lowercase();
    bots.iter().position(|b| {
        b["name"]
            .as_str()
            .is_some_and(|n| n.to_lowercase() == lower)
    })
}

/// The bot of `bots` with the id `id`, which a rename leaves as it is.
pub(crate) fn by_id<'a>(bots: &'a [Value], id: &Value) -> Option<&'a Value> {
    bots.iter().find(|bot| bot["id"] == *id)
}

pub(crate) fn is_paused(bot: &Value) -> bool {
    bot.get("paused").is_some()
}

pub(crate) fn unknown(name: &str) -> Failure {
    Failure::new("not_found", format!("no bot {name}; see mesa bots list"))
}

/// The bot named `name`.
pub(crate) fn get(call: &Call, name: &str) -> Result<Value, Failure> {
    let mut bots = list(call)?;
    let at = position(&bots, name).ok_or_else(|| unknown(name))?;
    Ok(bots.swap_remove(at))
}

/// `change` made to the bots under the file's lock.
pub(crate) fn update<T>(
    call: &Call,
    change: impl FnOnce(&mut Vec<Value>) -> Result<T, Failure>,
) -> Result<T, Failure> {
    crate::shared::formats::yaml_list::update(&file(call), &schema(), HEADER, change)
}

/// `change` made to the record of the bot with the id `id`: what it gives, none when the bot is gone.
pub(crate) fn edit<T>(
    call: &Call,
    id: &Value,
    change: impl FnOnce(&mut Map<String, Value>) -> T,
) -> Result<Option<T>, Failure> {
    update(call, |bots| {
        let bot = bots.iter_mut().find(|bot| bot["id"] == *id);
        Ok(bot.and_then(Value::as_object_mut).map(change))
    })
}
