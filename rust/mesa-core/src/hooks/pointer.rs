//! sessions/native/instructions.ts `mesaPointer`: the lines a session's start gives its agent.

use serde_json::{Value, json};

use crate::hooks::command::Record;
use crate::sessions::record::store::GENERAL_PROJECT;

const POINTER_LIMIT: usize = 1000;
pub(crate) const GUIDELINES_LINE: &str = "Guidelines: before live tests, config writes outside the repo, or asking the person for access or a decision, read the agent-guidelines skill.";
pub(crate) const DECISIONS_LINE: &str = "Decisions: mesa decisions evaluate --json, the request on stdin (the mesa skill), gives advice only. Before presenting options with a recommendation, ask next-step and show its probabilities beside it and in mesa vault save decision; preference questions are the person's. Before claiming a task done, ask evidence. Prompts may carry Mesa advice; weigh it, it never acts.";

/// end-signals.ts `cwdOf`: where a session's agent runs, from its record, else the registry.
pub(crate) fn cwd_of(
    call: &crate::cli::dispatch::Call,
    started: &Record,
) -> Option<Option<String>> {
    let folder = started["cwd"]
        .as_str()
        .or_else(|| started["worktree"]["path"].as_str());
    if let Some(cwd) = folder {
        return Some(Some(cwd.to_owned()));
    }
    let registry = crate::profile::context::path_of(call, "registry");
    Some(
        crate::projects::registry::registry(std::path::Path::new(&registry))?
            .iter()
            .find(|e| e["name"] == started["project"])
            .and_then(|e| e["path"].as_str().map(str::to_owned)),
    )
}

/// `mesaPointer(started, profile, cwd, pointerLines(started))` under the profile's config.
pub(crate) fn started_pointer(
    call: &crate::cli::dispatch::Call,
    started: &Record,
    cwd: &str,
    config: &Option<Value>,
) -> Option<String> {
    let model = config
        .as_ref()
        .and_then(|c| c["decisions"]["model"].as_str())
        .unwrap_or("none");
    // decisionsReach: the decision command is configured while a model is and the person has not
    // turned it off, which a session's decisions file says; a file that does not read is no line.
    let decisions = model != "none" && started["agent"] != "terminal" && {
        let file = crate::profile::context::path_of(call, "decisions");
        let file = std::path::Path::new(&file).join(format!("{}.json", started["id"].as_str()?));
        match std::fs::read(&file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
            Err(_) => false,
            Ok(bytes) => serde_json::from_slice::<Value>(&bytes)
                .ok()
                .and_then(|d| {
                    d.as_object()
                        .map(|d| d.get("off") != Some(&Value::Bool(true)))
                })
                .unwrap_or(false),
        }
    };
    let guidelines = config
        .as_ref()
        .is_some_and(|c| c["sessions"]["guidelines"] == true);
    let profile = crate::profile::context::current(call);
    let mut said = pointer(started, &profile, cwd, decisions, guidelines);
    let id = started["id"].as_str()?;
    if let Some(told) = started
        .as_object()
        .and_then(|r| crate::sessions::share::opening::files::told(call, r))
    {
        said.push('\n');
        said.push_str(&told);
    }
    let link = crate::bots::crew::Crew::load(call)
        .and_then(|crew| crate::bots::advisor::link::of_session(call, &crew, id));
    if let Ok(Some(link)) = link {
        said.push('\n');
        said.push_str(&crate::bots::advisor::link::brief(
            &link,
            started["agent"].as_str()?,
        ));
    }
    Some(said)
}

/// sessions/native/instructions.ts `mesaPointer`: the session, how to reach Mesa and the vault,
/// then its capability lines.
pub fn pointer(r: &Record, profile: &str, cwd: &str, decisions: bool, guidelines: bool) -> String {
    let id = r["id"].as_str().unwrap_or_default();
    let project = r["project"].as_str().unwrap_or_default();
    let general = project == GENERAL_PROJECT;
    let prefix = crate::agents::command::skill_prefix(r["agent"].as_str().unwrap_or_default());
    let skills = if general {
        "mesa skills list --json".to_owned()
    } else {
        format!("mesa skills list {project} --json")
    };
    let vault = if general {
        "mesa vault context --general --json".to_owned()
    } else {
        format!("mesa vault context {project} --json")
    };
    let setup = r["setupSession"]
        .as_str()
        .map(|s| format!("; setup in session {s}"))
        .unwrap_or_default();
    let mut lines = vec![
        format!(
            "Mesa session {id}{setup}; profile {profile}; project {project}; cwd {}.",
            crate::shared::formats::js_json::compact(&json!(cwd))
        ),
        match r["goal"].as_str().filter(|g| !g.is_empty()) {
            Some(_) => format!(
                "Your saved goal is in the startup prompt; keep it. Record: mesa show {id} --json."
            ),
            None => format!("Record: mesa show {id} --json."),
        },
        format!(
            "Help: mesa help --agent (an index), mesa help --agent <command> (one). Skills: {skills}, invoked here as {prefix}skill-name."
        ),
        reach(r).to_owned(),
        "Guardrails check sent prompts; never bypass a block without the user.".to_owned(),
        format!(
            "Vault (the mesa-vault skill): when past work bears on it, {vault}; mesa vault search <words> --json, read <path>, goals. After a design decision or a correction: search, then mesa vault save decision; save summary, save note only for lasting knowledge."
        ),
    ];
    if let Some(additional) = r["additional"].as_array() {
        let used = lines.join("\n").len();
        lines.insert(1, also_in(additional, used));
    }
    // Project names take priority. The skills also carry this guidance.
    const DELEGATION: &str =
        "When delegating, choose a supported model within user and project constraints.";
    if lines.iter().map(|line| line.len() + 1).sum::<usize>() + DELEGATION.len() < POINTER_LIMIT {
        lines.push(DELEGATION.to_owned());
    }
    if r["agent"] == "antigravity" {
        lines.push(crate::agents::permission_modes::ANTIGRAVITY_SANDBOX_NOTE.to_owned());
    }
    if guidelines {
        lines.push(GUIDELINES_LINE.to_owned());
    }
    if decisions {
        lines.push(DECISIONS_LINE.to_owned());
    }
    lines.join("\n")
}

/// How to reach other sessions. Only a session that is no child is told to coordinate workers.
fn reach(r: &Record) -> &'static str {
    let child = r.get("parent").is_some() && r.get("handoffFrom").is_none();
    if child || r.get("brief").is_some_and(|b| b == true) {
        "Message: mesa sessions --json, send; check state before sending. Only a human answers permission or question prompts."
    } else {
        "Several parts: coordinate workers, first read references/orchestration.md in the mesa skill. Message: mesa sessions --json, send. Only a human answers prompts."
    }
}

/// `alsoIn`: as many additional projects as fit under the pointer's 1,000 bytes, then `and N more`.
pub(crate) fn also_in(additional: &[Value], used: usize) -> String {
    let names: Vec<&str> = additional
        .iter()
        .filter_map(|a| a["project"].as_str())
        .collect();
    let line = |shown: &[&str]| {
        let more = names.len() - shown.len();
        let mut all: Vec<String> = shown.iter().map(|s| (*s).to_owned()).collect();
        if more > 0 {
            all.push(format!("and {more} more"));
        }
        format!("Also in projects {}.", all.join(", "))
    };
    let mut shown = names.as_slice();
    while !shown.is_empty() && used + 1 + line(shown).len() >= POINTER_LIMIT {
        shown = &shown[..shown.len() - 1];
    }
    line(shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worker_is_not_told_to_coordinate() {
        let says = |r: Value| reach(&r).contains("coordinate workers");
        assert!(says(json!({"id": "a1b2c3d4"})));
        assert!(says(json!({"parent": "p", "handoffFrom": "p"})));
        assert!(!says(json!({"parent": "p"})));
        assert!(!says(
            json!({"parent": "p", "handoffFrom": "p", "brief": true})
        ));
    }
}
