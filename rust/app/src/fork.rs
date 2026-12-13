//! `mesa fork` (sessions/start/fork.ts `forkSession`, the service's `fork`, the CLI's
//! commands/fork.ts): a new session on a native conversation forked from a session's, in its folder
//! or a worktree on `--branch`, the source left as it is. A source across several projects with a
//! branch, and a review's fork (its guard and draft), go to the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agent_command as agents;
use crate::dispatch::Call;
use crate::launch::{Ctx, GENERAL};
use crate::output::{fail, usage_error};
use crate::process::shell_word;

pub fn answer(call: &Call, config: Value) -> Option<ExitCode> {
    let json = call.json;
    let id = call.one("session")?;
    if let Some(code) = crate::lookups::session(call, id) {
        return Some(code);
    }
    let branch = call.values.value("branch");
    let base = call.values.value("base");
    let ctx = Ctx::new(call, config)?;
    let source = crate::open_session::find(&ctx, id)??;
    let text = |k: &str| source.get(k).and_then(Value::as_str);
    let agent = text("agent")?.to_owned();
    let refuse = |code: &str, message: &str| Some(fail(json, code, message));
    if text("kind") != Some("interactive")
        || source.get("background").is_some_and(|b| b == true)
        || agent == "terminal"
        || !agents::supports(&agent, "fork")
    {
        return refuse(
            "usage",
            &format!("session {id} has no qualified native fork"),
        );
    }
    let Some(native) = text("agentSessionId").map(str::to_owned) else {
        let message = format!("session {id} has no native conversation ID to fork");
        return refuse("not_found", &message);
    };
    let additional = source.get("additional").is_some();
    if additional && branch.is_none() {
        let message = format!(
            "session {id} works in several projects: pass --branch so its fork gets worktrees of its own"
        );
        return refuse("usage", &message);
    }
    if base.is_some() && branch.is_none() {
        return Some(usage_error(json, "--base needs --branch"));
    }
    let project = text("project")?.to_owned();
    if branch.is_some() && project == GENERAL {
        return Some(usage_error(json, "General sessions cannot use a worktree"));
    }
    let dir = if project == GENERAL {
        None
    } else {
        let registry =
            crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
        let Some(entry) = registry.iter().find(|e| e["name"] == project.as_str()) else {
            let message = format!("no project named {project}; see mesa projects");
            return refuse("not_found", &message);
        };
        Some(entry["path"].as_str()?.to_owned())
    };
    let folder = match crate::launch::folder_of(&source, dir.as_deref()) {
        Ok(folder) => folder,
        Err((code, message)) => return refuse(code, &message),
    };
    if !Path::new(&folder).exists() {
        return refuse(
            "not_found",
            &format!("session {id}'s folder {folder} is gone"),
        );
    }
    if let Some(why) = crate::open_session::probe(&agent) {
        return refuse("agent_unavailable", &why);
    }
    // carriedReview keeps a review's guard and drafts it; several projects' worktrees: the original's.
    if source.get("review").is_some() || additional {
        return None;
    }
    let mode = text("mode").map(str::to_owned);
    // headBase: the source checkout's HEAD, unless the project has the branch, reused as it is.
    let start = match (branch, base, &dir) {
        (Some(branch), None, Some(repo)) => {
            let reference = format!("refs/heads/{branch}");
            let exists =
                crate::git::git(repo, &["show-ref", "--verify", "--quiet", &reference])?.ok();
            if exists.is_some() {
                None
            } else {
                let head = crate::process::run("git", &["-C", &folder, "rev-parse", "HEAD"], 5)?;
                if !head.ok {
                    let message = format!("cannot fork from {folder}: {}", head.detail()?);
                    return Some(usage_error(json, &message));
                }
                Some(head.stdout.trim().to_owned())
            }
        }
        _ => base.map(str::to_owned),
    };
    let worktree = match branch {
        Some(branch) => {
            match crate::worktree_create::plan(
                call,
                &ctx.config,
                &project,
                branch,
                start.as_deref(),
            )? {
                Ok(planned) => Some(planned),
                Err((code, message)) => return refuse(code, &message),
            }
        }
        None => None,
    };
    let mut fields = Map::new();
    if project != GENERAL {
        fields.insert("project".into(), json!(project));
    }
    fields.insert("agent".into(), json!(agent));
    if let Some(m) = &mode {
        fields.insert("mode".into(), json!(m));
    }
    if let Some(goal) = text("goal") {
        fields.insert(
            "goal".into(),
            json!(crate::open_session::without_brief(goal)),
        );
    }
    fields.insert("parent".into(), json!(id));
    if branch.is_none() {
        fields.insert("cwd".into(), json!(folder));
    }
    let launch = agents::Launch {
        defaults: &ctx.config["agents"],
        model: None,
        effort: None,
    };
    let command = |r: &Map<String, Value>| -> Option<String> {
        let flags: String = agents::launch_flags(&agent, &launch, mode.as_deref(), &[])
            .iter()
            .map(|f| format!(" {}", agents::plain_word(f)))
            .collect();
        Some(if agent == "claude" {
            let plan = if mode.is_some() {
                " --permission-mode plan"
            } else {
                ""
            };
            let allow = shell_word(&agents::claude_mesa_allow());
            format!(
                "claude --resume {} --fork-session{plan}{flags} {allow}",
                shell_word(&native)
            )
        } else {
            let at = crate::launch::folder_of(r, dir.as_deref()).ok()?;
            format!(
                "codex -c mesa.embedded=true{flags} fork {} -C {}",
                shell_word(&native),
                shell_word(&at)
            )
        })
    };
    let skills = match &dir {
        Some(_) => Some(crate::skills::linker(call, &project)?),
        None => None,
    };
    let start = crate::launch::Start {
        worktree,
        project: dir.as_deref(),
        skills,
        codex_untrusted: crate::open_session::codex_untrusted(&ctx, &agent)?,
        command: &command,
    };
    let (record, warning) = match crate::launch::launch(&ctx, fields, &start)? {
        Ok(done) => done,
        Err((code, message)) => return refuse(code, &message),
    };
    let inputs = |_: Option<&str>| {
        let mut inputs = Map::new();
        inputs.insert("id".into(), json!(id));
        if let Some(b) = branch {
            inputs.insert("branch".into(), json!(b));
        }
        if let Some(b) = base {
            inputs.insert("base".into(), json!(b));
        }
        inputs
    };
    let mut outputs = Map::new();
    outputs.insert("window".into(), record["tmux"]["window"].clone());
    outputs.insert("parent".into(), json!(id));
    let new = record["id"].as_str()?.to_owned();
    let summary = format!("Forked session {id} as {new}");
    let (receipt, unkept) =
        crate::open_session::guardrail_receipt(&ctx, &record, None, &inputs, outputs, summary)?;
    let warning = crate::launch::join_warnings(warning, unkept);
    let mut data = record;
    data.insert("receipt".into(), receipt);
    let text = match &warning {
        Some(w) => {
            data.insert("warning".into(), json!(w));
            format!("{new}\nwarning: {w}")
        }
        None => new,
    };
    Some(crate::output::say_data(json, &Value::Object(data), &text))
}
