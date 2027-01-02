//! sessions/start/resume.ts `resumeSession` with the continue actions' `resume` receipt: a
//! session's conversation reopened in its folder, in a new window, as a new record linked both
//! ways (`resumedFrom`, `resumedBy` and `endedAt` on the old one), with its background job,
//! review (drafts again, its deny rules), view and additional projects' worktrees.

pub mod command;
pub mod wake;

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::sessions::start::launch::{Ctx, GENERAL, Refusal};

/// A resume's new record, its receipt and its warning.
pub type Resumed = (Map<String, Value>, Value, Option<String>);

/// `resumeSession` of `old`, then its receipt and markEnded.
pub fn resume(
    call: &Call,
    ctx: &Ctx,
    old: &Map<String, Value>,
) -> Option<Result<Resumed, Refusal>> {
    let id = old.get("id")?.as_str()?.to_owned();
    let text = |k: &str| old.get(k).and_then(Value::as_str);
    let usage = |message: String| Some(Err(("usage", message)));
    let agent = text("agent")?.to_owned();
    if agent == "terminal" {
        return usage(format!(
            "session {id} is a plain terminal; open a new one instead"
        ));
    }
    if old.get("bot").is_none()
        && let Err(failure) = crate::bots::crew::workers::uses(call)
            .and_then(|()| crate::bots::crew::workers::place(call, old))
    {
        return Some(Err((failure.code, failure.message)));
    }
    let project = text("project")?.to_owned();
    if text("backgroundId").or(text("agentSessionId")).is_none()
        && !super::restart::unprompted(ctx, old)
    {
        let open = if project == GENERAL {
            "--general"
        } else {
            &project
        };
        let message = format!(
            "session {id} has no agent session id to resume; start a new one with mesa open {open}"
        );
        return Some(Err(("not_found", message)));
    };
    let sessions = Path::new(&ctx.sessions);
    let records = crate::sessions::record::store::readable(sessions)?;
    let already = |by: &str| format!("session {id} was already resumed as {by}; mesa resume {by}");
    let resumer = text("resumedBy").map(str::to_owned).or_else(|| {
        records
            .iter()
            .find(|r| r.get("resumedFrom").and_then(Value::as_str) == Some(&id))
            .and_then(|r| r.get("id")?.as_str().map(str::to_owned))
    });
    if let Some(by) = resumer {
        return usage(already(&by));
    }
    if let Some(why) = crate::sessions::start::open::probe(ctx, &agent) {
        return Some(Err((why.code, why.message)));
    }
    let dir = match crate::sessions::start::launch::project_dir(call, &project)? {
        Ok(dir) => dir,
        Err(refusal) => return Some(Err(refusal)),
    };
    let folder = match crate::sessions::start::launch::folder_of(old, dir.as_deref()) {
        Ok(folder) => folder,
        Err(refusal) => return Some(Err(refusal)),
    };
    if !Path::new(&folder).exists() {
        let message = format!(
            "session {id}'s folder {folder} is gone, and {agent} resumes its conversation only there"
        );
        return Some(Err(("not_found", message)));
    }
    let values: Vec<Value> = records.into_iter().map(Value::Object).collect();
    // A bot has any number of separate chats, and one of each of the others.
    let only = !old.contains_key("automation") && !old.contains_key("botChat");
    if let Some(bot) = text("bot").filter(|_| only) {
        let crew = crate::bots::crew::Crew::of(values.clone());
        let slack = old.get("slack").unwrap_or(&Value::Null);
        if let Some(now) = crew.chat(bot, slack).filter(|now| now["id"] != id.as_str()) {
            return usage(format!(
                "{bot} has one {}, and session {} is it now: stop it first",
                match slack.is_null() {
                    true => "Home",
                    false => "session for this Slack thread",
                },
                now["id"].as_str()?
            ));
        }
    }
    let holders = crate::sessions::record::holders::worktree_holders(&values);
    if let Some(taken) =
        crate::sessions::record::holders::taken_over(&Value::Object(old.clone()), &holders).first()
    {
        return usage(format!(
            "the worktree at {} is session {}'s now: two sessions never share one",
            taken["worktree"].as_str()?,
            taken["holder"].as_str()?
        ));
    }
    let left = match crate::sessions::window::tmux::found_window(call, &Value::Object(old.clone()))
    {
        Ok(left) => left,
        Err(failed) => return Some(Err((failed.code, failed.message))),
    };
    if let Some(pane) = &left {
        if pane["dead"] != true {
            return usage(format!(
                "session {id} is still running; mesa attach {id}, or mesa stop {id} first"
            ));
        }
        let target = (
            old["tmux"]["session"].as_str()?,
            old["tmux"]["window"].as_str()?,
        );
        if let Err(failed) =
            crate::sessions::window::tmux::on_window(&ctx.socket, target, "kill-window", &[])
            && failed.code != "not_found"
        {
            return Some(Err((failed.code, failed.message)));
        }
    }
    let skills = match &dir {
        Some(_) => Some(crate::skills::service::linker(call, &project)?),
        None => None,
    };
    let codex_untrusted = crate::sessions::start::open::codex_untrusted(ctx, &agent)?;
    let carried = crate::sessions::start::additional::carried(call, old)?;
    let deny = crate::bots::advisor::link::deny_again(call, &agent, old);
    let mut fields = Map::new();
    fields.insert("project".into(), json!(project));
    fields.insert("agent".into(), json!(agent));
    for key in ["mode", "model", "effort"] {
        if let Some(v) = text(key).filter(|v| !v.is_empty()) {
            fields.insert(key.into(), json!(v));
        }
    }
    if let Some(view) = resumed_view(old) {
        fields.insert("view".into(), json!(view));
    }
    // Still a review of the PR, but Post now was the yes for that run only: back to drafts.
    if let Some(Value::Object(review)) = old.get("review") {
        let mut review = review.clone();
        review.insert("mode".into(), json!("drafts"));
        fields.insert("review".into(), Value::Object(review));
    }
    for key in [
        "background",
        "backgroundId",
        "additional",
        "agentSessionId",
        "pinContext",
        "forkOf",
        "forkPoint",
        "forkCut",
        "goal",
        "apiAsk",
        "bot",
        "slack",
        "botChat",
        "botGroup",
        "botPass",
        "pull",
        "reads",
        "parent",
        "worktree",
        "cwd",
        "name",
        "agentName",
        "from",
    ] {
        if let Some(v) = old.get(key) {
            fields.insert(key.into(), v.clone());
        }
    }
    if let Some(run) = old.get("automation").filter(|_| old.contains_key("bot")) {
        fields.insert("automation".into(), run.clone());
    }
    for key in ["brief", "adopted", "keepAwake"] {
        if let Some(v) = old
            .get(key)
            .filter(|v| crate::shared::formats::js_json::truthy(v))
        {
            fields.insert(key.into(), v.clone());
        }
    }
    fields.extend(crate::bots::crew::workers::carried(call, old));
    if let Some(view) = crate::agents::command::needed_view(&fields) {
        fields.insert("view".into(), json!(view));
    }
    // The mode it was in, a bot's as its record says: that one goes when its bot is given another.
    let had = match old.get("permissionMode") {
        Some(_) => text("agentMode").map(str::to_owned),
        None => crate::sessions::host::mode_kept::mode_kept(call, old),
    };
    if let Some(mode) = had
        && fields.get("permissionMode") == old.get("permissionMode")
    {
        fields.insert("agentMode".into(), json!(mode));
    }
    super::restart::prepare(ctx, old, &mut fields, &folder);
    fields.insert("resumedFrom".into(), json!(id));
    let claimed = std::cell::RefCell::new(None::<String>);
    let prepare = |created: Map<String, Value>| {
        let new = created.get("id")?.as_str()?.to_owned();
        let mut free = false;
        crate::sessions::record::store::edit(sessions, &id, |current| {
            free = current.get("resumedBy").is_none();
            if free {
                current.insert("resumedBy".into(), json!(new));
            }
            free
        })?;
        // shortcut: a resume that lost the race to another is said as core's internal error, not alreadyResumed; rare enough to leave.
        free.then(|| *claimed.borrow_mut() = Some(new))?;
        Some(created)
    };
    let command = |r: &Map<String, Value>| super::restart::command(ctx, r, &folder, &deny);
    let start = crate::sessions::start::launch::Start {
        carried,
        additional: Vec::new(),
        worktree: None,
        project: dir.as_deref(),
        skills,
        codex_untrusted,
        command: &command,
        in_place: false,
    };
    let started = crate::sessions::start::launch::launch_prepared(ctx, fields, &start, &prepare)?;
    let (record, warning) = match started {
        Ok(done) => done,
        Err(refusal) => {
            if let Some(new) = claimed.borrow().as_deref() {
                crate::sessions::record::store::edit(sessions, &id, |current| {
                    let ours = current.get("resumedBy").and_then(Value::as_str) == Some(new);
                    if ours {
                        current.shift_remove("resumedBy");
                    }
                    ours
                });
            }
            return Some(Err(refusal));
        }
    };
    // The new session runs and holds the claim: ending the old one is best effort.
    let at = crate::shared::state::now_iso();
    let from = crate::sessions::record::store::edit(sessions, &id, |current| {
        ending(current, &at);
        true
    });
    let (from, warning) = match from {
        Some(from) => (from, warning),
        None => {
            let why = format!("session {id} not marked ended: could not write its record");
            (
                old.clone(),
                crate::sessions::start::launch::join_warnings(warning, Some(why)),
            )
        }
    };
    let new = record.get("id")?.as_str()?.to_owned();
    let mut outputs = Map::new();
    outputs.insert("window".into(), record["tmux"]["window"].clone());
    if let Some(a) = record.get("agentSessionId") {
        outputs.insert("agentSessionId".into(), a.clone());
    }
    outputs.insert("resumedFrom".into(), json!(id));
    let summary = format!(
        "Resumed session {id} as {new} on {}",
        crate::sessions::record::store::project_label(&project)
    );
    let inputs = |_: Option<&str>| {
        let mut inputs = Map::new();
        inputs.insert("id".into(), json!(id));
        inputs
    };
    let (receipt, unkept) = crate::sessions::start::receipt::guardrail_receipt(
        ctx,
        &record,
        None,
        record.get("agent").and_then(Value::as_str),
        None,
        &inputs,
        outputs,
        summary,
    )?;
    let mut warning = crate::sessions::start::launch::join_warnings(warning, unkept);
    // markEnded: the old session's receipt says how it ended, when this resume wrote one.
    if !receipt.is_null()
        && let Some(o) = crate::sessions::end::receipt::opening(call, &id)?
    {
        let (status, outputs) = crate::sessions::end::receipt::end_of(&from);
        let ended = from.get("endedAt").and_then(Value::as_str).unwrap_or(&at);
        if crate::sessions::end::receipt::update(&o, ended, status, None, outputs).is_none() {
            let why = format!("session {id}'s receipt not marked ended: it could not be written");
            warning = crate::sessions::start::launch::join_warnings(warning, Some(why));
        }
    }
    Some(Ok((record, receipt, warning)))
}

/// `resumedView`: `old`'s own view, except a Structured Claude conversation only the terminal can
/// continue (code_mode::terminal_only), which reopens in Terminal view.
pub(super) fn resumed_view(old: &Map<String, Value>) -> Option<&str> {
    let view = old.get("view").and_then(Value::as_str);
    let conversation = old.get("agentSessionId").and_then(Value::as_str);
    let (Some("structured"), Some("claude"), Some(conversation)) =
        (view, old.get("agent").and_then(Value::as_str), conversation)
    else {
        return view;
    };
    let file = crate::usage::readers::transcript("claude", conversation).flatten();
    (!file.is_some_and(|file| {
        crate::agents::claude::code_mode::terminal_only(
            &file,
            &crate::agents::claude::code_mode::installed(),
        )
    }))
    .then_some("structured")
}

/// record.ts `ending`: a final state keeps its time, else done now.
fn ending(r: &mut Map<String, Value>, at: &str) {
    let state = r["lastState"]["state"].as_str().unwrap_or_default();
    if matches!(state, "done" | "failed" | "stopped") {
        if r.get("endedAt").is_none() {
            let was = r["lastState"]["at"].clone();
            r.insert("endedAt".into(), was);
        }
        return;
    }
    if r.get("endedAt").is_none() {
        r.insert("endedAt".into(), json!(at));
    }
    r.insert(
        "lastState".into(),
        json!({"state": "done", "confidence": 1, "at": at, "source": "mesa"}),
    );
}
