//! A bot's Home: its one running session, opened by `mesa bots chat` and spoken to by
//! `mesa bots ask`, which start it when there is none. A Slack thread's session (thread.rs) is
//! opened and spoken to the same way.

pub mod brief;
pub(crate) mod chat_search;
pub(crate) mod chats;
pub(crate) mod check;
pub mod fresh;
pub(crate) mod give;
pub mod held;
pub mod pause;
pub mod reads;
pub mod setup_brief;
pub mod thread;
mod work;
pub mod worktree;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::bots::crew::Crew;
use crate::bots::home::thread::Thread;
use crate::bots::{proposals, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, add_warning, say_data};
use crate::sessions::input::send;
use crate::sessions::start::launch::{Ctx, Refusal, join_warnings};
use crate::sessions::start::open::{Open, Opened};
use crate::sessions::start::resume::wake;

/// A start takes seconds (its worktree, its agent): another caller waits this long for it.
const LOCK_TRIES: u32 = 600;
const LOCK_PAUSE_MS: u64 = 100;
/// A Home younger than this may not take input yet. After it one whose agent logs no start (Codex
/// with Mesa's hooks untrusted) is typed into as any session is.
const STARTING_MS: i64 = 60_000;

/// A bot's Home or a thread's session, and what opening it did: `open` (it ran already), `woke` or `started`.
pub(crate) struct Home {
    pub record: Map<String, Value>,
    how: &'static str,
    /// When its agent was last started.
    since: String,
    pub warning: Option<String>,
}

/// `mesa bots chat`: the Home's record, as `mesa open` gives one.
pub(crate) fn chat(call: &Call) -> Result<ExitCode, Failure> {
    let home = home(call, call.arg("name"), None)?;
    let id = id_of(&home.record);
    let mut data = home.record;
    if crate::profile::context::window_id().is_some() {
        data = crate::sessions::start::open::agent_record(data);
    }
    data.insert("home".into(), json!(home.how));
    let text = match home.how {
        "open" => id,
        how => format!("{id} ({how})"),
    };
    Ok(crate::receipts::write::recorded(
        call.json,
        data.into(),
        &text,
        (Value::Null, home.warning),
    ))
}

/// `mesa bots ask`: the text typed into the Home as `mesa send` types it, with its checks.
pub(crate) fn ask(call: &Call) -> Result<ExitCode, Failure> {
    let text = call.arg("text");
    if crate::shared::formats::schema::js_trim(text).is_empty() {
        return Err(Failure::usage("nothing to ask: the text is empty"));
    }
    ask_text(call, call.arg("name"), text)
}

/// `text` typed into the Home of the bot `name`, or held while it is paused, and the answer.
pub(crate) fn ask_text(call: &Call, name: &str, text: &str) -> Result<ExitCode, Failure> {
    let flags = send::flags(call);
    if let Some(held) = held::hold(call, &store::get(call, name)?, None, text, &flags)? {
        let said = held::said(name);
        return Ok(say_data(call.json, &held.into(), &said));
    }
    let asked = asked(call, name, text, flags)?;
    let mut data = asked.sent.result;
    data.insert("bot".into(), json!(name));
    data.insert("home".into(), json!(asked.how));
    data.insert("receipt".into(), asked.sent.receipt);
    let mut said = format!("asked {name} in session {}", asked.session);
    let mut data = data.into();
    add_warning(&mut data, &mut said, asked.sent.warning);
    Ok(say_data(call.json, &data, &said))
}

/// What asking a bot did: the send's answer, and what opening its Home did.
pub(crate) struct Asked {
    pub session: String,
    pub how: &'static str,
    /// Just before it was typed, so what it started comes after.
    pub at: String,
    pub sent: send::Delivered,
}

/// The Home of the bot `name`, or its session of `thread`, opened when it is not, once its agent
/// takes input: a `timeout` failure when it does not yet.
pub(crate) fn taking_input(
    call: &Call,
    name: &str,
    thread: Option<&Thread>,
) -> Result<Home, Failure> {
    input(call, home(call, name, thread)?, thread.is_some())
}

fn input(call: &Call, home: Home, nonblocking: bool) -> Result<Home, Failure> {
    let id = id_of(&home.record);
    let started = crate::shared::formats::schema::iso_ms(&home.since).unwrap_or_default();
    let new = crate::shared::state::now_ms() - started < STARTING_MS;
    if new && home.record.get("view").is_some_and(|v| v == "structured") {
        // Its window is there before its host listens, and a send meanwhile reads as ended.
        let hosts = crate::profile::context::path_of(call, "hosts");
        let socket = Path::new(&hosts).join(format!("{id}.sock"));
        crate::sessions::host::client::await_listening(&socket);
        // What becomes of one that ended as it woke is settled at the next look.
        if nonblocking && !is_up(call, &home.record.clone().into())? {
            return Err(no_input(&id));
        }
    } else if new {
        // Typed sooner, the text would answer what the agent asks before it takes input (whether
        // to trust the folder).
        let events = crate::profile::context::path_of(call, "events");
        // The listener looks again each second, and a wait here would hold up the other threads.
        let wait = if nonblocking { 0 } else { wake::WAKE_WAIT_MS };
        if !wake::agent_started_in(Path::new(&events), &id, &home.since, wait) {
            return Err(no_input(&id));
        }
    }
    Ok(home)
}

fn no_input(id: &str) -> Failure {
    let message = format!(
        "started {id}, but its agent takes no input yet: look at it (mesa attach {id}), then ask again"
    );
    Failure::new("timeout", message).with(json!({"session": id}))
}

/// `text` typed into the Home of the bot `name`, opened first when it is not.
pub(crate) fn asked(
    call: &Call,
    name: &str,
    text: &str,
    flags: send::Flags,
) -> Result<Asked, Failure> {
    typed(call, taking_input(call, name, None)?, text, flags)
}

/// `text` typed into the separate chat of the bot `name` that `chat` is or goes on as, while it is
/// open; into the Home otherwise.
pub(crate) fn asked_in(
    call: &Call,
    name: &str,
    chat: Option<&str>,
    text: &str,
    flags: send::Flags,
) -> Result<Asked, Failure> {
    let crew = Crew::load(call)?;
    let open = chat.and_then(|chat| crew.asker(name, chat));
    let Some(chat) = open.filter(|r| crate::bots::crew::is_separate(r)) else {
        return asked(call, name, text, flags);
    };
    typed_in(call, chat, text, flags)
}

/// `text` typed into the open session `chat` of a bot.
pub(crate) fn typed_in(
    call: &Call,
    chat: &Value,
    text: &str,
    flags: send::Flags,
) -> Result<Asked, Failure> {
    let home = Home {
        since: String::new(),
        record: chat.as_object().cloned().unwrap_or_default(),
        how: "open",
        warning: None,
    };
    typed(call, home, text, flags)
}

/// What became of a message to a bot.
pub(crate) struct Told {
    /// The session it was typed in; none while it is held.
    session: Option<String>,
    /// `paused` or `hook`, while it waits.
    waiting: Value,
    pub warning: Option<String>,
}

impl Told {
    /// As a command says it: where it went `as` what, and what it waits for.
    pub(crate) fn data(&self, kind: &str) -> Value {
        let mut data = json!({"as": kind, "session": self.session});
        if self.waiting.is_string() {
            data["waiting"] = self.waiting.clone();
        }
        data
    }
}

/// `text` given to `bot` in its separate chat `chat`, else its Home; held for there while it is paused.
pub(crate) fn tell(
    call: &Call,
    bot: &Value,
    chat: Option<&str>,
    text: &str,
    flags: send::Flags,
) -> Result<Told, Failure> {
    if let Some(held) = held::hold(call, bot, chat, text, &flags)? {
        return Ok(Told {
            session: None,
            waiting: held["waiting"].clone(),
            warning: None,
        });
    }
    let name = bot["name"].as_str().unwrap_or_default();
    let asked = asked_in(call, name, chat, text, flags)?;
    let waiting = asked.sent.result.get("waiting").cloned();
    Ok(Told {
        session: Some(asked.session),
        waiting: waiting.unwrap_or_default(),
        warning: asked.sent.warning,
    })
}

/// `text` typed into `home`, as `taking_input` gave it.
pub(crate) fn typed(
    call: &Call,
    home: Home,
    text: &str,
    flags: send::Flags,
) -> Result<Asked, Failure> {
    let id = id_of(&home.record);
    let at = crate::shared::state::now_iso();
    let sent = send::sent_with(call, &id, text, None, flags)
        .ok_or_else(|| Failure::internal(format!("could not send to session {id}")))?;
    let mut sent = match sent {
        Ok(sent) => sent,
        Err(send::Refused::Failed(failure)) => return Err(failure),
    };
    sent.warning = join_warnings(home.warning, sent.warning);
    Ok(Asked {
        session: id,
        how: home.how,
        at,
        sent,
    })
}

/// The running, awake Home of the bot `name`, or its session of `thread`: none when asking it would
/// start or wake one.
pub(crate) fn awake(
    call: &Call,
    name: &str,
    thread: Option<&Thread>,
) -> Result<Option<Value>, Failure> {
    let crew = Crew::load(call)?;
    let Some(home) = found(&crew, name, thread).filter(|h| h.get("sleeping").is_none()) else {
        return Ok(None);
    };
    Ok(is_up(call, home)?.then(|| home.clone()))
}

fn id_of(record: &Map<String, Value>) -> String {
    record["id"].as_str().unwrap_or_default().to_owned()
}

/// When the agent of `record` was last started: at its last wake, else with the session.
fn started_at(record: &Map<String, Value>) -> String {
    let at = woke_at(record).or(record["startedAt"].as_str());
    at.unwrap_or_default().to_owned()
}

fn woke_at(record: &Map<String, Value>) -> Option<&str> {
    let mut events = record.get("events")?.as_array()?.iter().rev();
    events.find(|e| e["type"] == "woke")?["at"].as_str()
}

fn found<'a>(crew: &'a Crew, name: &str, thread: Option<&Thread>) -> Option<&'a Value> {
    crew.chat(name, thread.map_or(&Value::Null, |thread| &thread.at))
}

/// The Home of the bot `name`, or its session of `thread`, opened by one caller at a time so there
/// is only one.
fn home(call: &Call, name: &str, thread: Option<&Thread>) -> Result<Home, Failure> {
    crate::profile::managed::rules::on("bots.enabled")?;
    let config = crate::profile::config::opened(call)?;
    alone(call, name, |bot| {
        let name = bot["name"].as_str().unwrap_or_default();
        let crew = Crew::load(call)?;
        let Some(found) = found(&crew, name, thread) else {
            return start(call, config, bot, thread);
        };
        let open = match thread {
            Some(_) => thread::again(call, &config, bot, &crew, found)?,
            None if is_up(call, found)? => Some(opened(call, config.clone(), found)?),
            None => None,
        };
        if let Some(open) = open {
            return Ok(open);
        }
        // It cannot go on, as when its agent or its window is gone: it is ended, and a new one starts.
        crate::bots::record::remove::stop(call, found)?;
        start(call, config, bot, thread)
    })
}

/// `f` on the bot `name` while nothing else opens its Home, renames or removes it.
pub(crate) fn alone<T>(
    call: &Call,
    name: &str,
    f: impl FnOnce(&Value) -> Result<T, Failure>,
) -> Result<T, Failure> {
    alone_for(call, name, "home", "the bot's Home", f)
}

/// `f` on the bot `name` under its lock of `what`, which a refusal calls `said`.
pub(crate) fn alone_for<T>(
    call: &Call,
    name: &str,
    what: &str,
    said: &str,
    f: impl FnOnce(&Value) -> Result<T, Failure>,
) -> Result<T, Failure> {
    let lock = lock(call, &store::get(call, name)?, what);
    // Read again: the one before may have renamed or removed it.
    one_at_a_time(&lock, said, || f(&store::get(call, name)?))
}

/// The lock of `what` of `bot`.
pub(crate) fn lock(call: &Call, bot: &Value, what: &str) -> PathBuf {
    let root = crate::profile::context::path_of(call, "root");
    Path::new(&root).join(format!(
        "bot-{}.{what}.lock",
        bot["id"].as_str().unwrap_or_default()
    ))
}

/// `f` under `lock`, which a start holds for seconds.
pub(crate) fn one_at_a_time<T>(
    lock: &Path,
    what: &str,
    f: impl FnOnce() -> Result<T, Failure>,
) -> Result<T, Failure> {
    crate::shared::state::waited(lock, LOCK_TRIES, LOCK_PAUSE_MS, f)
        .ok_or_else(|| Failure::internal(format!("{} cannot be written", lock.display())))?
        .map_err(|()| crate::shared::state::locked_by(what, lock, "bot"))?
}

/// Whether the Home `r` can be spoken to: asleep, or its agent's window runs.
pub(crate) fn is_up(call: &Call, r: &Value) -> Result<bool, Failure> {
    if r.get("sleeping").is_some() {
        return Ok(true);
    }
    let pane = crate::sessions::window::tmux::found_window(call, r).map_err(Failure::from)?;
    Ok(pane.is_some_and(|pane| pane["dead"] != true))
}

fn opened(call: &Call, config: Value, found: &Value) -> Result<Home, Failure> {
    let record = found.as_object().cloned().unwrap_or_default();
    if found.get("sleeping").is_none() {
        return Ok(Home {
            since: started_at(&record),
            record,
            how: "open",
            warning: None,
        });
    }
    let ctx = Ctx::new(call, config).ok_or_else(unopened)?;
    let since = crate::shared::state::now_iso();
    let woke: Result<_, Refusal> = wake::wake(call, &ctx, record).ok_or_else(unopened)?;
    let (record, warning) = woke.map_err(|(code, message)| Failure::new(code, message))?;
    Ok(Home {
        record,
        how: "woke",
        since,
        warning,
    })
}

fn unopened() -> Failure {
    Failure::internal("the bot's Home could not be opened")
}

/// A new Home of `bot`, or its session of `thread` or a separate chat, for a caller that holds the bot's Home (`alone`).
pub(crate) fn start(
    call: &Call,
    config: Value,
    bot: &Value,
    thread: Option<&Thread>,
) -> Result<Home, Failure> {
    launch(call, config, bot, thread, None)
}

fn launch(
    call: &Call,
    config: Value,
    bot: &Value,
    thread: Option<&Thread>,
    automation: Option<Value>,
) -> Result<Home, Failure> {
    let text = |key: &str| bot[key].as_str();
    // Work the person handed over has its own worktree, maybe of another project.
    let folder = thread.and_then(|thread| thread.folder.as_ref());
    let borrows = (thread.is_some() || automation.is_some()) && folder.is_none();
    let goal = automation
        .is_none()
        .then(|| {
            let kind = brief::Kind::of(|key| {
                thread.is_some_and(|thread| thread.key == key)
                    || (key == "worktree" && folder.is_some())
            });
            brief::goal(call, &config, bot, kind)
        })
        .transpose()?;
    let project = folder.map(|f| f.project.as_str()).or(text("project"));
    let on_project = project.is_some() && folder.is_none();
    let branch = worktree::branch(bot);
    let worktree = match folder {
        Some(folder) => Some(folder.worktree.clone()),
        None => worktree::found(call, bot)?,
    };
    let makes = on_project && worktree.is_none();
    if makes {
        worktree::forget_deleted(call, bot)?;
    }
    // Only Home owns the bot's worktree, even when a check or thread starts first.
    let (worktree, shared) = if borrows {
        (None, worktree)
    } else {
        (worktree, None)
    };
    let needs_chat = crate::agents::command::needs_chat(
        bot["agent"].as_str().unwrap_or_default(),
        Some(crate::bots::crew::workers::permission(bot)),
        bot.get("appsOff"),
    );
    // Its own setting, not other sessions': a bot is talked to, so Chat is its default.
    let view = match config["sessions"]["botView"].as_str() {
        // A fresh unattended check needs a host that accepts its first prompt without a wake hook.
        Some("terminal") if automation.is_none() && needs_chat.is_none() => "terminal",
        _ => "structured",
    };
    let open = Open {
        worker: false,
        project,
        general: project.is_none(),
        agent: text("agent"),
        mode: None,
        model: text("model"),
        effort: text("effort"),
        view: Some(view),
        goal,
        parent: None,
        no_parent: true,
        after: None,
        branch: makes.then(|| branch.clone()),
        base: None,
        background: false,
        with: Vec::new(),
        from: None,
        attach: false,
        checkout: None,
        worktree,
        decided: None,
        cwd: shared.as_ref().and_then(|w| w["path"].as_str()),
        automation,
        review: None,
        bot: text("name"),
        slack: thread,
        advisor: None,
        share: None,
    };
    match crate::sessions::start::open::opened(call, config, &open).ok_or_else(unopened)? {
        Opened::Started(record, _, warning, _) => {
            if on_project && bot["branch"] != branch.as_str() {
                keep_branch(call, bot, &branch)?;
            }
            let record = if borrows && makes {
                worktree::shared(call, record)?
            } else {
                record
            };
            if !borrows && folder.is_none() {
                proposals::outcome::follow(call, bot, &id_of(&record));
            }
            Ok(Home {
                since: started_at(&record),
                record,
                how: "started",
                warning,
            })
        }
        Opened::Refused(failure) => Err(failure),
        // Only --with says its own refusal, and a Home has none.
        Opened::Said(_) => Err(unopened()),
    }
}

/// Keeps the branch the Home runs on with the bot, so a new name leaves it where it works.
fn keep_branch(call: &Call, bot: &Value, branch: &str) -> Result<(), Failure> {
    store::edit(call, &bot["id"], |kept| {
        kept.insert("branch".into(), json!(branch));
    })
    .map(drop)
}
