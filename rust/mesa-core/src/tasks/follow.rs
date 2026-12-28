//! `mesa worker --follow <worker> "<task>"`: more work for a worker in whatever state it is in,
//! tracked as a new Task in its first task's graph (`follows`) that its next report settles. An idle
//! worker gets a guarded prompt, a sleeping one is woken first (input/send.rs), a working one gets it
//! queued (or its turn interrupted with --interrupt, Structured only), and an ended one is resumed
//! in its worktree (start/resume/mod.rs) and its successor gets it. Only the worker's parent or a person
//! (no Mesa window) gives one; a worker whose worktree or branch is gone is refused.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::formats::js_json::truthy;
use crate::shared::state::{Change, change_json, now_iso};
use crate::tasks::activity;
use crate::tasks::file::{next_file, settled_file};

pub fn answer(call: &Call, text: &str) -> Option<ExitCode> {
    Some(followed(call, text).unwrap_or_else(|failure| failure.answer(call.json)))
}

/// Removing a message is distinct from a successful hook handoff.
pub(crate) fn cancel(call: &Call, task: &Value, worker: &Value) -> Result<(), String> {
    let file = crate::profile::context::path_of(call, "tasks");
    super::commands::change(call, Path::new(&file), |mut tasks, gates| {
        if let Some(t) = tasks
            .iter_mut()
            .find(|t| t["id"] == *task && t["worker"] == *worker && t["state"] == "queued")
        {
            t["state"] = json!("cancelled");
        }
        Ok((tasks, gates, ()))
    })
    .map_err(|_| format!("message removed, but could not cancel task {task}"))
}

/// How the follow-up reaches worker `r`: the receipt's word.
fn delivery(r: &Value, interrupt: bool) -> &'static str {
    if truthy(&r["endedAt"]) {
        "resumed"
    } else if truthy(&r["sleeping"]) {
        "woke"
    } else if r["lastState"]["state"] == "working" {
        if interrupt && r["view"] == "structured" {
            "interrupted"
        } else {
            "queued"
        }
    } else {
        "typed"
    }
}

/// The text the worker gets: the follow-up, then the one line that asks for its report.
fn follow_text(text: &str, task: &str) -> String {
    format!(
        "{text}\n\n[mesa] This is follow-up task {task}: when it is done, run mesa report done (or failed) again."
    )
}

fn followed(call: &Call, text: &str) -> Result<ExitCode, Failure> {
    let id = call.values.value("follow").unwrap_or_default();
    let usage = |m: String| Failure::new("usage", m);
    if crate::shared::formats::schema::js_trim(text).is_empty() {
        return Err(usage("say what the follow-up is".into()));
    }
    let sessions = crate::profile::context::path_of(call, "sessions");
    let dir = Path::new(&sessions);
    let records: Vec<Value> = crate::sessions::record::store::readable(dir)
        .ok_or_else(|| crate::profile::fresh::unlisted(dir))?
        .into_iter()
        .map(Value::Object)
        .collect();
    let Some(worker) = records.iter().find(|r| r["id"] == id).cloned() else {
        return Err(Failure::new(
            "not_found",
            format!("no session {id}; see mesa sessions"),
        ));
    };
    let parent = crate::sessions::board::successors::parent_now(&records, id);
    let Some(parent) = parent.filter(|_| truthy(&worker["brief"])) else {
        return Err(usage(format!(
            "session {id} is no worker: start one with mesa worker"
        )));
    };
    // The parent, or a person: a caller outside any Mesa window.
    let profile = crate::profile::context::current(call);
    let (caller, in_window) = crate::sessions::record::store::caller(&profile, dir)
        .ok_or_else(|| Failure::internal("the record of this window's session does not read"))?;
    let caller = caller
        .as_ref()
        .and_then(|c| c.get("id"))
        .and_then(Value::as_str);
    if in_window && caller != Some(parent.as_str()) {
        let message = format!("only {parent}, its parent, or a person gives {id} a follow-up");
        return Err(usage(message));
    }
    // The tasks it worked on: the newest is the one this follows.
    let file = crate::profile::context::path_of(call, "tasks");
    let file = Path::new(&file);
    let (tasks, _) = crate::tasks::commands::peek(file)?;
    let first = tasks
        .iter()
        .rev()
        .find(|t| worker["task"].as_str().is_some_and(|w| t["id"] == w) || t["worker"] == id)
        .cloned();
    let again = |why: String| {
        let way = match &first {
            Some(t) => format!(
                "mesa tasks retry {} or a new task, then mesa worker <project> --task <id>",
                t["id"].as_str().unwrap_or_default()
            ),
            None => "mesa worker <project> --task <id>".to_owned(),
        };
        usage(format!("{why}; start a new worker instead: {way}"))
    };
    let (Some(path), Some(branch)) = (
        worker["worktree"]["path"].as_str(),
        worker["worktree"]["branch"].as_str(),
    ) else {
        return Err(again(format!("session {id} has no worktree of its own")));
    };
    if !Path::new(path).is_dir() {
        return Err(again(format!("session {id}'s worktree {path} is gone")));
    }
    let branch_ref = format!("refs/heads/{branch}");
    let kept =
        crate::git::command::command(path, &["rev-parse", "--verify", "--quiet", &branch_ref], 5)
            .is_ok_and(|ran| ran.ok);
    if !kept {
        return Err(again(format!(
            "session {id}'s branch {branch} was merged and removed"
        )));
    }
    if let Some(by) = worker["resumedBy"].as_str() {
        return Err(usage(format!(
            "session {id} was resumed as {by}; follow {by} up instead"
        )));
    }
    let interrupt = call.values.given("interrupt");
    let mut how = delivery(&worker, interrupt);
    let task_id = format!("t-{}", crate::tasks::create::short_id());
    let started_at = now_iso();
    let prompt = follow_text(text, &task_id);
    let mut to = id.to_owned();
    let mut warnings = Vec::new();
    if how == "resumed" {
        let config = crate::profile::config::opened(call)?;
        let ctx = crate::sessions::start::launch::Ctx::new(call, config)
            .ok_or_else(|| Failure::internal("cannot find mesa's own path or HOME"))?;
        let old = worker.as_object().cloned().unwrap_or_default();
        let (record, _, warning) = match crate::sessions::start::resume::resume(call, &ctx, &old) {
            Some(Ok(resumed)) => resumed,
            Some(Err((code, message))) => return Err(Failure::new(code, message)),
            None => return Err(Failure::internal(format!("could not resume session {id}"))),
        };
        to = record["id"].as_str().unwrap_or_default().to_owned();
        warnings.extend(warning);
        let events = crate::profile::context::path_of(call, "events");
        if !crate::sessions::start::resume::wake::agent_started(
            Path::new(&events),
            &to,
            &started_at,
        ) {
            warnings.push(format!(
                "session {to}'s agent took no input in 30 s; sent anyway"
            ));
        }
    } else if how == "interrupted"
        && let Err(why) = crate::sessions::ops::interrupt_host(call, id)
    {
        warnings.push(format!(
            "its turn was not interrupted ({why}), so the follow-up is queued"
        ));
        how = "queued";
    }
    let flags = crate::sessions::input::send::Flags {
        asks: true,
        follow: Some(&task_id),
        ..Default::default()
    };
    let done = match crate::sessions::input::send::sent_with(call, &to, &prompt, None, flags) {
        Some(Ok(done)) => done,
        Some(Err(crate::sessions::input::send::Refused::Failed(failure))) => return Err(failure),
        None => return Err(Failure::internal(format!("could not send to session {to}"))),
    };
    warnings.extend(done.warning);
    let waiting = done.result.contains_key("waiting");
    let state = if waiting {
        how = "queued";
        "queued"
    } else {
        "running"
    };
    let mut task = json!({"id": task_id, "spec": crate::shared::formats::schema::js_trim(text),
        "graph": first.as_ref().map_or(json!("default"), |t| t["graph"].clone()),
        "deps": [], "state": state, "coordinator": parent, "createdAt": started_at,
        "worker": to});
    if !waiting {
        task["startedAt"] = json!(started_at);
    }
    if let Some(t) = &first {
        task["follows"] = t["id"].clone();
    }
    let added = change_json::<(), Failure>(file, |current| {
        let (mut tasks, gates) = match settled_file(call, file, current) {
            Ok(read) => read,
            Err(failure) => return Change::Fail(failure),
        };
        let mut task = task.clone();
        // More work on a bot's item is an item of its own.
        if first.as_ref().is_some_and(activity::is_item) {
            let title = crate::agents::reading::turns::first_line_of(text);
            let title =
                crate::shared::text::untrusted::short(&title, crate::bots::items::TITLE_CHARS);
            activity::begin(&mut task, &tasks, &title.unwrap_or_default());
        }
        tasks.push(task);
        match crate::tasks::file::valid(Some(&next_file(tasks, gates))) {
            Some((tasks, gates)) => Change::Next(json!({"tasks": tasks, "gates": gates}), ()),
            None => Change::Fail(crate::profile::fresh::unread(file)),
        }
    });
    if !matches!(added, Some(Ok(()))) {
        warnings.push(format!(
            "the follow-up was {how}, but task {task_id} could not be written"
        ));
    }
    crate::sessions::record::store::edit(dir, &to, |r| {
        r.insert("task".into(), json!(task_id));
        true
    });
    let mut data = Map::new();
    data.insert("task".into(), json!(task_id));
    data.insert("worker".into(), json!(to));
    data.insert("delivery".into(), json!(how));
    let mut said = if waiting {
        format!("{task_id} queued for {to}")
    } else {
        format!("{task_id} running in {to} ({how})")
    };
    if !warnings.is_empty() {
        let w = warnings.join("; ");
        said.push_str(&format!("\nwarning: {w}"));
        data.insert("warning".into(), json!(w));
    }
    Ok(say_data(call.json, &Value::Object(data), &said))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_follow_up_reaches_a_worker_by_its_state() {
        let r = |state: &str, extra: Value| {
            let mut r = json!({"lastState": {"state": state}, "view": "terminal"});
            for (k, v) in extra.as_object().cloned().unwrap_or_default() {
                r[k] = v;
            }
            r
        };
        assert_eq!(delivery(&r("idle", json!({})), false), "typed");
        assert_eq!(
            delivery(&r("done", json!({"sleeping": {"at": "x"}})), false),
            "woke"
        );
        assert_eq!(
            delivery(&r("done", json!({"endedAt": "x"})), true),
            "resumed"
        );
        assert_eq!(delivery(&r("working", json!({})), false), "queued");
        assert_eq!(delivery(&r("working", json!({})), true), "queued");
        assert_eq!(
            delivery(&r("working", json!({"view": "structured"})), true),
            "interrupted"
        );
    }

    #[test]
    fn the_follow_up_asks_for_one_more_report() {
        let text = follow_text("Fix the flaky tide test", "t-a1b2");
        assert!(text.starts_with("Fix the flaky tide test\n\n"));
        assert_eq!(
            text.lines().last(),
            Some(
                "[mesa] This is follow-up task t-a1b2: when it is done, run mesa report done (or failed) again."
            )
        );
    }
}
