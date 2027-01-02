//! `mesa fork` (sessions/start/fork.ts `forkSession`, the service's `fork`, the CLI's
//! commands/fork.ts): a new session on a native conversation forked from a session's, in its folder
//! or worktrees on `--branch`, the source left as it is.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agents::claude_rules;
use crate::agents::command as agents;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::start::launch::{Ctx, GENERAL};
use crate::shared::process::shell_word;

pub fn answer(call: &Call, config: Value) -> Option<ExitCode> {
    let id = call.arg("session");
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Some(code);
    }
    Some(forked(call, config, id, None).unwrap_or_else(|f| f.answer(call.json)))
}

/// A launch helper that could not settle what it read (a record, a file or git that does not
/// answer as core expects).
fn unsure(what: &str) -> Failure {
    Failure::internal(format!("mesa fork could not read {what}"))
}

/// A refusal as core's error.
fn refused((code, message): crate::sessions::start::launch::Refusal) -> Failure {
    Failure::new(code, message)
}

/// `headBase`: where a fork's new branch in `repo` starts: `folder`'s HEAD, the source's
/// checkout there, or none when `repo` has the branch already, which is reused as it is.
fn head_base(repo: &str, folder: &str, branch: &str) -> Result<Option<String>, Failure> {
    let reference = format!("refs/heads/{branch}");
    let exists = crate::git::command::git(repo, &["show-ref", "--verify", "--quiet", &reference])
        .ok_or_else(|| unsure(&format!("git in {repo}")))?;
    if exists.ok().is_some() {
        return Ok(None);
    }
    let head = crate::shared::process::run("git", &["-C", folder, "rev-parse", "HEAD"], 5)
        .ok_or_else(|| unsure(&format!("git in {folder}")))?;
    if !head.ok {
        let detail = head.detail().unwrap_or_default();
        let message = format!("cannot fork from {folder}: {detail}");
        return Err(Failure::new("usage", message));
    }
    Ok(Some(head.stdout.trim().to_owned()))
}

/// `forkSession` and the CLI's answer.
pub(crate) fn forked(
    call: &Call,
    config: Value,
    id: &str,
    point: Option<(&str, &str, &str)>,
) -> Result<ExitCode, Failure> {
    let json = call.json;
    let branch = call.values.value("branch");
    let base = call.values.value("base");
    let ctx = Ctx::new(call, config).ok_or_else(|| unsure("the profile"))?;
    let source = match crate::sessions::start::open::find(&ctx, id) {
        Some(Some(source)) => source,
        Some(None) => return Err(Failure::new("not_found", format!("no session {id}"))),
        None => {
            let dir = std::path::PathBuf::from(&ctx.sessions);
            return Err(crate::cli::commands::unreadable(&dir, id));
        }
    };
    crate::bots::crew::workers::uses(call)?;
    crate::bots::crew::workers::place(call, &source)?;
    let text = |k: &str| source.get(k).and_then(Value::as_str);
    // RecordSchema gives every record an agent and a project.
    let agent = text("agent").unwrap_or_default().to_owned();
    if text("kind") != Some("interactive")
        || source.get("background").is_some_and(|b| b == true)
        || agent == "terminal"
        || !agents::supports(&agent, "fork")
    {
        let message = format!("session {id} has no qualified native fork");
        return Err(Failure::new("usage", message));
    }
    // Its host forks the conversation, and it opens as the Chat it was.
    let needed = crate::agents::command::needed_view(&source);
    let structured =
        needed.or(crate::sessions::start::resume::resumed_view(&source)) == Some("structured");
    if agent == "antigravity" && !structured {
        let message = format!(
            "Antigravity forks a conversation only in Structured view: mesa sessions view {id} structured first"
        );
        return Err(Failure::new("usage", message));
    }
    let Some(native) = text("agentSessionId").map(str::to_owned) else {
        let message = format!("session {id} has no native conversation ID to fork");
        return Err(Failure::new("not_found", message));
    };
    if let Some((_, _, conversation)) = point
        && (!structured || !matches!(agent.as_str(), "claude" | "codex") || conversation != native)
    {
        return Err(Failure::usage("This conversation cannot fork at that turn"));
    }
    // Codex writes a thread down at its first message.
    if agent == "codex"
        && structured
        && crate::usage::readers::transcript("codex", &native).is_some_and(|file| file.is_none())
    {
        let message = format!(
            "session {id}'s Codex conversation has no message yet, so there is nothing to fork; start another with mesa open"
        );
        return Err(Failure::new("usage", message));
    }
    let others: Vec<Value> = source
        .get("additional")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if source.get("additional").is_some() && branch.is_none() {
        let message = format!(
            "session {id} works in several projects: pass --branch so its fork gets worktrees of its own"
        );
        return Err(Failure::new("usage", message));
    }
    if base.is_some() && branch.is_none() {
        return Err(Failure::new("usage", "--base needs --branch"));
    }
    let project = text("project").unwrap_or(GENERAL).to_owned();
    if branch.is_some() && project == GENERAL {
        let message = "General sessions cannot use a worktree";
        return Err(Failure::new("usage", message));
    }
    let dir = crate::sessions::start::launch::project_dir(call, &project)
        .ok_or_else(|| unsure(&format!("project {project}")))?
        .map_err(refused)?;
    let folder =
        crate::sessions::start::launch::folder_of(&source, dir.as_deref()).map_err(refused)?;
    if !Path::new(&folder).exists() {
        let message = format!("session {id}'s folder {folder} is gone");
        return Err(Failure::new("not_found", message));
    }
    if let Some(why) = crate::sessions::start::open::probe(&ctx, &agent) {
        return Err(why);
    }
    let mode = text("mode").map(str::to_owned);
    // A fork of a review keeps its guard; it drafts, as a resume does (carriedReview).
    let review = source
        .get("review")
        .filter(|r| crate::shared::formats::js_json::truthy(r))
        .map(|r| {
            let mut review = r.clone();
            review["mode"] = json!("drafts");
            review
        });
    // startOf: --base, else the source checkout's HEAD, unless the project has the branch.
    let start_of = |repo: &str, from: &str| -> Result<Option<String>, Failure> {
        match (branch, base) {
            (Some(branch), None) => head_base(repo, from, branch),
            _ => Ok(base.map(str::to_owned)),
        }
    };
    let start = match &dir {
        Some(repo) => start_of(repo, &folder)?,
        None => base.map(str::to_owned),
    };
    let worktree = match branch {
        Some(branch) => Some(
            crate::worktrees::create::planned(
                call,
                &ctx.config,
                &project,
                branch,
                start.as_deref(),
            )
            .ok_or_else(|| unsure(&format!("project {project}'s worktree")))??,
        ),
        None => None,
    };
    // additionalProjects: every other project checked before any git write, then each worktree
    // on the branch from that project's source worktree HEAD.
    let mut additional = Vec::new();
    if let (Some(branch), false) = (branch, others.is_empty()) {
        let names: Vec<&str> = others
            .iter()
            .map(|a| a["project"].as_str().unwrap_or_default())
            .collect();
        if let Err(code) = crate::sessions::start::additional::check(call, &project, &names)
            .ok_or_else(|| unsure("the additional projects"))?
        {
            return Ok(code);
        }
        for (other, name) in others.iter().zip(&names) {
            let (repo, _) = match crate::sessions::start::open::project(call, name)
                .ok_or_else(|| unsure(&format!("project {name}")))?
            {
                Ok(found) => found,
                Err(code) => return Ok(code),
            };
            let from = other["worktree"]["path"].as_str().unwrap_or_default();
            let base = start_of(&repo, from)?;
            let planned =
                crate::worktrees::create::planned(call, &ctx.config, name, branch, base.as_deref())
                    .ok_or_else(|| unsure(&format!("project {name}'s worktree")))??;
            let skills = crate::skills::service::linker(call, name)
                .ok_or_else(|| unsure(&format!("project {name}'s skills")))?;
            additional.push(crate::sessions::start::additional::Extra {
                project: (*name).to_owned(),
                planned,
                skills: Some(skills),
            });
        }
    }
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
            json!(crate::sessions::start::open::without_brief(goal)),
        );
    }
    if crate::sessions::record::privacy::private(std::path::Path::new(&ctx.sessions), &source) {
        fields.insert("pinContext".into(), json!("private"));
    }
    fields.insert("parent".into(), json!(id));
    if branch.is_none() {
        fields.insert("cwd".into(), json!(folder));
    }
    if let Some(review) = review {
        fields.insert("review".into(), review);
    }
    fields.extend(crate::bots::crew::workers::carried(call, &source));
    if structured {
        fields.insert("view".into(), json!("structured"));
        fields.insert("forkOf".into(), json!(native));
        if let Some((at, cut, _)) = point {
            fields.insert("forkPoint".into(), json!(at));
            fields.insert("forkCut".into(), json!(cut));
        }
        if agent == "claude" {
            let own = crate::shared::state::uuid().ok_or_else(|| unsure("a random id"))?;
            fields.insert("agentSessionId".into(), json!(own));
        }
        // What a new process is told again, as a resume tells it.
        for key in ["model", "effort"] {
            if let Some(v) = text(key).filter(|v| !v.is_empty()) {
                fields.insert(key.into(), json!(v));
            }
        }
        // A bot's or a share's is its permissionMode.
        if agent != "codex"
            && !source.contains_key("permissionMode")
            && let Some(mode) = crate::sessions::host::mode_kept::mode_kept(call, &source)
        {
            fields.insert("agentMode".into(), json!(mode));
        }
    }
    let permission = fields
        .get("permissionMode")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let launch = agents::Launch {
        defaults: &crate::agents::permission_modes::session_defaults(
            &ctx.config["agents"],
            permission.as_deref(),
        ),
        model: None,
        effort: None,
        reads: None,
    };
    let command = |r: &Map<String, Value>| -> Option<String> {
        let dirs = crate::sessions::start::additional::dirs(r);
        let flags: String = agents::launch_flags(&agent, &launch, mode.as_deref(), &dirs)
            .iter()
            .map(|f| format!(" {}", agents::plain_word(f)))
            .collect();
        // agents.ts addDirArgs, each a shell word after a space.
        let add_dirs: String = dirs
            .iter()
            .flat_map(|d| match agent.as_str() {
                "codex" => vec!["--add-dir".to_owned(), d.clone()],
                _ => vec![format!("--add-dir={d}")],
            })
            .map(|a| format!(" {}", shell_word(&a)))
            .collect();
        Some(if agent == "claude" {
            let plan = if mode.is_some() {
                " --permission-mode plan"
            } else {
                ""
            };
            // claudeDeny: a review's deny rules (reviewDeny).
            let deny = crate::bots::advisor::link::deny_again(call, &agent, r);
            let deny = agents::claude_deny(&launch, &deny);
            // A share's fork asks before it writes to the vault, as the session it forks does, and
            // one of a bot that only reads has nobody to ask.
            let shared = launch.defaults["mode"] == crate::agents::permission_modes::SHARED;
            let allow = shell_word(&match shared || claude_rules::only_reads(&launch) {
                true => claude_rules::claude_allow(&launch),
                false => claude_rules::claude_mesa_allow(),
            });
            format!(
                "claude --resume {} --fork-session{plan}{flags}{deny} {allow}{add_dirs}",
                shell_word(&native)
            )
        } else {
            let at = crate::sessions::start::launch::folder_of(r, dir.as_deref()).ok()?;
            format!(
                "codex --no-daemon{}{flags} fork {} -C {}{add_dirs}",
                crate::agents::codex::terminal_identity(),
                shell_word(&native),
                shell_word(&at)
            )
        })
    };
    let skills = match &dir {
        Some(_) => Some(
            crate::skills::service::linker(call, &project)
                .ok_or_else(|| unsure(&format!("project {project}'s skills")))?,
        ),
        None => None,
    };
    let start = crate::sessions::start::launch::Start {
        carried: Vec::new(),
        additional,
        worktree,
        project: dir.as_deref(),
        skills,
        codex_untrusted: crate::sessions::start::open::codex_untrusted(&ctx, &agent)
            .ok_or_else(|| unsure("Codex's hooks"))?,
        command: &command,
        in_place: false,
    };
    let (record, warning) = crate::sessions::start::launch::launch(&ctx, fields, &start)
        .ok_or_else(|| unsure("the new session's start"))?
        .map_err(refused)?;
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
    let new = record["id"].as_str().unwrap_or_default().to_owned();
    let summary = format!("Forked session {id} as {new}");
    let (receipt, unkept) = crate::sessions::start::receipt::guardrail_receipt(
        &ctx,
        &record,
        None,
        record["agent"].as_str(),
        None,
        &inputs,
        outputs,
        summary,
    )
    .unwrap_or((
        Value::Null,
        Some("no receipt: the receipt could not be written".into()),
    ));
    let warning = crate::sessions::start::launch::join_warnings(warning, unkept);
    let mut data = record;
    data.insert("receipt".into(), receipt);
    let text = match &warning {
        Some(w) => {
            data.insert("warning".into(), json!(w));
            format!("{new}\nwarning: {w}")
        }
        None => new,
    };
    Ok(crate::cli::output::say_data(
        json,
        &Value::Object(data),
        &text,
    ))
}
