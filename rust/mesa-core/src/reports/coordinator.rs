//! `mesa reports deny|allow` (#1349, ADR-0003): a coordinator answers its own worker's
//! permission prompt for the person. A deny takes a reason, which the worker gets as its next
//! message so it goes another way; an allow needs `sessions.coordinatorAllows` on and no project
//! `coordinatorAllows: false`, and only what the guardrail allows. The person still sees the
//! prompt, and the first answer wins: a later one is stale.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};
use crate::sessions::answer::command::stale;

/// Why `caller` may not answer `worker`'s prompt: only the worker's parent now may.
fn caller_refusal(
    verb: &str,
    caller: Option<&str>,
    parent: Option<&str>,
    worker: &str,
) -> Option<String> {
    match parent {
        Some(parent) if caller == Some(parent) => None,
        Some(parent) => Some(format!(
            "only session {parent}, {worker}'s parent, may {verb} its prompt; a person answers it with mesa answer"
        )),
        None => Some(format!(
            "session {worker} has no parent to {verb} its prompt; a person answers it with mesa answer"
        )),
    }
}

/// Why an allow is refused: the setting off (a project's `coordinatorAllows: false` winning over
/// the profile's), or the guardrail's `block` or `ask` on what the prompt runs, whatever the setting.
fn allow_refusal(setting: bool, project: Option<bool>, verdict: &str) -> Option<String> {
    if verdict == "block" {
        return Some(
            "the guardrail blocks what this prompt runs; a coordinator never allows it".into(),
        );
    }
    if project == Some(false) {
        return Some(
            "this project's mesa.yaml sets coordinatorAllows: false; only a person allows its prompts".into(),
        );
    }
    if !setting {
        return Some(
            "sessions.coordinatorAllows is off; only a person allows a prompt (Settings > Sessions)".into(),
        );
    }
    (verdict == "ask").then(|| {
        "the guardrail asks a person about what this prompt runs; leave it for them".into()
    })
}

/// Why an answer to prompt `asked` comes too late: `prompt` (what `mesa prompt` reads now, null
/// for none) was answered or withdrawn, or is another one; the first answer wins.
fn stale_reason(prompt: &Value, worker: &str, asked: &str) -> Option<String> {
    if prompt["status"] != "pending" {
        return Some(format!(
            "session {worker} waits on no prompt {asked} now; it was answered or withdrawn"
        ));
    }
    (prompt["id"] != asked)
        .then(|| format!("session {worker} now waits on another prompt (see mesa prompt {worker})"))
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let allow = call.name == "reports allow";
    let verb = if allow { "allow" } else { "deny" };
    let worker = call.arg("worker");
    let reason = call.values.value("reason").unwrap_or_default();
    if crate::shared::formats::schema::js_trim(reason).is_empty() {
        return Some(usage_error(
            json,
            "--reason is empty: say why, or what to do instead",
        ));
    }
    if let Some(code) = crate::sessions::record::lookups::session(call, worker) {
        return Some(code);
    }
    let sessions = crate::profile::context::path(call, "sessions")?;
    let dir = Path::new(&sessions);
    let (caller, _) = crate::sessions::input::send::caller(call, dir)?;
    let caller = caller.as_ref().and_then(|c| c["id"].as_str());
    let records: Vec<Value> = crate::sessions::record::store::readable(dir)?
        .into_iter()
        .map(Value::Object)
        .collect();
    let parent = crate::sessions::board::successors::parent_now(&records, worker);
    if let Some(message) = caller_refusal(verb, caller, parent.as_deref(), worker) {
        return Some(usage_error(json, &message));
    }
    let caller = caller.unwrap_or_default().to_owned();
    // The prompt as it stands: one answered meanwhile, or another one, is stale.
    let asked = call.values.value("prompt").unwrap_or_default();
    let prompt = match crate::sessions::answer::pending::prompt(call, worker)? {
        Ok(p) => p,
        Err(_) => Value::Null,
    };
    if let Some(message) = stale_reason(&prompt, worker, asked) {
        return Some(stale(json, &message));
    }
    let tool = prompt["tool"].as_str().unwrap_or_default().to_owned();
    let summary = prompt["summary"].as_str().unwrap_or_default().to_owned();
    let record = records.iter().find(|r| r["id"] == worker)?;
    let mut by = Map::new();
    by.insert("by".into(), json!(caller));
    by.insert("reason".into(), json!(reason));
    by.insert("tool".into(), json!(tool));
    if allow {
        match allowed(call, record, &summary)? {
            Ok(guardrail) => by.insert("guardrail".into(), guardrail),
            Err(code) => return Some(code),
        };
    }
    let structured = record["view"] == "structured";
    // A Structured session's deny carries the reason to its agent; a pane's is typed after it.
    let text = (!allow && structured).then_some(reason);
    let (mut data, said) =
        match crate::sessions::answer::command::given(call, worker, Some(verb), text, Some(&by))? {
            Ok(given) => given,
            Err(code) => return Some(code),
        };
    let at = crate::shared::state::now_iso();
    crate::sessions::record::store::edit(dir, worker, |r| {
        let answered =
            json!({"answer": verb, "by": caller, "reason": reason, "tool": tool, "at": at});
        r.insert("coordinatorAnswer".into(), answered);
        true
    });
    let mut said = said;
    if allow {
        let title = format!("Allowed by coordinator: {reason}");
        if crate::notifications::inbox::notice(call, worker, &title, &format!("{tool}: {summary}"))
            .is_none()
        {
            said.push_str("\nwarning: the Inbox did not read, so it keeps no notice of this allow");
        }
    } else if !structured {
        send_denial(call, worker, &caller, reason, &tool, &mut data, &mut said)?;
    }
    Some(say_data(json, &data, &said))
}

/// Whether an allow of `record`'s prompt (what it runs: `summary`) may go through: the guardrail's
/// verdict for the receipt, or the refusal (`allow_refusal`) already said.
fn allowed(call: &Call, record: &Value, summary: &str) -> Option<Result<Value, ExitCode>> {
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(Err(code)),
    };
    let setting = config["sessions"]["coordinatorAllows"] == true;
    let project = record["project"].as_str().unwrap_or_default();
    let forbids = crate::projects::registry::project_named(call, project)
        .and_then(|p| p["coordinatorAllows"].as_bool());
    let scope = (project != crate::sessions::record::store::GENERAL_PROJECT).then_some(project);
    let check = crate::decisions::guardrail::check(call, summary, scope)?;
    if let Some(message) = allow_refusal(setting, forbids, &check.verdict) {
        return Some(Err(fail(call.json, "usage", &message)));
    }
    Some(Ok(check.value()))
}

/// A pane worker's deny: the reason typed after its dialog closed, as its next message; a send
/// that fails is a warning on `data` and `said`, since the deny itself went through.
fn send_denial(
    call: &Call,
    worker: &str,
    caller: &str,
    reason: &str,
    tool: &str,
    data: &mut Value,
    said: &mut String,
) -> Option<()> {
    // The pane's dialog closes on Escape; its input box takes the reason a moment later.
    std::thread::sleep(std::time::Duration::from_millis(500));
    let message = format!(
        "Denied by coordinator: {reason}\n[mesa] Your parent session {caller} turned down that {tool} permission prompt; go another way."
    );
    let flags = crate::sessions::input::send::Flags {
        no_from: true,
        answered: true,
        ..Default::default()
    };
    match crate::sessions::input::send::sent_with(call, worker, &message, None, flags)? {
        Ok(sent) => data["sent"] = Value::Object(sent.result),
        Err(crate::sessions::input::send::Refused::Failed(failure)) => {
            said.push_str(&format!(
                "\nwarning: denied, but the reason was not sent: {}",
                failure.message
            ));
            data["warning"] = json!(failure.message);
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_workers_parent_answers() {
        assert_eq!(
            caller_refusal("deny", Some("pa12rent"), Some("pa12rent"), "wo12rker"),
            None
        );
        let stranger =
            caller_refusal("deny", Some("st12rang"), Some("pa12rent"), "wo12rker").unwrap();
        assert!(stranger.starts_with("only session pa12rent, wo12rker's parent, may deny"));
        assert!(caller_refusal("allow", None, Some("pa12rent"), "wo12rker").is_some());
        assert!(caller_refusal("deny", Some("pa12rent"), None, "wo12rker").is_some());
    }

    #[test]
    fn a_prompt_answered_first_makes_the_coordinators_answer_stale() {
        let pending = json!({"status": "pending", "id": "0fbd07cf517e"});
        assert_eq!(stale_reason(&pending, "wo12rker", "0fbd07cf517e"), None);
        assert!(
            stale_reason(&Value::Null, "wo12rker", "0fbd07cf517e")
                .unwrap()
                .contains("answered or withdrawn")
        );
        assert!(
            stale_reason(&pending, "wo12rker", "88d0de518a5e")
                .unwrap()
                .contains("another prompt")
        );
    }

    #[test]
    fn an_allow_needs_the_setting_no_project_veto_and_the_guardrail() {
        assert_eq!(allow_refusal(true, None, "allow"), None);
        assert_eq!(allow_refusal(true, Some(true), "allow"), None);
        assert!(
            allow_refusal(false, None, "allow")
                .unwrap()
                .contains("sessions.coordinatorAllows is off")
        );
        assert!(
            allow_refusal(true, Some(false), "allow")
                .unwrap()
                .contains("coordinatorAllows: false")
        );
        assert!(allow_refusal(false, Some(true), "allow").is_some());
        assert!(
            allow_refusal(true, None, "block")
                .unwrap()
                .contains("guardrail blocks")
        );
        assert!(
            allow_refusal(true, None, "ask")
                .unwrap()
                .contains("leave it for them")
        );
    }
}
