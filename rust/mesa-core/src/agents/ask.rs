//! One question to an agent's own CLI, on the person's subscription, that gives words back and can do
//! nothing else: it is started with no tool it could write, run or post with, and keeps no
//! conversation. It runs in a folder of its own, so no project's instructions reach it, and Claude's
//! list of running sessions, which has it for as long as it runs, is read without it (`is_ask`).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::agents::command::label;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::process::Outcome;

/// Under the profile's folder; only the names of the asks that run are written there.
const FOLDER: &str = "asks";

/// Settings, hooks, MCP servers and tools off, and no transcript.
const CLAUDE: [&str; 6] = [
    "--no-session-persistence",
    "--setting-sources",
    "",
    "--strict-mcp-config",
    "--tools",
    "",
];

/// Codex has no switch for all of its tools: its sandbox denies every file and the network to those
/// that stay. With `--strict-config` a Codex that does not know one of these does not run.
const CODEX: [&str; 20] = [
    r#"approval_policy="never""#,
    r#"default_permissions="ask""#,
    r#"permissions.ask.filesystem={"/"="deny"}"#,
    "permissions.ask.network.enabled=false",
    "features.shell_tool=false",
    "features.unified_exec=false",
    "features.apps=false",
    "features.plugins=false",
    "features.hooks=false",
    "features.memories=false",
    "features.multi_agent=false",
    "features.browser_use=false",
    "features.computer_use=false",
    "features.image_generation=false",
    "features.view_image=false",
    "features.goals=false",
    "features.skip_host_skill_discovery=true",
    r#"web_search="disabled""#,
    "project_doc_max_bytes=0",
    "include_environment_context=false",
];

/// Antigravity's settings for a short text-only ask (auto-name): ask before every tool, and
/// deny files, commands and MCP servers. Antigravity cannot turn off search_web, so strict asks
/// over untrusted PR code (`ask` / `allowed`) still refuse it.
pub(crate) const ANTIGRAVITY_SETTINGS: &str = r#"{"agentMode":"","toolPermission":"request-review","permissions":{"allow":[],"deny":["command(*)","read_file(*)","write_file(*)","edit_file(*)","mcp(*)","read_url(*)","execute_url(*)"]}}"#;

pub(crate) fn codex_args(model: Option<&str>, effort: Option<&str>, tail: &[&str]) -> Vec<String> {
    let own = |args: &[&str]| args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
    let mut args = own(&[
        "exec",
        "--ignore-user-config",
        "--ignore-rules",
        "--ephemeral",
        "--skip-git-repo-check",
        "--strict-config",
        "--color",
        "never",
    ]);
    if let Some(model) = model.filter(|m| !m.is_empty()) {
        args.extend(["-m".into(), model.to_owned()]);
    }
    args.extend(CODEX.iter().flat_map(|set| own(&["-c", set])));
    if let Some(effort) = effort.filter(|e| !e.is_empty()) {
        args.extend(["-c".into(), format!(r#"model_reasoning_effort="{effort}""#)]);
    }
    args.extend(own(tail));
    args
}

/// The program and arguments that hold `agent` to answering, the question on its stdin; none for one
/// that cannot be held to it.
fn command(agent: &str, model: &str) -> Option<(&'static str, Vec<String>)> {
    let own = |args: &[&str]| args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
    match agent {
        "claude" if model.is_empty() => Some(("claude", own(&[&["-p"], &CLAUDE[..]].concat()))),
        "claude" => Some((
            "claude",
            own(&[&["-p", "--model", model], &CLAUDE[..]].concat()),
        )),
        "codex" => Some(("codex", codex_args(None, None, &["-"]))),
        _ => None,
    }
}

/// Refuses an ask the company does not let Mesa make, or that `agent` cannot be held to.
pub(crate) fn allowed(agent: &str) -> Result<(), Failure> {
    crate::profile::managed::rules::on("headless.enabled")?;
    crate::profile::managed::agents::starts(agent)?;
    match command(agent, "") {
        Some(_) => Ok(()),
        None => Err(Failure::usage(format!(
            "{} cannot be held to answering only, so Mesa asks it nothing here: this works in projects that use Claude Code or Codex",
            label(agent)
        ))),
    }
}

/// How long a cancel waits for an ask that is only starting.
const STARTS: Duration = Duration::from_secs(10);

pub(crate) enum Scope {
    Question,
    Preview,
    Exchange,
    ApiRun,
}

/// An ask that `cancel` can end by its name: a file in the asks' folder until this drops, and one
/// that is gone before then was cancelled.
pub(crate) struct Named {
    file: PathBuf,
    _lock: crate::shared::state::Lock,
}

impl Named {
    pub(crate) fn begin(call: &Call, scope: Scope, name: &str) -> Result<Self, Failure> {
        let file = named(call, scope, name)?;
        // Cancellation unlinks the marker. Reserve its name until the original run drops.
        let lock = crate::shared::state::Lock::wait_file(&file, 0)
            .ok_or_else(|| Failure::internal(format!("cannot reserve {name}")))?
            .map_err(|()| Failure::usage(format!("a question named {name} already runs")))?;
        match std::fs::File::create_new(&file) {
            Ok(_) => Ok(Self { file, _lock: lock }),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(Failure::usage(
                format!("a question named {name} already runs"),
            )),
            Err(e) => Err(Failure::internal(format!("{}: {e}", file.display()))),
        }
    }

    pub(crate) fn cancelled(&self) -> bool {
        !self.file.exists()
    }
}

impl Drop for Named {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.file);
    }
}

/// Ends the ask `name`, and its agent with it: whether there was one to end.
pub(crate) fn cancel(call: &Call, scope: Scope, name: &str) -> Result<bool, Failure> {
    let file = named(call, scope, name)?;
    let since = Instant::now();
    loop {
        match std::fs::remove_file(&file) {
            Ok(()) => return Ok(true),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(Failure::internal(format!("{}: {e}", file.display())));
            }
            Err(_) if since.elapsed() > STARTS => return Ok(false),
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// The file of the ask `name`, which never leads out of the folder.
fn named(call: &Call, scope: Scope, name: &str) -> Result<PathBuf, Failure> {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
    if name.is_empty() || name.len() > 64 || !name.chars().all(plain) {
        return Err(Failure::usage(
            "a question's name is 1 to 64 letters, digits or hyphens",
        ));
    }
    let file = folder(call)?.join(name);
    Ok(match scope {
        Scope::Question => file,
        // A dot cannot appear in a user-supplied name.
        Scope::Preview => file.with_extension("preview"),
        Scope::Exchange => file.with_extension("exchange"),
        Scope::ApiRun => file.with_extension("api-run"),
    })
}

fn folder(call: &Call) -> Result<PathBuf, Failure> {
    let folder = Path::new(&crate::profile::context::path_of(call, "root")).join(FOLDER);
    std::fs::create_dir_all(&folder)
        .map_err(|e| Failure::internal(format!("{}: {e}", folder.display())))?;
    Ok(folder)
}

/// What `agent` answers to `prompt` within `seconds`, unless `name` is cancelled. `model` is one of
/// Claude's; Codex uses its own default.
pub(crate) fn ask(
    call: &Call,
    agent: &str,
    model: &str,
    prompt: &str,
    seconds: u64,
    name: Option<&Named>,
) -> Result<String, Failure> {
    allowed(agent)?;
    let Some((program, args)) = command(agent, model) else {
        return Err(Failure::internal("this agent cannot be asked"));
    };
    let folder = folder(call)?;
    let stopped = || name.is_some_and(Named::cancelled);
    let cancelled = || Err(Failure::usage("the question was cancelled"));
    if stopped() {
        return cancelled();
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let folder = folder.to_string_lossy();
    // Its hooks, were any to run, are no session's.
    let env = [("MESA_SESSION_ID", "")];
    let ran = crate::shared::process::exec_with(
        program,
        &args,
        seconds,
        Some(prompt),
        Some(&folder),
        &env,
        &stopped,
    );
    if stopped() {
        return cancelled();
    }
    answered(label(agent), seconds, ran)
}

/// What `agent` answers to a cheap, short ask (such as naming a session) within `seconds`:
/// Claude runs Haiku, Codex runs its cheapest cached model (or default) at low reasoning effort,
/// and Antigravity runs `--print` at low effort with files, commands and MCP denied.
pub(crate) fn ask_cheap(
    call: &Call,
    agent: &str,
    prompt: &str,
    seconds: u64,
) -> Result<String, Failure> {
    ask_cheap_until(call, agent, prompt, seconds, &|| false)
}

pub(crate) fn ask_cheap_until(
    call: &Call,
    agent: &str,
    prompt: &str,
    seconds: u64,
    stopped: &dyn Fn() -> bool,
) -> Result<String, Failure> {
    crate::profile::managed::rules::on("headless.enabled")?;
    crate::profile::managed::agents::starts(agent)?;
    let (program, args, input): (&str, Vec<String>, Option<&str>) = match agent {
        "claude" => {
            let (program, args) = command("claude", "haiku")
                .ok_or_else(|| Failure::internal("this agent cannot be asked"))?;
            (program, args, Some(prompt))
        }
        "codex" => {
            let home = crate::profile::context::home();
            let model = crate::agents::models::cheap_codex(Path::new(&home));
            (
                "codex",
                codex_args(model.as_deref(), Some("low"), &["-"]),
                Some(prompt),
            )
        }
        "antigravity" => (
            "agy",
            vec![
                "-p".into(),
                prompt.to_owned(),
                "--effort".into(),
                "low".into(),
                "--disable-slash-commands".into(),
                "--output-format".into(),
                "json".into(),
                "--settings".into(),
                ANTIGRAVITY_SETTINGS.into(),
                "--print-timeout".into(),
                format!("{seconds}s"),
            ],
            None,
        ),
        _ => return Err(Failure::internal("this agent cannot be asked")),
    };
    let folder = folder(call)?;
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let folder = folder.to_string_lossy();
    let env = [("MESA_SESSION_ID", "")];
    let ran = crate::shared::process::exec_with(
        program,
        &args,
        seconds,
        input,
        Some(&folder),
        &env,
        stopped,
    );
    let said = answered(label(agent), seconds, ran)?;
    if agent == "antigravity" {
        let parsed =
            crate::agents::reading::run_result::antigravity(&said).map_err(Failure::internal)?;
        if parsed.get("ok").and_then(|v| v.as_bool()) != Some(true) {
            let why = parsed
                .get("reason")
                .and_then(|v| v.as_str())
                .unwrap_or("Antigravity CLI gave no answer");
            return Err(Failure::internal(why));
        }
        let text = parsed
            .get("output")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if text.trim().is_empty() {
            return Err(Failure::internal("Antigravity CLI gave no answer"));
        }
        return Ok(text.to_owned());
    }
    Ok(said)
}

fn answered(name: &str, seconds: u64, ran: Option<Outcome>) -> Result<String, Failure> {
    let failed = |why: String| Err(Failure::internal(why));
    match ran {
        Some(Outcome::Done(said)) if !said.trim().is_empty() => Ok(said),
        Some(Outcome::Done(_)) => failed(format!("{name} gave no answer")),
        Some(Outcome::TimedOut(_)) => {
            failed(format!("{name} did not answer within {seconds} seconds"))
        }
        Some(Outcome::Missing(_)) => failed(format!("{name} is not installed")),
        Some(Outcome::Failed(why)) => failed(format!("{name} could not answer: {why}")),
        None => failed(format!("{name} did not run")),
    }
}

/// Whether `cwd`, a running agent's folder, is where Mesa asks: `~/.mesa/<profile>/asks`.
pub(crate) fn is_ask(cwd: &str) -> bool {
    let cwd = Path::new(cwd);
    let above = cwd.ancestors().nth(2).and_then(Path::file_name);
    cwd.ends_with(FOLDER) && above.is_some_and(|name| name == ".mesa")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_that_did_not_come_says_why() {
        let why = |ran| answered("Codex", 9, ran).unwrap_err().message;
        let late = why(Some(Outcome::TimedOut("Command failed".into())));
        assert_eq!(late, "Codex did not answer within 9 seconds");
        assert_eq!(
            why(Some(Outcome::Done(" \n".into()))),
            "Codex gave no answer"
        );
        assert!(command("antigravity", "").is_none());
    }

    #[test]
    fn only_the_folder_of_a_profile_is_an_asks() {
        assert!(is_ask("/Users/kim/.mesa/work/asks"));
        assert!(!is_ask("/Users/kim/code/asks"));
        assert!(!is_ask("/Users/kim/.mesa/work/asks/x"));
    }
}
