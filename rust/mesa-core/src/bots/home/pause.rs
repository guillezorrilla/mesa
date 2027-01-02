//! `mesa bots pause` and `resume`: a bot's Home, separate chats and Slack threads stopped mid-turn, with its workers when asked, and
//! kept from starting anything until it is resumed, when it gets what waited (bots/home/held.rs).

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::crew::{self, Crew};
use crate::bots::home::held;
use crate::bots::{home, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, add_warning, say_data};
use crate::sessions::input::send;

/// `of` done for every `key` (a bot's name, a chat's session) `call` names, each with its own result;
/// exits 2 when one failed.
pub(super) fn each(
    call: &Call,
    key: &str,
    of: impl Fn(&str) -> Result<(Value, String), Failure>,
) -> Result<ExitCode, Failure> {
    let mut names: Vec<&str> = Vec::new();
    let more = call.rest("more").iter().map(String::as_str);
    for name in std::iter::once(call.arg(key)).chain(more) {
        if !names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
            names.push(name);
        }
    }
    let mut items = Vec::new();
    let mut lines = Vec::new();
    for name in names {
        match of(name) {
            Ok((result, said)) => {
                lines.push(format!("{name}: {said}"));
                items.push(json!({key: name, "ok": true, "result": result}));
            }
            Err(failure) => {
                lines.push(format!("{name}: {}", failure.message));
                let error = json!({"code": failure.code, "message": failure.message});
                items.push(json!({key: name, "ok": false, "error": error}));
            }
        }
    }
    let failed = items.iter().any(|i| i["ok"] == false);
    let code = say_data(call.json, &json!({"items": items}), &lines.join("\n"));
    Ok(if failed { ExitCode::from(2) } else { code })
}

/// `f` while nothing else pauses, resumes or starts over the bot `name`; taken before its Home's lock.
pub(crate) fn alone<T>(
    call: &Call,
    name: &str,
    f: impl FnOnce(&Value) -> Result<T, Failure>,
) -> Result<T, Failure> {
    home::alone_for(call, name, "pause", "the bot's pause", f)
}

pub(crate) fn pause(call: &Call) -> Result<ExitCode, Failure> {
    let done = each(call, "name", |name| {
        alone(call, name, |bot| {
            paused(call, bot, call.values.given("stop-workers"))
        })
    });
    crate::bots::advisor::overdue::pass_on(call);
    done
}

/// Pauses the bot `name` and says what `mesa bots pause` does of it; its workers carry on.
pub(crate) fn one(call: &Call, name: &str) -> Result<Value, Failure> {
    alone(call, name, |bot| paused(call, bot, false)).map(|(data, _)| data)
}

/// `bot` paused, or paused already: nothing new reaches it from the first write on, then its Home's
/// turn is stopped, and with `workers` every worker that does not wait on the person.
fn paused(call: &Call, bot: &Value, workers: bool) -> Result<(Value, String), Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    let at = bot["paused"]["at"].as_str().map(str::to_owned);
    let at = at.unwrap_or_else(crate::shared::state::now_iso);
    store::edit(call, &bot["id"], |kept| {
        kept.entry("paused").or_insert_with(|| json!({"at": at}));
    })?;
    let crew = Crew::load(call)?;
    let rows = crew::board(call)?;
    // The board's look at a session, which is newer than its record.
    let now = |r: &Value| {
        let row = rows.iter().find(|row| row["id"] == r["id"]);
        row.unwrap_or(r).clone()
    };
    let mut stopped = Vec::new();
    // Not kept for the resume, as the Home did none of it.
    let mut threads = Vec::new();
    let mut separate = Vec::new();
    let mut checks = Vec::new();
    let mut warnings = Vec::new();
    let own = |r: &&Value| r["bot"] == name && !crew::is_run(r);
    let chats = crew.live(name).into_iter().filter(own);
    for chat in chats
        .map(now)
        .filter(|r| r["lastState"]["state"] == "working")
    {
        // shortcut: a prompt its agent queued before the pause starts a turn after this one; stop
        // it again here if bots are ever left working by that.
        match crate::sessions::ops::interrupt_turn(call, &chat) {
            Ok(()) if crew::is_home(&chat) => {
                stopped.push(json!({"session": chat["id"], "what": "turn"}));
            }
            Ok(()) if crew::is_check(&chat) => {
                checks.push(json!({"session": chat["id"], "what": "check"}))
            }
            Ok(()) if crew::is_separate(&chat) => {
                separate.push(json!({"session": chat["id"], "what": "chat"}));
            }
            Ok(()) => threads.push(json!({"session": chat["id"], "what": "thread"})),
            Err(why) => warnings.push(format!("its turn was not stopped: {why}")),
        }
    }
    if workers {
        for worker in crew.live(name) {
            if worker["bot"] == name || send::waiting(&now(worker)) {
                continue;
            }
            match crate::bots::record::remove::stop(call, worker) {
                Ok(()) => stopped.push(json!({"session": worker["id"], "what": "worker"})),
                Err(failure) => warnings.push(failure.message),
            }
        }
        let ids: Vec<&str> = stopped
            .iter()
            .filter_map(|s| s["session"].as_str())
            .collect();
        match crate::tasks::file::back_to_ready(call, &ids) {
            Ok(tasks) => {
                for (worker, task) in tasks {
                    let of = stopped.iter_mut().find(|s| s["session"] == worker.as_str());
                    if let Some(of) = of {
                        of["task"] = json!(task);
                    }
                }
            }
            Err(failure) => {
                warnings.push(format!(
                    "its tasks are not ready again: {}",
                    failure.message
                ));
            }
        }
    }
    store::edit(call, &bot["id"], |kept| {
        let mut all = kept["paused"]["stopped"].as_array().cloned();
        let all = all.get_or_insert_default();
        for stop in &stopped {
            // Paused again, the turn this pause cut off may still read as one.
            if !all.contains(stop) {
                all.push(stop.clone());
            }
        }
        kept["paused"]["stopped"] = json!(all);
    })?;
    let crew = Crew::load(call)?;
    let running: Vec<Value> = crew
        .live(name)
        .into_iter()
        .filter(|r| r["bot"] != name)
        .map(|r| crate::cli::commands::agent_row(&now(r)))
        .collect();
    let turn = stopped.iter().any(|s| s["what"] == "turn");
    let mut said = match (turn, stopped.len() - usize::from(turn)) {
        (true, 0) => "paused, its turn stopped".to_owned(),
        (false, 0) => "paused".to_owned(),
        (true, n) => format!("paused, its turn and {n} workers stopped"),
        (false, n) => format!("paused, {n} workers stopped"),
    };
    if !threads.is_empty() {
        said.push_str(&format!(
            "; turns stopped in Slack threads: {}",
            threads.len()
        ));
    }
    stopped.extend(threads);
    if !separate.is_empty() {
        said.push_str(&format!(
            "; turns stopped in separate chats: {}",
            separate.len()
        ));
        stopped.extend(separate);
    }
    if !checks.is_empty() {
        said.push_str(&format!("; monitor checks stopped: {}", checks.len()));
        stopped.extend(checks);
    }
    if !running.is_empty() {
        said.push_str(&format!("; {} workers carry on", running.len()));
    }
    let mut data =
        json!({"bot": name, "paused": {"at": at}, "stopped": stopped, "running": running});
    add_warning(&mut data, &mut said, joined(&warnings));
    Ok((data, said))
}

pub(crate) fn resume(call: &Call) -> Result<ExitCode, Failure> {
    each(call, "name", |name| {
        alone(call, name, |bot| {
            resumed(call, bot["name"].as_str().unwrap_or_default())
        })
    })
}

/// The bot `name` told what its pause stopped, then given each message that waited, in the order
/// they came; it is resumed once none is left, so a send that fails loses nothing.
fn resumed(call: &Call, name: &str) -> Result<(Value, String), Failure> {
    let mut delivered = 0;
    let mut session = Value::Null;
    let mut warnings = Vec::new();
    loop {
        let bot = store::get(call, name)?;
        let Some(since) = bot["paused"]["at"].as_str() else {
            return Ok((
                json!({"bot": name, "resumed": false, "delivered": 0}),
                "it was not paused".to_owned(),
            ));
        };
        let first = |key: &str| bot["paused"][key].as_array().filter(|a| !a.is_empty());
        let to = match first("stopped") {
            Some(_) => None,
            None => first("waiting").and_then(|waiting| waiting[0]["to"].as_str()),
        };
        let text = match (first("stopped"), first("waiting")) {
            (Some(stopped), _) => stop_note(since, stopped),
            (None, Some(waiting)) => held::as_typed(call, &waiting[0]),
            (None, None) => {
                let mut left = false;
                store::edit(call, &bot["id"], |kept| {
                    let waiting = kept["paused"]["waiting"].as_array();
                    // One came since the look above.
                    left = waiting.is_some_and(|w| !w.is_empty());
                    if !left {
                        kept.shift_remove("paused");
                    }
                })?;
                if left {
                    continue;
                }
                break;
            }
        };
        let flags = send::Flags {
            yes: true,
            no_from: true,
            resumes: true,
            ..Default::default()
        };
        let asked = home::asked_in(call, name, to, &text, flags)?;
        session = json!(asked.session);
        warnings.extend(asked.sent.warning);
        let note = first("stopped").is_some();
        delivered += usize::from(!note);
        store::edit(call, &bot["id"], |kept| {
            if note {
                kept["paused"]["stopped"] = json!([]);
            } else if let Some(waiting) = kept["paused"]["waiting"].as_array_mut() {
                waiting.remove(0);
            }
        })?;
    }
    let runs = held::waiting(call, &store::get(call, name)?)?.len();
    let mut data = json!({"bot": name, "resumed": true, "delivered": delivered, "runs": runs});
    let mut said = match delivered {
        0 => "resumed".to_owned(),
        n => format!("resumed, {n} messages delivered"),
    };
    if runs > 0 {
        said.push_str(&format!(
            "; {runs} runs of its rules start once its Home is idle"
        ));
    }
    if !session.is_null() {
        data["session"] = session;
    }
    add_warning(&mut data, &mut said, joined(&warnings));
    Ok((data, said))
}

fn joined(warnings: &[String]) -> Option<String> {
    (!warnings.is_empty()).then(|| warnings.join("; "))
}

/// What the bot is told its pause stopped.
fn stop_note(since: &str, stopped: &[Value]) -> String {
    let lines: Vec<String> = stopped
        .iter()
        .map(|s| {
            let text = |key: &str| s[key].as_str();
            let session = text("session").unwrap_or_default();
            match (text("what"), text("task")) {
                (Some("turn"), _) => "- your own turn, cut off before it ended".to_owned(),
                (_, Some(task)) => {
                    format!("- your worker {session}; its task {task} is ready to start again")
                }
                _ => format!("- your worker {session}; mesa show {session} has what it was for"),
            }
        })
        .collect();
    format!(
        "[mesa] The person paused you at {since} and has resumed you now. The pause stopped:\n{}\nContinue with what is still worth doing.",
        lines.join("\n")
    )
}
