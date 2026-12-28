//! The plan check: whether a session may change files yet, and the hook that refuses it until then.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agents::permission_modes::READ;
use crate::bots::advisor::link::{self, Link};
use crate::bots::advisor::{reads, store};
use crate::bots::crew::Crew;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};

/// The tools of Claude Code that change files or run a command.
const TOOLS: &str = "Edit|MultiEdit|Write|NotebookEdit|Bash|PowerShell|Monitor";

/// Why a session of a bot that only reads is refused.
const ONLY_READS: &str = "you only read: this could change something, and the person chose not to be asked. Do not try it another way. Read with the Read, Grep and Glob tools or one plain command, or say what you could not do";

/// How much of a session's events a file change reads for a new goal.
/// shortcut: one further back, with no file change tried since, is missed; keep the goal's time on
/// the record when that happens.
const EVENTS_BYTES: u64 = 4_000_000;

/// The hooks of a Claude Code session that may be held to a plan. A bot's session has them
/// whatever its link says, which the person can change while it runs.
pub(crate) fn hooks(record: &Map<String, Value>, me: &[String]) -> Option<Value> {
    let checks = record.get("advisor").map(|own| &own["checks"]);
    let plan = checks.and_then(Value::as_array);
    let plan = plan.is_some_and(|checks| checks.is_empty() || checks.contains(&json!("plan")));
    // Only a bot's session has one (bots/crew/workers.rs).
    let mode = record.get("permissionMode");
    if !plan && mode.is_none_or(|m| *m == crate::agents::permission_modes::SHARED) {
        return None;
    }
    // Whatever the person's own settings allow, a bot that only reads goes nowhere else.
    let matcher = match mode.is_some_and(|m| m == READ) {
        true => format!("{TOOLS}|WebFetch|WebSearch|mcp__.*"),
        false => TOOLS.to_owned(),
    };
    let command = format!(
        "{} hook plan-guard",
        crate::sessions::start::launch::words(me)
    );
    Some(
        json!({"PreToolUse": [{"matcher": matcher, "hooks": [{"type": "command", "command": command}]}]}),
    )
}

/// `id` and the sessions whose goal it carries on (a handoff, a resume).
fn lineage<'a>(crew: &'a Crew, id: &'a str) -> Vec<&'a str> {
    let mut all = vec![id];
    while let Some(from) = all.last().and_then(|id| crew.record(id)) {
        let from = from["handoffFrom"]
            .as_str()
            .or(from["resumedFrom"].as_str());
        match from.filter(|from| !all.contains(from)) {
            Some(from) => all.push(from),
            None => break,
        }
    }
    all
}

/// When session `id` last reported its goal done.
fn done_at(call: &Call, id: &str) -> Option<String> {
    let file = crate::profile::context::path_of(call, "reports");
    let state = crate::reports::ledger::read(Path::new(&file))?.ok()??;
    let last = &state["explicit"][id];
    (last["kind"] == "done").then(|| last["at"].as_str().unwrap_or_default().to_owned())
}

/// When the person last gave session `id` a new goal as it ran: `/goal`, or `/clear`, after which
/// what they ask is new. Other words may go on with the goal it has, so they end nothing.
fn goal_at(call: &Call, id: &str) -> Option<String> {
    let events = crate::profile::context::path_of(call, "events");
    let events = crate::hooks::events::read_tail(Path::new(&events), id, Some(EVENTS_BYTES))?;
    let new_goal = |e: &Map<String, Value>| {
        crate::hooks::events::parent(e)
            && match e["event"].as_str() {
                Some("UserPromptSubmit") => e.get("payload").is_some_and(|p| {
                    let prompt = p["prompt"].as_str().unwrap_or_default();
                    crate::tickets::start::goal_condition(prompt).is_some()
                }),
                Some("SessionStart") => e.get("payload").is_some_and(|p| p["source"] == "clear"),
                _ => false,
            }
    };
    let last = events.iter().rev().find(|e| new_goal(e))?;
    last["at"].as_str().map(str::to_owned)
}

/// How many plans in a row of session `id` were sent back, up to its newest.
pub(crate) fn sent_back(all: &[Value], id: &str) -> usize {
    let plans = all.iter().rev();
    let plans = plans.filter(|e| e["kind"] == store::PLAN && e["author"]["session"] == id);
    plans
        .take_while(|e| e["state"] == "change" && e.get("person").is_none())
        .count()
}

/// Why session `id` may change no file yet, and what to run; none when it may.
pub(crate) fn held(call: &Call, crew: &Crew, id: &str) -> Result<Option<String>, Failure> {
    let Some(link) = link::of_session(call, crew, id)?.filter(|link| link.holds("plan")) else {
        return Ok(None);
    };
    let all = store::list_all(call)?;
    let ids = lineage(crew, id);
    let last = all.iter().rev().find(|e| {
        e["kind"] == store::PLAN
            && e["author"]["session"]
                .as_str()
                .is_some_and(|s| ids.contains(&s))
    });
    // A go is for one goal, over once the session reports it done or is given another.
    let over = |e: &Value| {
        let given = e["at"].as_str().unwrap_or_default();
        [done_at(call, id), goal_at(call, id)]
            .iter()
            .flatten()
            .any(|at| at.as_str() > given)
    };
    let last = last.filter(|e| e["state"] != "go" || !over(e));
    if last.is_some_and(|e| e["state"] == "go") {
        return Ok(None);
    }
    Ok(Some(why(&link, last)))
}

fn why(link: &Link, last: Option<&Value>) -> String {
    let name = link.name();
    let send = "mesa advisor plan '<what you change, how, and how you check it>'";
    let Some(last) = last else {
        return format!(
            "no file changes yet: {name}, your advisor, has not seen your plan. Read what you need, then run {send} and end your turn"
        );
    };
    let id = last["id"].as_str().unwrap_or_default();
    match last["state"].as_str() {
        Some("waiting") => format!(
            "no file changes yet: your plan {id} waits for {name}. End your turn; the answer is your next prompt"
        ),
        Some("needs-you") => format!(
            "no file changes yet: your plan {id} waits for the person. End your turn; their answer is your next prompt"
        ),
        _ => {
            let what = last["correction"]["text"]
                .as_str()
                .or(last["reason"].as_str());
            format!(
                "no file changes yet: your plan {id} needs changes: {}. Send the changed plan with {send}",
                what.unwrap_or_default()
            )
        }
    }
}

/// Whether `path` is a scratch file: in a temporary folder and not in the session's own.
fn scratch(path: &str, cwd: &str) -> bool {
    // A file about to be made has no real path yet, so its folder says where it is.
    let real = |path: &Path| std::fs::canonicalize(path).ok();
    let Some(folder) = Path::new(path).parent().and_then(real) else {
        return false;
    };
    let is_link = std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink());
    let temp = [std::env::temp_dir(), PathBuf::from("/tmp")];
    let own = real(Path::new(cwd));
    !is_link
        && temp
            .iter()
            .filter_map(|t| real(t))
            .any(|t| folder.starts_with(t))
        && own.is_some_and(|own| !folder.starts_with(own))
}

/// Whether the connector tool `tool` of session `id` says it only reads, asked of its host; in
/// Terminal view it has none, so none does.
fn connector_reads(call: &Call, id: &str, tool: &str) -> bool {
    let hosts = crate::profile::context::path_of(call, "hosts");
    let socket = Path::new(&hosts).join(format!("{id}.sock"));
    let ask = json!({"type": "reads", "tool": tool}).to_string();
    crate::sessions::host::client::ask(&socket, &ask).is_some_and(|r| r["reads"] == true)
}

/// `mesa hook plan-guard`: exit 2, which Claude Code takes as a refusal, for a file change of a
/// session whose plan has no go or whose bot only reads, and for anything that cannot be read to tell.
pub(crate) fn guard(call: &Call, payload: &str) -> ExitCode {
    let allowed = || say_data(call.json, &json!({"allowed": true}), "");
    let Some(id) = crate::profile::context::window_id() else {
        return allowed();
    };
    let payload = crate::shared::formats::js_json::parse(payload)
        .flatten()
        .unwrap_or_default();
    let input = &payload["tool_input"];
    let command = input["command"].as_str();
    let crew = Crew::load(call);
    let record = crew.as_ref().ok().and_then(|crew| crew.record(&id));
    if record.is_some_and(|r| r["permissionMode"] == READ) {
        let tool = payload["tool_name"].as_str().unwrap_or_default();
        if tool.starts_with("mcp__") {
            if crate::bots::home::reads::names_secrets(input) || !connector_reads(call, &id, tool) {
                return usage_error(call.json, ONLY_READS);
            }
            // Its mode refuses what no rule names, so the hook itself says yes.
            let yes = json!({"hookSpecificOutput": {"hookEventName": "PreToolUse",
                "permissionDecision": "allow", "permissionDecisionReason": "it only reads"}});
            let said = crate::shared::formats::js_json::compact(&yes);
            return say_data(call.json, &json!({"allowed": true}), &said);
        }
        return match command.is_some_and(reads::only_unasked) {
            true => allowed(),
            false => usage_error(call.json, ONLY_READS),
        };
    }
    if command.is_some_and(reads::only) {
        return allowed();
    }
    let scratch_file = match command {
        Some(_) => false,
        None => {
            let path = input["file_path"]
                .as_str()
                .or(input["notebook_path"].as_str());
            // The session's own folder, wherever its shell has gone since.
            let own = std::env::var("CLAUDE_PROJECT_DIR").ok();
            let own = own.as_deref().or(payload["cwd"].as_str());
            path.is_some_and(|path| scratch(path, own.unwrap_or_default()))
        }
    };
    if scratch_file {
        return allowed();
    }
    let held = crew.and_then(|crew| held(call, &crew, &id));
    match held {
        Ok(None) => allowed(),
        Ok(Some(why)) => {
            // An advisor that went silent is noticed by the session that waits for it too.
            crate::bots::advisor::overdue::pass_on(call);
            usage_error(call.json, &why)
        }
        Err(failure) => usage_error(
            call.json,
            &format!(
                "no file changes: Mesa could not read whether your plan has a go ({})",
                failure.message
            ),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_session_that_may_be_held_gets_the_hook() {
        let me = ["mesa".to_owned()];
        let of = |record: Value| hooks(record.as_object().unwrap(), &me).is_some();
        assert!(!of(json!({"id": "a"})));
        assert!(!of(json!({"advisor": {"from": "session"}})));
        assert!(!of(
            json!({"advisor": {"id": "b", "checks": ["pull-request"]}})
        ));
        assert!(of(json!({"advisor": {"id": "b", "checks": ["plan"]}})));
        assert!(of(json!({"advisor": {"id": "b", "checks": []}})));
        assert!(of(json!({"permissionMode": "trust"})));
    }

    #[test]
    fn counts_the_plans_sent_back_in_a_row() {
        let plan =
            |state: &str| json!({"kind": "plan", "state": state, "author": {"session": "s"}});
        let all = [plan("change"), plan("go"), plan("change"), plan("change")];
        assert_eq!(sent_back(&all, "s"), 2);
        assert_eq!(sent_back(&all, "t"), 0);
    }
}
