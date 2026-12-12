//! The refusals a Skill run gives before it starts (sessions/run/start.ts `startRun`): `mesa run`'s
//! timeout, the session it is about and its project, then for any run (`git pr-text`'s too) a skill the project does not see or
//! enable (`requireSkill`) and its agent (`launchAgent`). Past them the run starts: the original's.

use std::path::Path;
use std::process::ExitCode;

use serde_json::Value;

use crate::dispatch::Call;
use crate::output::usage_error;

/// Mesa's own pipeline skills (`PIPELINE_SKILLS` in skills/library.ts).
const PIPELINE: [&str; 4] = ["import-notes", "vault-capture", "git-text", "cloud-logs"];

/// `mesa run` on `--project`; a run about a session, or one in a Mesa window, is the original's.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    // The CLI's wholeNumber, before core.
    if let Some(refused) = crate::lookups::whole_flag(call, "timeout") {
        return Some(refused);
    }
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    // wholeNumber passed it, so it is digits: only 0 is under a second.
    if let Some(seconds) = call.values.value("timeout")
        && crate::schema::js_trim(seconds).parse::<u64>().ok()? == 0
    {
        let message = "the timeout is whole seconds, 1 or more, not 0";
        return Some(usage_error(json, message));
    }
    // startRun: the session a run is about must be one here; past that its project is read.
    if let Some(session) = call.values.value("session") {
        return crate::lookups::session(call, session);
    }
    let Some(project) = call.values.value("project") else {
        let message =
            "pass --project <name>, or --session <id> to run it on that session's project";
        return Some(usage_error(json, message));
    };
    // A General run has rules of its own; a window's session is the run's parent.
    if project == "__mesa_general__" || crate::profile::window_id().is_some() {
        return None;
    }
    if let Err(code) = crate::projects::registered(call, project)? {
        return Some(code);
    }
    refusal(
        call,
        &config,
        project,
        call.one("skill")?,
        call.values.value("agent"),
    )
}

/// `launchProject` (its mesa.yaml must be there: else it is written back, the original's), then
/// `requireSkill` over the skills a run of `skill` sees, then `launchAgent`: the refusal, or
/// `None` for the original.
pub fn refusal(
    call: &Call,
    config: &Value,
    project: &str,
    skill: &str,
    asked: Option<&str>,
) -> Option<ExitCode> {
    let json = call.json;
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let dir = registry.iter().find(|e| e["name"] == project)?["path"].as_str()?;
    let file = crate::projects::project(dir)?;
    let library = library(skill)?;
    let own = own_entry(dir, skill)?;
    let pipeline = PIPELINE.contains(&skill);
    // skills.list(project, skill): the profile's, agent-guidelines while guidelines are on, the
    // mesa.yaml's, and a pipeline skill for its own run.
    let named = |list: &Value| {
        list.as_array()
            .is_some_and(|l| l.iter().any(|s| s == skill))
    };
    let guidelines = skill == "agent-guidelines" && config["sessions"]["guidelines"] == true;
    let enabled = named(&config["skills"]) || guidelines || named(&file["skills"]) || pipeline;
    let refused = if !library && !own {
        format!(
            "no skill {skill} in the library or in {project}'s own skills; see mesa skills list {project}"
        )
    } else if pipeline && own {
        format!(
            "{project} has a skill entry of its own named {skill}, so the run would not load Mesa's; rename or remove its .claude/skills/{skill} or .agents/skills/{skill}"
        )
    } else if library && !enabled {
        format!(
            "skill {skill} is not enabled for {project}: add it to the profile's skills (mesa config set skills) or to its mesa.yaml skills"
        )
    } else {
        let agent = asked
            .or_else(|| file["agent"].as_str())
            .or_else(|| config["defaultAgent"].as_str())?;
        return crate::start::agent_refusal(json, agent);
    };
    Some(usage_error(json, &refused))
}

/// Whether Mesa's library (the repo's `skills/`, which the original reads) has `skill`; `None`
/// when the library is not there or a folder in it is not a skill (readLibrary's refusal).
fn library(skill: &str) -> Option<bool> {
    let dir = Path::new(crate::original::ROOT).join("skills");
    let mut found = false;
    for entry in std::fs::read_dir(dir).ok()? {
        let entry = entry.ok()?;
        if !entry.file_type().ok()?.is_dir() {
            continue;
        }
        if !entry.path().join("SKILL.md").is_file() {
            return None;
        }
        found |= entry.file_name() == skill;
    }
    Some(found)
}

/// Whether the project's own skill folders (`.claude/skills`, `.agents/skills`) hold an entry
/// `skill` that is not a link: a link may be Mesa's (listSkills leaves those out), so it is the
/// original's to judge, as is a folder that is not one.
fn own_entry(dir: &str, skill: &str) -> Option<bool> {
    let mut own = false;
    for folder in [".claude/skills", ".agents/skills"] {
        let folder = Path::new(dir).join(folder);
        let Ok(meta) = std::fs::metadata(&folder) else {
            continue;
        };
        if !meta.is_dir() {
            return None;
        }
        match std::fs::symlink_metadata(folder.join(skill)) {
            Err(_) => {}
            Ok(m) if m.file_type().is_symlink() => return None,
            Ok(_) => own = true,
        }
    }
    Some(own)
}
