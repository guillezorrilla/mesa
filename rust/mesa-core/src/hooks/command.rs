//! `mesa hook`: what an agent's hooks run, Claude Code's on every tool use (commands/hook.ts over
//! sessions/end/end-signals.ts `hookEvent` and `tmuxEvent`, sessions/signals/hook-events.ts
//! `recordHookEvent`, and logs/ask-guard.ts). Every case is settled before its event is written:
//! one that cannot be (a record, config or log that does not read) fails before anything is
//! written, so the event is written once or not at all.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail, say_data};
use crate::hooks::ask_guard::*;
use crate::hooks::plan::*;

/// A session record, as a value: a field it lacks reads as null.
pub(crate) type Record = Value;

pub fn run(call: &Call, out: impl std::io::Write) -> ExitCode {
    // When the hook fired: an event's `at` (processStartedAt).
    let fired = crate::serve::served::started_iso().unwrap_or_else(crate::shared::state::now_iso);
    let failed = |what: &str| {
        let message = format!("mesa {}: {what} could not be recorded", call.name);
        fail(call.json, "internal", &message)
    };
    if call.name == "hook tmux" {
        return crate::sessions::end::pane_died::answer(call)
            .unwrap_or_else(|| failed("the pane's exit"));
    }
    // A terminal on stdin pipes nothing: a payload that is not JSON still marks the hook fired.
    let input = crate::cli::piped::read_stdin().unwrap_or_default();
    let text = String::from_utf8_lossy(&input);
    match call.name.as_str() {
        "hook ask-guard" => ask_guard(call, &text).unwrap_or_else(|| failed("the event")),
        "hook plan-guard" => crate::bots::advisor::plan::guard(call, &text),
        _ => agent_hook(call, &text, &fired, out).unwrap_or_else(|f| f.answer(call.json)),
    }
}

/// What the hook prints: whether it recorded an event, and the words its agent gets.
fn said(call: &Call, event: Option<&str>, instruction: &str) -> ExitCode {
    let data = json!({"recorded": event.is_some(), "event": event});
    if call.arg("agent") == "antigravity" {
        return say_data(
            call.json,
            &data,
            &crate::hooks::antigravity::reply(instruction),
        );
    }
    say_data(call.json, &data, instruction)
}

/// The profile's config as `configIfAny` reads it: `Some(None)` with none, `None` when unsure.
pub(crate) fn config_if_any(call: &Call) -> Option<Option<Value>> {
    crate::profile::config::load(Path::new(&crate::profile::context::path_of(call, "config")))
}

/// `mesa hook <agent>`: `hookEvent`, the event logged and what follows from it.
fn agent_hook(
    call: &Call,
    input: &str,
    fired: &str,
    mut out: impl std::io::Write,
) -> Result<ExitCode, Failure> {
    let unrecorded = || {
        Failure::internal(format!(
            "mesa {}: the event could not be recorded",
            call.name
        ))
    };
    let agent = call.arg("agent");
    let shaped;
    let input = if agent == "antigravity" {
        let Some(event) = crate::hooks::antigravity::as_claude(input) else {
            return Ok(said(call, None, ""));
        };
        shaped = event.to_string();
        &shaped
    } else {
        input
    };
    if crate::agents::command::binary(agent).is_none() {
        let message = format!("no hooks for agent {agent}");
        return Err(Failure::new("agent_unavailable", message));
    }
    let Some(mut id) = crate::profile::context::window_id()
        .filter(|id| crate::profile::context::is_session_id(id))
    else {
        return Ok(said(call, None, ""));
    };
    // A payload that is not JSON still marks that the hook fired.
    let payload = match crate::shared::formats::js_json::parse_lossy(input) {
        Some(v @ (Value::Object(_) | Value::Array(_))) => v,
        _ => Value::Object(Map::new()),
    };
    let agent_session = payload["session_id"].as_str().map(str::to_owned);
    let mut event = payload["hook_event_name"]
        .as_str()
        .unwrap_or("unknown")
        .to_owned();
    let dir = crate::profile::context::path_of(call, "sessions");
    let dir = Path::new(&dir);
    // findRecord: one that does not read is none to core, which then fails on it later.
    let mut record = match crate::sessions::record::store::find(dir, &id) {
        Some(Ok(found)) => found.map(Value::Object),
        _ => return Err(crate::cli::commands::unreadable(dir, &id)),
    };
    if agent == "claude"
        && call.values.given("continues")
        && matches!(event.as_str(), "PersonTake" | "PersonGiven")
    {
        return Ok(super::person::answer(
            call,
            dir,
            record.as_ref(),
            &payload,
            out,
        ));
    }
    if agent == "claude"
        && call.values.given("continues")
        && matches!(event.as_str(), "FileChanged" | "SessionStart")
    {
        return Ok(super::rewake::deliver(
            call,
            dir,
            &id,
            record.as_ref(),
            &payload,
            out,
        ));
    }
    let setup = (event == "SetupFailed" || event == "SetupDone")
        && record.as_ref().is_some_and(|r| r["agent"] == "terminal");
    if record.as_ref().is_some_and(|r| r["agent"] != agent) && !setup {
        return Ok(said(call, None, ""));
    }
    // agentSessionHolder over store.list(), which a record that does not read fails.
    let holder = |eligible: &dyn Fn(&Record) -> bool| -> Result<Option<Record>, Failure> {
        let records = crate::sessions::record::store::listed(dir)?;
        let asid = agent_session.as_deref();
        Ok(records
            .into_iter()
            .map(Value::Object)
            .rfind(|r| r["agentSessionId"].as_str() == asid && eligible(r)))
    };
    let live = |r: &Record, a: &str| r["agent"] == a && r.get("endedAt").is_none();
    let ended = record.as_ref().is_some_and(|r| r.get("endedAt").is_some());
    if agent == "claude"
        && ended
        && agent_session.is_some()
        && let Some(found) = holder(&|r| live(r, "claude"))?
    {
        id = found["id"].as_str().unwrap_or_default().to_owned();
        record = Some(found);
    }
    if agent == "antigravity" {
        // Its first event is of the conversation it opened with, not one a /clear made since.
        let own = record.as_ref().filter(|r| live(r, agent)).is_some_and(|r| {
            r["agentSessionId"].is_string()
                || !crate::hooks::antigravity::stranger(
                    call,
                    &id,
                    agent_session.as_deref().unwrap_or_default(),
                )
        });
        if !own {
            return Ok(said(call, None, ""));
        }
    }
    let mut identity = None;
    if agent == "codex" {
        let Some(current) = record.take().filter(|r| live(r, "codex")) else {
            return Ok(said(call, None, ""));
        };
        let Some(asid) = agent_session.as_deref() else {
            return Ok(said(call, None, ""));
        };
        let held = current["agentSessionId"].as_str().filter(|s| !s.is_empty());
        let chosen = match holder(&|r| live(r, "codex"))? {
            Some(matching) => matching,
            None if held.is_some() || !["SessionStart", "SessionEnd"].contains(&event.as_str()) => {
                if event != "SessionStart" || held.is_none() || held == Some(asid) {
                    return Ok(said(call, None, ""));
                }
                identity = Some(if payload["source"] == "clear" {
                    "SessionIdentityChanged"
                } else {
                    "SessionIdentityAmbiguous"
                });
                current
            }
            None => current,
        };
        id = chosen["id"].as_str().unwrap_or_default().to_owned();
        record = Some(chosen);
    }
    // secretsOrRefuse: a config that does not read refuses the event.
    let config_file = crate::profile::context::path_of(call, "config");
    let secrets = if Path::new(&config_file).exists() {
        match crate::profile::config::loaded(call) {
            Ok(config) => crate::profile::config::secrets(&config),
            Err(code) => return Ok(code),
        }
    } else {
        Vec::new()
    };
    if let Some(name) = identity {
        event = name.to_owned();
    }
    let home = crate::profile::context::home();
    let mut line = Map::new();
    line.insert("at".into(), json!(fired));
    line.insert("agent".into(), json!(agent));
    line.insert("event".into(), json!(event));
    line.insert("mesaSessionId".into(), json!(id));
    if let Some(asid) = &agent_session {
        line.insert("agentSessionId".into(), json!(asid));
    }
    line.insert(
        "payload".into(),
        crate::shared::text::redact::payload(&payload, &home, &secrets, Some(200)),
    );
    if agent == "codex"
        && event == "PermissionRequest"
        && crate::agents::reading::codex_rollout::file(&payload)
            .is_some_and(|f| crate::agents::reading::codex_rollout::reviews_itself(&f))
    {
        line.insert("selfReviewed".into(), json!(true));
    }
    // Read here, as the payload kept is cut: child news waits for the person's answer.
    if event == "Stop"
        && payload["last_assistant_message"]
            .as_str()
            .is_some_and(crate::hooks::due::asks_person)
    {
        line.insert("asksPerson".into(), json!(true));
    }
    let held = record
        .as_ref()
        .and_then(|r| r["agentSessionId"].as_str())
        .filter(|s| !s.is_empty());
    let cleared = agent == "claude" && event == "SessionStart" && payload["source"] == "clear";
    let moved = held.is_some() && agent_session.as_deref() != held;
    if agent_session.is_some() && moved && !cleared && identity.is_none() {
        // Another conversation in this session's window: Claude Code restarted as a new one, or one
        // its agent started. The record stays, but neither goes without what a share is.
        let shared = record
            .as_ref()
            .filter(|_| event == "SessionStart")
            .and_then(|r| crate::sessions::share::opening::files::told(call, r.as_object()?));
        return Ok(said(call, None, &shared.unwrap_or_default()));
    }
    // The record follows its agent session id: its first, or the one a /clear moved it to.
    let follows = record.is_some()
        && agent_session.is_some()
        && agent_session.as_deref() != record.as_ref().and_then(|r| r["agentSessionId"].as_str())
        && identity.is_none()
        && (agent != "codex" || event == "SessionStart");
    let mut after = record.clone();
    if follows && let Some(Value::Object(r)) = after.as_mut() {
        r.insert("agentSessionId".into(), json!(agent_session));
    }
    let plan = plan(call, agent, &line, &after, dir, input, &home).ok_or_else(unrecorded)?;
    // Written now.
    let events = crate::profile::context::path_of(call, "events");
    let append =
        |line: &Map<String, Value>| crate::hooks::events::append(Path::new(&events), &id, line);
    // Antigravity calls again within a turn. It is a delivery opportunity, not another prompt.
    if event != "PreInvocation" {
        append(&line)?;
    }
    if follows {
        let asid = json!(agent_session);
        if let Err(code) = changed(call, dir, &id, vec![("agentSessionId", Some(asid))]) {
            return Ok(code);
        }
    }
    if !plan.readings.is_empty()
        && let Err(code) = changed(call, dir, &id, plan.readings)
    {
        return Ok(code);
    }
    if (event == "Stop" || event == "StopFailure")
        && crate::hooks::events::parent(&line)
        && let Some(chat) = after.as_ref()
    {
        if chat.get("botGroup").is_some() {
            crate::bots::groups::turns::ended(call, chat, &line, &payload);
        }
        if chat.get("botPass").is_some() {
            crate::bots::passes::turns::ended(call, chat, &line, &payload);
        }
    }
    let mut reports = plan.reports;
    if let Some((turned, again)) = &plan.capture
        && let Some(config) = config_if_any(call)
        && let Some(found) = &config
    {
        crate::vault::capture::start::start(call, found, dir, turned);
        if *again {
            reports = crate::hooks::plan::turn_reports(call, &config, dir, turned).flatten();
        }
    }
    if let Some((ctx, due)) = plan.queue {
        crate::sessions::start::queue::start::start(call, &ctx, due);
    }
    let advice = plan.advise.and_then(|(asking, prompt, speaking)| {
        crate::decisions::advice::advise(call, asking.as_object()?, prompt.as_deref(), speaking)
    });
    let mut instruction = plan.instruction;
    if plan.pins
        && let Some(worker) = after.as_ref()
    {
        let refresh = worker["pinRefresh"] == true;
        if let Some(pins) = crate::tasks::pins::delivery(
            call,
            worker,
            refresh || payload["source"] == "compact",
            config_if_any(call).flatten().as_ref(),
        ) {
            if !instruction.is_empty() {
                instruction.push_str("\n\n");
            }
            instruction.push_str(&pins);
        }
    }
    let prefix = [instruction.as_str(), advice.as_deref().unwrap_or_default()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    let continued = || {
        // The payload as an object: one that is not continues with its event name alone.
        let mut payload = match &payload {
            Value::Object(_) => payload.clone(),
            _ => json!({}),
        };
        payload["hook_event_name"] = json!(STOP_CONTINUED);
        let mut next = line.clone();
        next.insert("at".into(), json!(crate::shared::state::now_iso()));
        next.insert("event".into(), json!(STOP_CONTINUED));
        next.insert(
            "payload".into(),
            crate::shared::text::redact::payload(&payload, &home, &secrets, Some(200)),
        );
        let _ = append(&next);
    };
    if plan.messages {
        use crate::sessions::input::queue;
        let output = std::cell::Cell::new(None);
        let as_user = agent == "antigravity";
        let mut write = |words: &str, person: bool| {
            // A Stop can only go on with a system message, and the words come before the next model call.
            let next = as_user && person && event == "Stop";
            let answer = if next {
                hook_answer(agent, &event, &prefix, PERSON_NEXT)
            } else if as_user && person {
                fits(&prefix, words).then(|| crate::hooks::antigravity::persons(&prefix, words))
            } else {
                hook_answer(agent, &event, &prefix, words)
            };
            let Some(answer) = answer else {
                return false;
            };
            let ok = writeln!(out, "{answer}").and_then(|_| out.flush()).is_ok();
            output.set(Some(ok));
            ok && !next
        };
        if let Some(turn) = reports.filter(|_| !plan.person) {
            use crate::sessions::input::handoff::Outcome;
            crate::reports::delivery::handoff(
                call,
                dir,
                &turn,
                &format!("{event} hook"),
                |text, _| {
                    if write(text, false) {
                        Outcome::Accepted
                    } else {
                        Outcome::Retry
                    }
                },
            );
        }
        if output.get().is_none() {
            let used = if prefix.is_empty() {
                0
            } else {
                prefix.encode_utf16().count() + 2
            };
            queue::deliver(
                call,
                &id,
                queue::CONTEXT_CHARS.saturating_sub(used),
                if plan.person {
                    queue::Whose::Own
                } else {
                    queue::Whose::Settled
                },
                as_user,
                write,
            );
        }
        if let Some(ok) = output.get() {
            if ok && event == "Stop" {
                continued();
            }
            return Ok(if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            });
        }
    }
    if let Some((turned, reply)) = plan.done.as_ref()
        && let Some(reason) = crate::decisions::advice::check_done(
            call,
            turned.as_object().ok_or_else(unrecorded)?,
            reply,
        )
    {
        continued();
        let answer = crate::shared::formats::js_json::compact(&continuation(agent, &reason));
        return Ok(said(call, Some(&event), &answer));
    }
    if advice.is_some() {
        let data = json!({"recorded": true, "event": event, "advised": true});
        return Ok(say_data(call.json, &data, &context(agent, &event, &prefix)));
    }
    if event == "UserPromptSubmit" && agent == "codex" && !instruction.is_empty() {
        return Ok(said(
            call,
            Some(&event),
            &context(agent, &event, &instruction),
        ));
    }
    Ok(said(call, Some(&event), &instruction))
}

/// Why an Antigravity turn goes on when the person's words wait for it.
const PERSON_NEXT: &str = "The person sent a message. It follows.";

/// Account for the complete context, including prompt advice and start instructions.
fn fits(prefix: &str, words: &str) -> bool {
    let between = if prefix.is_empty() { 0 } else { 2 };
    prefix.encode_utf16().count() + between + words.encode_utf16().count()
        <= crate::sessions::input::queue::CONTEXT_CHARS
}

fn hook_answer(agent: &str, event: &str, prefix: &str, words: &str) -> Option<String> {
    if !fits(prefix, words) {
        return None;
    }
    let words = if prefix.is_empty() {
        words.to_owned()
    } else {
        format!("{prefix}\n\n{words}")
    };
    Some(if event == "Stop" {
        crate::shared::formats::js_json::compact(&continuation(agent, &words))
    } else {
        context(agent, event, &words)
    })
}

fn context(agent: &str, event: &str, words: &str) -> String {
    if agent == "antigravity" {
        return crate::hooks::antigravity::context(words);
    }
    let output =
        json!({"hookSpecificOutput": {"hookEventName": event, "additionalContext": words}});
    crate::shared::formats::js_json::compact(&output)
}

/// The `Stop` answer that has `agent` go on with `words`: Claude Code shows a `block` as "Stop hook
/// reported a problem" and `additionalContext` as what the hook says; Codex takes only a `block`.
fn continuation(agent: &str, words: &str) -> Value {
    match agent {
        "claude" => {
            json!({"hookSpecificOutput": {"hookEventName": "Stop", "additionalContext": words}})
        }
        "antigravity" => json!({"decision": "continue", "reason": words}),
        _ => json!({"decision": "block", "reason": words}),
    }
}

/// agents/hooks.ts `STOP_CONTINUED`.
const STOP_CONTINUED: &str = "StopContinued";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advice_and_message_share_the_context_limit() {
        let answer = |text: &str| hook_answer("claude", "UserPromptSubmit", "advice", text);
        assert!(answer(&"x".repeat(9992)).is_some());
        assert!(answer(&"x".repeat(9993)).is_none());
    }

    #[test]
    fn only_codex_is_continued_with_a_block() {
        let claude = continuation("claude", "Run the check.");
        assert_eq!(
            claude,
            json!({"hookSpecificOutput": {"hookEventName": "Stop", "additionalContext": "Run the check."}})
        );
        assert_eq!(
            continuation("codex", "Run the check."),
            json!({"decision": "block", "reason": "Run the check."})
        );
    }
}
