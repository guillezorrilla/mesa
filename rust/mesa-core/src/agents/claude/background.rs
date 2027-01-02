//! Claude's native background mode (agents/claude/background.ts): a session's agent started as a
//! Claude background job, its window attached to it, and the job stopped when the start fails.

use serde_json::{Map, Value, json};

use crate::agents::command::{self as agents, Launch};
use crate::sessions::start::launch::{Ctx, Refusal};

const TIMEOUT_S: u64 = 20;

/// `claudeBackgroundAttach`: the window's command for a job.
pub fn attach(id: &str) -> String {
    format!("exec claude attach {id}")
}

/// `startClaudeBackground` for `record` in `cwd`: the job's short id, or core's refusal; `None` for
/// a run this port cannot say (core would name execFile's own message).
pub fn start(
    ctx: &Ctx,
    record: &Map<String, Value>,
    cwd: &str,
    project: Option<&str>,
) -> Option<Result<String, Refusal>> {
    let text = |k: &str| record.get(k).and_then(Value::as_str);
    let mode = text("mode");
    let launch = Launch {
        defaults: &crate::agents::permission_modes::session_defaults(
            &ctx.config["agents"],
            text("permissionMode"),
        ),
        model: text("model"),
        effort: text("effort"),
        reads: None,
    };
    let mut binding = json!({"env": {"MESA_SESSION_ID": text("id")?, "MESA_PROFILE": ctx.profile}});
    if let Some(hooks) = crate::bots::advisor::plan::hooks(record, &ctx.me) {
        binding["hooks"] = hooks;
    }
    let folders: Vec<&str> = [Some(cwd), project].into_iter().flatten().collect();
    match crate::agents::apps::denied("claude", &folders, record.get("appsOff"), false) {
        Ok(denied) => {
            if let Some(apps) = denied.claude {
                binding["deniedMcpServers"] = apps;
            }
        }
        Err(refused) => return Some(Err((refused.code, refused.message))),
    }
    let mut args = vec!["--bg".to_owned()];
    if let Some(m) = mode {
        args.extend(["--permission-mode".to_owned(), m.to_owned()]);
    }
    args.extend(agents::launch_flags("claude", &launch, mode, &[]));
    args.push(format!(
        "--settings={}",
        crate::shared::formats::js_json::compact(&binding)
    ));
    args.push(crate::agents::claude_rules::claude_allow(&launch));
    for a in record
        .get("additional")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        args.push(format!("--add-dir={}", a["worktree"]["path"].as_str()?));
    }
    if let Some(goal) = text("goal").filter(|g| !g.is_empty()) {
        args.push(goal.to_owned());
    }
    // No window variables: the supervisor this claude starts keeps its environment for every later
    // job; the binding goes in the job's settings instead.
    let mut unset = crate::sessions::window::tmux::nested_agent_vars();
    unset.extend(["MESA_SESSION_ID", "MESA_PROFILE", "NO_COLOR"].map(String::from));
    let ran = crate::shared::process::run_in("claude", &args, TIMEOUT_S, cwd, &unset, &[])?;
    if !ran.ok {
        let message = format!("Claude background start failed: {}", ran.detail()?);
        return Some(Err(("agent_unavailable", message)));
    }
    Some(match short_id(&ran.stdout) {
        Some(id) => Ok(id),
        None => Err((
            "agent_unavailable",
            "Claude background start returned no session ID".into(),
        )),
    })
}

/// `stopClaudeBackground`, its failure ignored as startSession's cleanup does.
pub fn stop(id: &str) {
    let _ = stopped(id);
}

/// `stopClaudeBackground`: the job stopped, or gone already; else core's agent_unavailable.
pub fn stopped(id: &str) -> Result<(), crate::sessions::window::tmux::Failed> {
    let detail = match crate::shared::process::run("claude", &["stop", id], TIMEOUT_S) {
        Some(ran) if ran.ok => return Ok(()),
        Some(ran) => ran.detail().unwrap_or_default().to_owned(),
        None => format!("claude did not answer within {TIMEOUT_S} s"),
    };
    if detail.contains(&format!("No job matching '{id}'")) {
        return Ok(());
    }
    Err(crate::sessions::window::tmux::Failed::new(
        "agent_unavailable",
        format!("Claude background stop failed: {detail}"),
    ))
}

/// `/backgrounded\s+[^\w\s]?\s*([0-9a-f]{8})\b/i`'s capture: the first job id claude prints.
fn short_id(out: &str) -> Option<String> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let space = crate::shared::formats::schema::is_js_space;
    let lower = out.to_ascii_lowercase();
    lower.match_indices("backgrounded").find_map(|(at, w)| {
        let rest = &out[at + w.len()..];
        let after = rest.trim_start_matches(space);
        if after.len() == rest.len() {
            return None;
        }
        // One BMP character that is neither (an astral one is two units in JS, and fails).
        let after = match after.chars().next() {
            Some(c) if !word(c) && !space(c) && c.len_utf16() == 1 => {
                after[c.len_utf8()..].trim_start_matches(space)
            }
            _ => after,
        };
        let id: String = after.chars().take(8).collect();
        let next = after.chars().nth(8);
        (id.len() == 8 && id.chars().all(|c| c.is_ascii_hexdigit()) && !next.is_some_and(word))
            .then_some(id)
    })
}

/// background-view.ts `backgroundView`: a session kept running as a background job whose view is
/// closed (or dead) gets a new window attached to the job, its start's warning dropped; core's
/// refusal, or an internal one naming what did not answer.
pub fn ensure_view(
    call: &crate::cli::dispatch::Call,
    r: &Map<String, Value>,
) -> Result<(), crate::cli::output::Failure> {
    use crate::cli::output::Failure;
    let unsure = |what: &str| {
        Failure::internal(format!(
            "the background session's view: {what} did not answer"
        ))
    };
    let over = crate::shared::formats::js_json::truthy(r.get("endedAt").unwrap_or(&Value::Null))
        || matches!(
            r.get("lastState").and_then(|s| s["state"].as_str()),
            Some("done" | "failed" | "stopped")
        );
    if !crate::shared::formats::js_json::truthy(r.get("backgroundId").unwrap_or(&Value::Null))
        || over
    {
        return Ok(());
    }
    let record = Value::Object(r.clone());
    let pane =
        crate::sessions::window::tmux::find_window(call, &record).ok_or_else(|| unsure("tmux"))?;
    if pane.as_ref().is_some_and(|p| p["dead"] != true) {
        return Ok(());
    }
    let ctx = Ctx::new(call, crate::profile::config::opened(call)?)
        .ok_or_else(|| unsure("the profile"))?;
    // A session record names its agent and project.
    let agent = r.get("agent").and_then(Value::as_str).unwrap_or_default();
    let project = r.get("project").and_then(Value::as_str).unwrap_or_default();
    let (dir, skills) = if project == crate::sessions::start::launch::GENERAL {
        (None, None)
    } else {
        let (dir, _) = crate::sessions::start::open::project_failure(call, project)?;
        let skills =
            crate::skills::service::linker(call, project).ok_or_else(|| unsure("its skills"))?;
        (Some(dir), Some(skills))
    };
    let codex_untrusted = crate::sessions::start::open::codex_untrusted(&ctx, agent)
        .ok_or_else(|| unsure("codex's trust"))?;
    if pane.is_some() {
        // killIfThere: a window gone since is the goal.
        let target = (
            record["tmux"]["session"].as_str().unwrap_or_default(),
            record["tmux"]["window"].as_str().unwrap_or_default(),
        );
        match crate::sessions::window::tmux::on_window(&ctx.socket, target, "kill-window", &[]) {
            Err(failed) if failed.code != "not_found" => {
                let failure = Failure::new(failed.code, failed.message);
                return Err(match failed.details {
                    Some(details) => failure.with(details),
                    None => failure,
                });
            }
            _ => {}
        }
    }
    // Its window attaches to the job (open_started), whatever the start command says.
    let command = |_: &Map<String, Value>| None;
    let start = crate::sessions::start::launch::Start {
        carried: Vec::new(),
        additional: Vec::new(),
        worktree: None,
        project: dir.as_deref(),
        skills,
        codex_untrusted,
        command: &command,
        in_place: false,
    };
    match crate::sessions::start::launch::start(&ctx, r.clone(), &start) {
        Ok(_) => Ok(()),
        Err((code, message)) => Err(Failure::new(code, message)),
    }
}

#[cfg(test)]
mod tests {
    use super::short_id;

    #[test]
    fn reads_the_job_id() {
        assert_eq!(
            short_id("Session backgrounded \u{b7} 1A2b3c4d\n").as_deref(),
            Some("1A2b3c4d")
        );
        assert_eq!(
            short_id("backgrounded  abcdef01").as_deref(),
            Some("abcdef01")
        );
        assert_eq!(short_id("backgrounded abcdef012"), None);
        assert_eq!(short_id("backgrounded \u{1F600} abcdef01"), None);
        assert_eq!(short_id("backgrounded: abcdef01"), None);
        assert_eq!(short_id("nothing"), None);
    }
}
