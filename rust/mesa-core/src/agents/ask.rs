//! One question to an agent's own CLI, on the person's subscription, that gives words back and can do
//! nothing else: it is started with no tool it could write, run or post with, and keeps no
//! conversation. It runs in a folder of its own, so no project's instructions reach it, and Claude's
//! list of running sessions, which has it for as long as it runs, is read without it (`is_ask`).

use std::path::Path;

use crate::agents::command::label;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::process::Outcome;

/// Under the profile's folder; nothing is written there.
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

/// The program and arguments that hold `agent` to answering, the question on its stdin; none for one
/// that cannot be held to it.
fn command(agent: &str, model: &str) -> Option<(&'static str, Vec<String>)> {
    let own = |args: &[&str]| args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
    match agent {
        "claude" => Some((
            "claude",
            own(&[&["-p", "--model", model], &CLAUDE[..]].concat()),
        )),
        "codex" => {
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
            args.extend(CODEX.iter().flat_map(|set| own(&["-c", set])));
            args.push("-".into());
            Some(("codex", args))
        }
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

/// What `agent` answers to `prompt` within `seconds`. `model` is one of Claude's; Codex uses its own
/// default.
pub(crate) fn ask(
    call: &Call,
    agent: &str,
    model: &str,
    prompt: &str,
    seconds: u64,
) -> Result<String, Failure> {
    allowed(agent)?;
    let Some((program, args)) = command(agent, model) else {
        return Err(Failure::internal("this agent cannot be asked"));
    };
    let root = crate::profile::context::path_of(call, "root");
    let folder = Path::new(&root).join(FOLDER);
    std::fs::create_dir_all(&folder)
        .map_err(|e| Failure::internal(format!("{}: {e}", folder.display())))?;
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
    );
    answered(label(agent), seconds, ran)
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
