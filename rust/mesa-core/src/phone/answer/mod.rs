//! packages/core/src/phone/serve/answer.ts `answerCall`: one call from the phone answered through
//! the owners the CLI's commands use, or the message of the error the original throws.
//!
//! The session screen is phone/answer/detail.rs's, the changes calls phone/answer/changes.rs's, the crew calls
//! phone/answer/crew.rs's, a bot's phone/answer/bots.rs's, starting work phone/answer/start.rs's, the PR calls phone/answer/prs.rs's.
//! shortcut: most calls go through their command's whole answer in this process (`command`),
//! its flags parsed again; give each owner a function returning data when it is next touched.

mod automations;
mod bots;
pub mod changes;
mod chat;
mod chat_search;
pub mod crew;
pub mod detail;
pub mod history;
mod once;
pub(crate) mod photos;
pub mod prs;
mod settings;
pub mod start;
pub mod usage;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::phone::serve::rows::Kept;

/// `answerCall(deps, call)` for a call phone/protocol/rpc.rs checked.
pub fn answer(call: &Call, kept: &Kept, asked: &Value) -> Result<Value, String> {
    let method = asked["method"].as_str().unwrap_or_default();
    let text = |k: &str| asked[k].as_str().unwrap_or_default();
    match method {
        "sessions" => Ok(json!({"rows": board_rows(call, kept)?})),
        "settings" | "set-settings" | "restart-model" => settings::answer(call, kept, asked),
        "session" => {
            crate::phone::answer::detail::session(call, kept, text("id"), asked["replies"].as_u64())
        }
        "chat-search" => chat_search::search(
            call,
            kept,
            text("id"),
            text("query"),
            asked["before"].as_f64().map(|n| n as usize),
            asked["offset"].as_f64().map(|n| n as usize),
        ),
        "step" => crate::phone::answer::detail::step(call, kept, text("id"), text("step")),
        "worktrees" => worktrees(call, text("project")),
        "bots" => bots::list(call, kept),
        "inbox" => inbox(call),
        "prompt" => prompt(call, text("id"), asked["questions"] == true),
        "prompts" => prompts(call),
        "send" => {
            let mut result = reply(call, asked)?;
            if let Some(extra) = asked["extraImages"].as_array() {
                result["photos"] = json!(extra.len() + 1);
            }
            Ok(result)
        }
        "answer" => answer_prompt(call, asked),
        "act" => act(call, asked),
        "unqueue" => {
            crate::sessions::input::queue::cancel(call, text("message")).map(|_| json!({}))
        }
        "keys" => {
            let keys: Vec<&str> = asked["keys"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let values = [&[text("id")], keys.as_slice()].concat();
            run(call, &["keys"], &values, &[("via", "phone")])
                .map(|_| json!({}))
                .map_err(|e| crate::sessions::host::client::js_string(&e["message"]))
        }
        "output" => detail::output(call, text("id")),
        "screen" => screen(call, text("id"), &asked["cols"], &asked["rows"]),
        "usage" => usage(call, kept),
        "projects" => shown(call).map(|rows| {
            let shown: Vec<Value> = rows
                .iter()
                .map(|p| json!({"name": p["name"], "label": p["label"]}))
                .collect();
            json!({"projects": shown})
        }),
        "history" => {
            let names: Vec<String> = shown(call)?
                .iter()
                .filter_map(|p| p["name"].as_str().map(str::to_owned))
                .collect();
            let query = Some(crate::shared::formats::schema::js_trim(text("query")))
                .filter(|q| !q.is_empty());
            crate::phone::answer::history::phone_history(
                &names,
                query,
                |project| run(call, &["history"], &[project], &[]),
                |project, query| run(call, &["history", "search"], &[project, query], &[]),
            )
        }
        "pushes" => pushes(call, &asked["set"]),
        "noticesRead" => command(call, &["notifications", "read", "--all"], &[]),
        // The command refuses an empty id as usage; markRead finds no such item.
        "noticeRead" if text("id").is_empty() => Err("no inbox item ".into()),
        "noticeRead" => command(call, &["notifications", "read"], &[text("id")]).map(|_| json!({})),
        "mark" => {
            let how = if asked["unread"] == true {
                "unread"
            } else {
                "read"
            };
            command(call, &[how], &[text("id")]).map(|_| json!({}))
        }
        _ => automations::answer(call, asked)
            .or_else(|| bots::answer(call, kept, asked))
            .or_else(|| crate::phone::answer::changes::answer(call, asked))
            .or_else(|| crate::phone::answer::crew::answer(call, asked))
            .or_else(|| crate::phone::answer::start::answer(call, asked))
            .or_else(|| crate::phone::answer::prs::answer(call, asked))
            .unwrap_or_else(|| Err(format!("mesa phone serve does not answer {method}"))),
    }
}

/// answer.ts `boardRows`: the phone's rows as the kept look has them, each waiting one with its
/// `ask`, each with how many replies it has queued.
pub fn board_rows(call: &Call, kept: &Kept) -> Result<Vec<Value>, String> {
    let rows = crate::phone::serve::rows::phone_rows(&kept.board(call)?);
    let rows = kept.asked(call, rows);
    let held = crate::sessions::input::queue::listed(call)?;
    Ok(crate::phone::serve::rows::queued_rows(rows, &held))
}

/// The profile's phone-queue.json (service.ts `queueFile`).
pub fn queue_file(call: &Call) -> Result<std::path::PathBuf, String> {
    let root = crate::profile::context::path(call, "root").ok_or("no profile")?;
    Ok(std::path::Path::new(&root).join("phone-queue.json"))
}

/// session-steer.ts `send`: `mesa send` as a person, its receipt naming the phone; `yes` past a
/// guardrail ask. The command's error whole; `unanswered` set where Rust does not answer it.
pub fn send(call: &Call, id: &str, text: &str, yes: bool) -> Result<Value, Value> {
    let words: &[&str] = if yes {
        &["send", "--no-from", "--yes"]
    } else {
        &["send", "--no-from"]
    };
    run(call, words, &[id, text], &[("via", "phone")])
}

/// deliver.ts `waitsForTurn` (BUSY_STATES) or waiting on a person (WAITING_STATES).
pub fn busy(state: &Value) -> bool {
    matches!(state.as_str(), Some("working" | "queued"))
}

/// Shared by the phone composer capability and the listener's send-time check.
pub(super) fn interactive_agent(row: &Value) -> bool {
    row["kind"] == "interactive"
        && row["endedAt"].is_null()
        && row["archivedAt"].is_null()
        && (row["alive"] == true || crate::phone::serve::rows::asleep(row))
        && row["agent"]
            .as_str()
            .and_then(crate::agents::command::binary)
            .is_some()
}

/// `managed`'s board row, as the board has it.
pub fn managed_row(call: &Call, kept: &Kept, id: &str) -> Result<Value, String> {
    let find = |rows: Vec<Value>| rows.into_iter().find(|r| r["id"] == id);
    let found = match find(kept.board(call)?) {
        Some(row) => Some(row),
        None if crate::sessions::board::list::empty(call).is_some() => None,
        None => find(
            crate::sessions::board::look::rows(call, "archived")
                .and_then(Result::ok)
                .ok_or("mesa phone serve does not answer this board in Rust yet")?,
        ),
    };
    match found {
        Some(row) if row["managed"] == true => Ok(row),
        _ => Err(format!("no session {id}")),
    }
}

/// answer-steer.ts `reply`: typed now through `mesa send` (`mesa type` for a plain terminal), or,
/// to a session at work the guardrail lets through, queued for when its turn ends; a stop the
/// guardrail makes is the phone's ask or block.
fn reply(call: &Call, asked: &Value) -> Result<Value, String> {
    let id = asked["id"].as_str().unwrap_or_default();
    let board = crate::sessions::board::look::delivery(call)
        .and_then(Result::ok)
        .ok_or("mesa phone serve cannot read the board")?;
    let row = crate::phone::serve::rows::managed(&board)
        .find(|r| r["id"] == id)
        .ok_or_else(|| format!("no session {id}"))?;
    let terminal = row["agent"] == "terminal";
    let (text, images) = photos::prepare(call, row, asked)?;
    let text = text.as_str();
    let yes = asked["yes"] == true;
    use crate::sessions::input::queue;
    let file = queue_file(call)?;
    let send_id = if images.is_empty() {
        None
    } else {
        Some(crate::shared::state::uuid().ok_or("no id")?)
    };
    let hold = |send_id: &str| -> Result<Value, String> {
        queue::hold_photos(&file, id, send_id, text, yes, &images)?;
        Ok(json!({"status":"queued","sendId":send_id}))
    };
    // A previous reply can still be waiting between the hook and the next drain.
    if !terminal
        && (busy(&row["lastState"]["state"])
            || queue::all(&file)?
                .iter()
                .any(|m| m["session"] == id && m["uncertain"] != true))
    {
        let dir = crate::profile::context::path(call, "sessions").ok_or("no profile")?;
        let record = crate::sessions::record::store::get(std::path::Path::new(&dir), id)
            .ok_or_else(|| format!("mesa phone serve does not read session {id} in Rust yet"))?;
        let project = record.get("project").and_then(Value::as_str);
        let scope = project.filter(|p| *p != crate::sessions::record::store::GENERAL_PROJECT);
        let typed = crate::shared::text::untrusted::typeable(text);
        let check = crate::decisions::guardrail::check(call, &typed, scope)
            .ok_or("mesa phone serve does not check this reply in Rust yet")?;
        if check.verdict == "allow" || (check.verdict == "ask" && yes) {
            if let Some(send_id) = &send_id {
                return hold(send_id);
            }
            queue::add(call, &file, id, text, yes, queue::Origin::default(), None)?;
            return Ok(json!({"status": "queued"}));
        }
        // The normal send gate records the refusal and its decision in the receipt.
    }
    let since = crate::shared::state::now_iso();
    let sent = if let Some(send_id) = &send_id {
        match photos::send(call, row, text, yes, &images, send_id) {
            Ok(_) => return Ok(json!({"status":"sent", "sendId":send_id})),
            Err(e) if e["busy"] == true => return hold(send_id),
            Err(e) => Err(e),
        }
    } else if terminal {
        let words: &[&str] = if yes { &["type", "--yes"] } else { &["type"] };
        run(call, words, &[id, text], &[("via", "phone")])
    } else {
        send(call, id, text, yes)
    };
    match sent {
        Ok(result) if result["waiting"] == "uncertain" => {
            Ok(json!({"status": "uncertain", "reason": crate::sessions::input::handoff::UNCERTAIN}))
        }
        Ok(result)
            if result["waiting"] == "hook"
                && let Some(labelled) = taken(call, id, &result["chars"], &since) =>
        {
            Ok(match labelled {
                true => json!({"status": "uncertain", "reason": LABELLED}),
                false => json!({"status": "sent"}),
            })
        }
        Ok(result) if result["waiting"] == "hook" => {
            Ok(json!({"status": "queued", "reason": "Waiting for the next eligible agent hook."}))
        }
        Ok(_) => Ok(json!({"status": "sent"})),
        Err(e) => stopped(&e),
    }
}

/// What the phone is told of a command's error `e`: the guardrail's ask or block with its reason,
/// else its message.
fn stopped(e: &Value) -> Result<Value, String> {
    if e["code"] != "guardrail_blocked" {
        return Err(crate::sessions::host::client::js_string(&e["message"]));
    }
    let check = &e["details"];
    let status = if check["verdict"] == "block" {
        "blocked"
    } else {
        "ask"
    };
    Ok(json!({"status": status, "reason": check["reason"]}))
}

/// How long a reply waits for an idle Claude Terminal's wake hook, well inside the phone's 10 s.
const WAKE_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// What the phone says of words that reached Claude as a hook's.
pub(crate) const LABELLED: &str = "Claude has this message, but marked as not from you, because Claude Code did not take it as typed. If it approves something, answer in the Terminal.";

/// `took`, waited for until the phone should have its answer.
fn taken(call: &Call, id: &str, chars: &Value, since: &str) -> Option<bool> {
    let started = std::time::Instant::now();
    loop {
        match took(call, id, chars, since) {
            Ok(None) if started.elapsed() < WAKE_WAIT => {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            seen => return seen.ok().flatten(),
        }
    }
}

/// Whether Claude took the `chars` a person queued for `id` at `since` or later, and if so, whether
/// labelled as not the person's: its record says so (sessions/input/send.rs `recorded`), and a
/// message cancelled meanwhile leaves none there. Any person's words count when `chars` is null, and
/// another agent's record is an error, as it never says.
pub(crate) fn took(call: &Call, id: &str, chars: &Value, since: &str) -> Result<Option<bool>, ()> {
    let dir = crate::profile::context::path_of(call, "sessions");
    let record = crate::sessions::record::store::get(std::path::Path::new(&dir), id);
    let record = record.filter(|r| r.get("agent") == Some(&json!("claude")));
    let record = record.ok_or(())?;
    let events = record.get("events").and_then(Value::as_array);
    let took = events.into_iter().flatten().find(|e| {
        e["type"] == "send"
            && e["from"].is_null()
            && (chars.is_null() || e["chars"] == *chars)
            && e["at"].as_str().is_some_and(|at| at >= since)
    });
    Ok(took.map(|event| event["labelled"] == true))
}

/// screen.ts `sessionScreen`: the window held at the phone's size (resizeSession, hold), where
/// its output log ends (outputSince's `to` with no `from`), then backend.ts `captureScreen`:
/// its history and screen with colours, lines ended CRLF, the cursor placed after.
fn screen(call: &Call, id: &str, cols: &Value, rows: &Value) -> Result<Value, String> {
    known(call, id)?;
    let dir = crate::profile::context::path(call, "sessions").ok_or("no profile")?;
    let record = crate::sessions::record::store::get(std::path::Path::new(&dir), id)
        .ok_or_else(|| format!("mesa phone serve does not read session {id} in Rust yet"))?;
    let tmux = &record["tmux"];
    let target = (
        tmux["session"].as_str().unwrap_or_default(),
        tmux["window"].as_str().unwrap_or_default(),
    );
    let socket = crate::sessions::window::tmux::socket(call).ok_or("no profile")?;
    let on = |command: &str, rest: &[&str]| {
        crate::sessions::window::tmux::on_window(&socket, target, command, rest)
            .map_err(|failed| failed.message)
    };
    let (x, y) = (cols.to_string(), rows.to_string());
    on("resize-window", &["-x", &x, "-y", &y])?;
    let logs = crate::profile::context::path(call, "logs").ok_or("no profile")?;
    let at = std::fs::metadata(format!("{logs}/{id}.log")).map_or(0, |m| m.len());
    let cursor = on("display-message", &["-p", "#{cursor_x} #{cursor_y}"])?;
    let text = on("capture-pane", &["-p", "-e", "-S", "-"])?;
    // Number() of each word, 0 when missing; tmux prints two whole numbers, never NaN's words.
    let mut words = crate::shared::formats::schema::js_trim(&cursor)
        .split(' ')
        .map(|n| n.parse::<i64>().unwrap_or(0));
    let (cx, cy) = (words.next().unwrap_or(0), words.next().unwrap_or(0));
    let lines = text
        .strip_suffix('\n')
        .unwrap_or(&text)
        .replace('\n', "\r\n");
    let screen = format!("{lines}\x1b[{};{}H", cy + 1, cx + 1);
    Ok(json!({"text": screen, "at": at}))
}

/// start.ts `shown`: the projects not hidden, by their last session (`mesa projects`).
fn shown(call: &Call) -> Result<Vec<Value>, String> {
    let rows = command(call, &["projects", "--sort=last-session"], &[])?;
    Ok(rows
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| !crate::shared::formats::js_json::truthy(&p["hidden"]))
        .cloned()
        .collect())
}

/// answer.ts `usage`: `mesa usage`'s report (usage/service.rs list), then the board's Mesa sessions
/// and each agent's Plan limits as `mesa usage limits` reads them.
fn usage(call: &Call, kept: &Kept) -> Result<Value, String> {
    let unsure = || "mesa phone serve does not answer usage in Rust yet".to_owned();
    let listed = crate::cli::output::quietly(|| crate::usage::service::list(call, None))
        .ok_or_else(unsure)?;
    let board = kept.board(call)?;
    let rows: Vec<Value> = crate::phone::serve::rows::managed(&board)
        .map(crate::phone::serve::rows::to_phone_row)
        .collect();
    let limits = crate::profile::config::opened(call)
        .map(|config| {
            crate::usage::limits::read(call, &config, crate::usage::limits::Ask::Readings).0
        })
        .unwrap_or_default();
    crate::phone::answer::usage::phone_usage(&listed.rows, &listed.report, &rows, limits)
        .ok_or_else(unsure)
}

/// pushes.ts `answerPushes`: each of `set` as `mesa config set phone.<key>` sets it, in the
/// schema's order, then the phone settings read back.
fn pushes(call: &Call, set: &Value) -> Result<Value, String> {
    for (key, value) in set.as_object().into_iter().flatten() {
        let text = match value {
            Value::String(s) => s.clone(),
            Value::Number(_) => {
                crate::shared::formats::js_json::number_text(value.as_f64().unwrap_or_default())
            }
            other => other.to_string(),
        };
        command(call, &["config", "set"], &[&format!("phone.{key}"), &text])?;
    }
    let unsure = || "mesa phone serve does not read these settings in Rust yet".to_owned();
    let config = crate::cli::output::quietly(|| crate::profile::config::open(call))
        .ok_or_else(unsure)?
        .map_err(|_| unsure())?;
    let phone = &config["phone"];
    Ok(
        json!({"push": phone["push"], "awayAfter": phone["awayAfter"], "finished": phone["finished"]}),
    )
}

/// answer.ts `answer`: `mesa answer` as a person on the phone; `stale` when the prompt answered
/// is no longer the one waiting (isStale).
fn answer_prompt(call: &Call, asked: &Value) -> Result<Value, String> {
    let id = asked["id"].as_str().unwrap_or_default();
    let prompt = format!("--prompt={}", asked["prompt"].as_str().unwrap_or_default());
    let mut words = vec!["answer".to_owned(), prompt];
    if let Some(text) = asked["text"].as_str() {
        words.push(format!("--text={text}"));
    }
    if asked["answers"].is_array() {
        words.push(format!("--answers={}", asked["answers"]));
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let mut values = vec![id];
    values.extend(asked["option"].as_str());
    match run(call, &words, &values, &[("via", "phone")]) {
        Ok(_) => Ok(json!({"status": "answered"})),
        Err(e) if e["details"]["stale"] == true => Ok(json!({"status": "stale"})),
        Err(e) => Err(crate::sessions::host::client::js_string(&e["message"])),
    }
}

/// session-steer.ts `act`: the action on the session through its command (`mesa stop` without
/// --descendants is sessions.stop); the session a resume, fork or handoff started.
fn act(call: &Call, asked: &Value) -> Result<Value, String> {
    let id = asked["id"].as_str().unwrap_or_default();
    let action = asked["action"].as_str().unwrap_or_default();
    let text = asked["text"].as_str().unwrap_or_default();
    let started = |data: Value| json!({"session": data["id"]});
    match action {
        "resume" | "fork" => command(call, &[action], &[id]).map(started),
        "rename" => command(call, &["rename"], &[id, text]).map(|_| json!({})),
        "stop" | "archive" | "unarchive" => command(call, &[action], &[id]).map(|_| json!({})),
        "handoff" => handoff(call, id, text).map(|data| json!({"session": data["to"]})),
        _ => Err(format!(
            "mesa phone serve does not {action} sessions in Rust yet"
        )),
    }
}

/// session-steer.ts `act` handoff: the phone's note written to handoffs/phone-<id>.md for
/// `mesa handoff` to copy, and removed after, whatever the handoff did.
fn handoff(call: &Call, id: &str, text: &str) -> Result<Value, String> {
    let unsure = || "mesa phone serve does not write this handoff note in Rust yet".to_owned();
    let dir = crate::profile::context::path(call, "handoffs").ok_or("no profile")?;
    let note = format!(
        "{dir}/phone-{}.md",
        crate::shared::state::uuid().ok_or_else(unsure)?
    );
    std::fs::create_dir_all(&dir).map_err(|_| unsure())?;
    crate::shared::state::write_atomic(std::path::Path::new(&note), text.as_bytes(), 0o666)
        .ok_or_else(unsure)?;
    let done = command(call, &["handoff", &format!("--note={note}")], &[id]);
    let _ = std::fs::remove_file(&note);
    done
}

/// store.ts `get`'s refusal of an id that names no readable record; `Err` when this port is
/// not sure of the record.
pub fn known(call: &Call, id: &str) -> Result<(), String> {
    let dir = crate::profile::context::path(call, "sessions").ok_or("no profile")?;
    let unsure = || format!("mesa phone serve does not read session {id} in Rust yet");
    if !crate::profile::context::is_session_id(id) {
        return Err(format!("no session {id}"));
    }
    match crate::sessions::record::store::find(std::path::Path::new(&dir), id) {
        Some(Ok(Some(_))) => Ok(()),
        Some(Ok(None)) => Err(format!("no session {id}")),
        _ => Err(unsure()),
    }
}

/// answer.ts `prompt`: session `id`'s pending prompt (pendingPrompt), without its session; one of
/// several `questions` only for a phone that shows them.
fn prompt(call: &Call, id: &str, questions: bool) -> Result<Value, String> {
    known(call, id)?;
    let read = crate::cli::output::quietly(|| crate::sessions::answer::pending::prompt(call, id));
    let mut prompt = read
        .ok_or_else(|| format!("mesa phone serve does not read session {id}'s prompt in Rust yet"))?
        .map_err(|failed| failed.message)?;
    if !questions && prompt["questions"].is_array() {
        let reason = "update Mesa on the phone to answer several questions there";
        return Ok(json!({"status": "unsupported", "reason": reason}));
    }
    if let Some(map) = prompt.as_object_mut() {
        map.remove("session");
        // The phone's card shows the file alone.
        map.remove("edit");
    }
    Ok(prompt)
}

/// answer-steer.ts `prompts`: the saved prompts, each its name and text.
fn prompts(call: &Call) -> Result<Value, String> {
    let file = crate::profile::context::path(call, "prompts").ok_or("no profile")?;
    let list = crate::profile::prompts::list(std::path::Path::new(&file))
        .ok_or("mesa phone serve does not read these saved prompts in Rust yet")?;
    Ok(json!({"prompts": list}))
}

/// A call answered by the `mesa` command over the same core function, in this process: its
/// data, or its error's message, which is the message the function throws.
/// `words` name the command; the phone's `values` come after `--`, so none reads as a flag.
pub fn command(call: &Call, words: &[&str], values: &[&str]) -> Result<Value, String> {
    run(call, words, values, &[])
        .map_err(|e| crate::sessions::host::client::js_string(&e["message"]))
}

/// `command` with `extra` options no flag carries; its error whole (code, message, details).
pub fn run(
    call: &Call,
    words: &[&str],
    values: &[&str],
    extra: &[(&str, &str)],
) -> Result<Value, Value> {
    let profile = crate::profile::context::name(call).ok_or(json!({"message": "no profile"}))?;
    let args: Vec<String> = words
        .iter()
        .chain(&["--profile", &profile, "--json", "--"])
        .chain(values)
        .map(|w| (*w).to_owned())
        .collect();
    let envelope = crate::cli::commands::captured(&args, extra).ok_or_else(|| {
        let message = format!("mesa phone serve does not answer {} in Rust yet", words[0]);
        json!({"message": message, "unanswered": true})
    })?;
    match envelope {
        Value::Object(mut out) if out.get("ok") == Some(&Value::Bool(true)) => {
            Ok(out.remove("data").unwrap_or(Value::Null))
        }
        mut out => Err(out["error"].take()),
    }
}

/// start.ts `worktrees`: a project's linked worktrees on a branch (`mesa worktrees list`).
fn worktrees(call: &Call, project: &str) -> Result<Value, String> {
    let rows = command(call, &["worktrees", "list"], &[project])?;
    let linked: Vec<Value> = rows
        .as_array()
        .ok_or("worktrees list gave no rows")?
        .iter()
        .filter(|w| {
            !crate::shared::formats::js_json::truthy(&w["main"])
                && crate::shared::formats::js_json::truthy(&w["branch"])
        })
        .map(|w| json!({"path": w["path"], "branch": w["branch"]}))
        .collect();
    Ok(json!({"worktrees": linked}))
}

/// inbox.ts `inbox`: the newest 50 notices (`mesa notifications`), cut to what the phone shows.
fn inbox(call: &Call) -> Result<Value, String> {
    let items = command(call, &["notifications"], &[])?;
    let notices: Vec<Value> = items
        .as_array()
        .ok_or("notifications gave no items")?
        .iter()
        .take(50)
        .map(phone_notice)
        .collect();
    Ok(json!({"notices": notices}))
}

/// inbox.ts `toPhoneNotice`.
fn phone_notice(item: &Value) -> Value {
    let mut notice = json!({"id": item["id"], "kind": item["kind"], "at": item["at"],
        "title": item["title"]});
    if crate::shared::formats::js_json::truthy(&item["detail"]) {
        notice["detail"] = item["detail"].clone();
    }
    notice["read"] = item["read"].clone();
    let target = &item["target"];
    if target["kind"] == "session" {
        let title = match &item["sessionTitle"] {
            Value::Null => target["id"].clone(),
            title => title.clone(),
        };
        notice["session"] = json!({"id": target["id"], "title": title});
    }
    if crate::shared::formats::js_json::truthy(&item["gate"]) {
        notice["gate"] = item["gate"]["id"].clone();
    }
    notice
}
