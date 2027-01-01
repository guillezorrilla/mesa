//! `mesa bots waits`: what a bot waits for once, a time or something on a pull request, made by its
//! own session or by the person and kept on its record. The scheduler looks at each (due.rs), and the
//! bot gets its note as a prompt in the chat that made it (wake.rs).

mod add;
pub(crate) mod due;
mod limits;
pub(crate) mod wake;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::automations::scheduler;
use crate::bots::{items, note::memory, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::sessions::record::store::GENERAL_PROJECT;
use crate::shared::formats::schema::{Enum, PosInt, S, Time, iso_ms, list as many, obj, opt, text};

/// The most of a note in its rule's name, which takes 80 characters in all.
const NAME_CHARS: usize = 60;

/// What a wait is for; all but `time` are about one pull request.
pub(crate) const KINDS: &[&str] = &["time", "checks", "review", "comment", "closed"];

pub(crate) fn schema() -> S {
    many(obj(vec![
        ("id", text()),
        ("for", Enum(KINDS)),
        ("note", text()),
        // When a wait for a time is over.
        ("at", opt(Time)),
        ("pr", opt(PosInt)),
        ("url", opt(text())),
        // The last review or comment there was: only a later one counts.
        ("since", opt(Time)),
        ("expiresAt", opt(Time)),
        // The item that waits with it, by its task's id.
        ("item", opt(text())),
        // The session that made it; none when the person did.
        ("session", opt(text())),
        ("createdAt", Time),
    ]))
}

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    match call.name.as_str() {
        "bots waits" => list(call),
        "bots waits add" => add::add(call),
        _ => cancel(call),
    }
}

/// The waits on the record `bot`, over or not.
fn kept(bot: &Value) -> &[Value] {
    bot["waits"].as_array().map_or(&[], Vec::as_slice)
}

/// What the run history calls `wait`: its note, and its id so that no two are one.
fn rule_name(wait: &Value) -> String {
    let text = |key: &str| wait[key].as_str().unwrap_or_default();
    let note = crate::shared::text::untrusted::short(text("note"), NAME_CHARS).unwrap_or_default();
    format!("{note} (wait {})", text("id"))
}

/// The rule the scheduler runs `wait` by, never in the rules file.
fn rule(bot: &Value, wait: &Value) -> Value {
    json!({"name": rule_name(wait), "project": bot["project"].as_str().unwrap_or(GENERAL_PROJECT),
        "enabled": true, "when": "once", "run": "ask", "bot": bot["name"], "prompt": wait["note"],
        "guardrail": "allow"})
}

/// What a run of `wait` is started by: `value` is how the wait ended, and `previous` what it was for.
fn trigger(wait: &Value, value: &str) -> Value {
    let mut trigger = json!({"kind": "once", "at": crate::shared::state::now_iso(), "value": value,
        "previous": wait["for"]});
    for (key, of) in [
        ("session", "session"),
        ("pr", "pr"),
        ("prUrl", "url"),
        ("url", "url"),
    ] {
        if let Some(value) = wait.get(of) {
            trigger[key] = value.clone();
        }
    }
    trigger
}

fn ledger_file(call: &Call) -> PathBuf {
    crate::profile::context::path_of(call, "automationState").into()
}

fn ledger(call: &Call) -> Result<Map<String, Value>, Failure> {
    scheduler::ledger(&ledger_file(call))
}

/// The run `wait` started, when it is over or about to be.
fn run_of<'a>(ledger: &'a Map<String, Value>, wait: &Value) -> Option<&'a Value> {
    let name = rule_name(wait);
    let runs = ledger["runs"].as_array()?;
    runs.iter().find(|run| run["rule"]["name"] == name.as_str())
}

fn is_open(ledger: &Map<String, Value>, wait: &Value) -> bool {
    run_of(ledger, wait).is_none_or(|run| {
        matches!(
            run["status"].as_str(),
            Some("pending" | "queued" | "running")
        )
    })
}

/// What `wait` waits for, as a person reads it.
fn reason(wait: &Value) -> String {
    let on = format!("pull request #{}", wait["pr"]);
    match wait["for"].as_str().unwrap_or_default() {
        "checks" => format!("Waiting for the checks of {on}"),
        "review" => format!("Waiting for a review of {on}"),
        "comment" => format!("Waiting for a comment on {on}"),
        "closed" => format!("Waiting for {on} to merge or close"),
        _ => {
            let at = wait["at"].as_str().and_then(iso_ms).unwrap_or_default();
            format!("Waiting until {}", crate::shared::local_time::said(at))
        }
    }
}

/// `wait` as it is shown, with why its prompt is held once it is over.
fn shown(wait: &Value, run: Option<&Value>, tasks: &[Value]) -> Value {
    let mut row = wait.clone();
    if let Some(row) = row.as_object_mut() {
        row.shift_remove("since");
    }
    row["reason"] = json!(reason(wait));
    if let Some(item) = tasks.iter().find(|t| t["id"] == wait["item"]) {
        row["number"] = item["number"].clone();
    }
    if let Some(run) = run {
        row["ended"] = json!(wake::outcome(&run["trigger"]));
        if let Some(why) = run.get("reason") {
            row["held"] = why.clone();
        }
    }
    row
}

/// The open waits of `bot`, the next to end first.
pub(crate) fn rows(call: &Call, bot: &Value) -> Result<Vec<Value>, Failure> {
    if kept(bot).is_empty() {
        return Ok(Vec::new());
    }
    let ledger = ledger(call)?;
    let (tasks, _) = crate::tasks::commands::peek(&items::file(call))?;
    let open = kept(bot).iter().filter(|wait| is_open(&ledger, wait));
    let mut rows: Vec<Value> = open
        .map(|wait| shown(wait, run_of(&ledger, wait), &tasks))
        .collect();
    rows.sort_by_key(|row| {
        let ends = row["at"].as_str().or(row["expiresAt"].as_str());
        ends.unwrap_or_default().to_owned()
    });
    Ok(rows)
}

/// The open waits of every bot that an item waits with.
pub(crate) fn of_items(call: &Call) -> Result<Vec<Value>, Failure> {
    let mut all = Vec::new();
    for bot in store::list(call)? {
        if kept(&bot).iter().any(|wait| wait["item"].is_string()) {
            all.extend(rows(call, &bot)?);
        }
    }
    all.retain(|wait| wait["item"].is_string());
    Ok(all)
}

fn line(row: &Value) -> String {
    let text = |key: &str| row[key].as_str().unwrap_or_default();
    let mut line = format!("{}  {}", text("id"), text("reason"));
    if let Some(ends) = row["expiresAt"].as_str().and_then(iso_ms) {
        let ends = crate::shared::local_time::said(ends);
        line.push_str(&format!(" (expires {ends})"));
    }
    if row["number"].is_number() {
        line.push_str(&format!("  {}", items::label(row)));
    }
    line.push_str(&format!(
        "  {}",
        crate::shared::text::one_line::one_line(text("note"))
    ));
    if let Some(ended) = row["ended"].as_str() {
        line.push_str(&format!(
            "  (over: {ended}, {})",
            row["held"].as_str().unwrap_or("about to be sent")
        ));
    }
    line
}

fn list(call: &Call) -> Result<ExitCode, Failure> {
    let bot = store::get(call, call.arg("name"))?;
    let rows = rows(call, &bot)?;
    let lines: Vec<String> = rows.iter().map(line).collect();
    let text = match lines.is_empty() {
        true => "no waits".to_owned(),
        false => lines.join("\n"),
    };
    let data = json!({"bot": bot["name"], "waits": rows});
    Ok(say_data(call.json, &data, &text))
}

/// `mesa bots waits cancel`: the wait gone, and the run history says so.
fn cancel(call: &Call) -> Result<ExitCode, Failure> {
    let name = memory::named(call, Some(call.arg("name")))?;
    let bot = store::get(call, &name)?;
    let id = call.arg("wait");
    let unknown = || {
        let message = format!("{name} has no wait {id}; see mesa bots waits {name}");
        Failure::new("not_found", message)
    };
    let wait = kept(&bot).iter().find(|w| w["id"] == id);
    let wait = wait.ok_or_else(unknown)?;
    let by = match crate::profile::context::window_id() {
        Some(_) => "by the bot",
        None => "by the person",
    };
    let file = ledger_file(call);
    change(&file, |ledger| {
        if !is_open(ledger, wait) {
            return Err(unknown());
        }
        let at = crate::shared::state::now_iso();
        let ends = json!({"status": "cancelled", "endedAt": at, "reason": by});
        let name = rule_name(wait);
        let runs = ledger.get_mut("runs").and_then(Value::as_array_mut);
        let runs = runs.ok_or_else(|| scheduler::refusal(&file))?;
        let at = runs.iter().position(|r| r["rule"]["name"] == name.as_str());
        let run = match at {
            Some(at) if runs[at]["status"] == "running" => {
                let message = "the bot is being told now: it is too late to cancel this wait";
                return Err(Failure::usage(message));
            }
            Some(at) => &mut runs[at],
            None => {
                runs.push(json!({"id": ulid()?, "rule": rule(&bot, wait),
                    "trigger": trigger(wait, "cancelled"), "approved": false}));
                let last = runs.len() - 1;
                &mut runs[last]
            }
        };
        for (key, value) in ends.as_object().into_iter().flatten() {
            run[key] = value.clone();
        }
        Ok(())
    })?;
    forget(call, &bot, |w| w["id"] == id)?;
    let data = json!({"bot": name, "cancelled": id});
    Ok(say_data(
        call.json,
        &data,
        &format!("cancelled wait {id} of {name}"),
    ))
}

/// `change` made to the run ledger `file`, or why it could not be.
fn change(
    file: &Path,
    change: impl FnOnce(&mut Map<String, Value>) -> Result<(), Failure>,
) -> Result<(), Failure> {
    scheduler::update_runs(file, change).ok_or_else(|| scheduler::refusal(file))?
}

fn ulid() -> Result<String, Failure> {
    crate::receipts::write::ulid(crate::shared::state::now_ms())
        .ok_or_else(|| Failure::internal("the time does not read"))
}

/// Takes the waits that `gone` names off the record of `bot`.
fn forget(call: &Call, bot: &Value, gone: impl Fn(&Value) -> bool) -> Result<(), Failure> {
    store::edit(call, &bot["id"], |kept| {
        if let Some(waits) = kept.get_mut("waits").and_then(Value::as_array_mut) {
            waits.retain(|wait| !gone(wait));
            if waits.is_empty() {
                kept.shift_remove("waits");
            }
        }
    })
    .map(drop)
}
