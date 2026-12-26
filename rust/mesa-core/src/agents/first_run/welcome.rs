//! An agent's own first pages, shown in a terminal for the person to answer: they hold its maker's terms, so
//! Mesa neither answers nor words them. Antigravity alone has such pages after its sign-in.

use std::path::Path;
use std::process::{Command, ExitCode};
use std::time::Duration;

use serde_json::json;

use super::trust;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::state::read_object;

const LOOK: Duration = Duration::from_millis(500);

/// Whether `agent`, signed in here, still has pages of its own to show.
pub fn asks(agent: &str) -> bool {
    let home = crate::profile::context::home();
    let done = Path::new(&home).join(".gemini/antigravity-cli/cache/onboarding.json");
    agent == "antigravity" && read_object(&done).get("onboardingComplete") != Some(&json!(true))
}

/// `mesa agents welcome <agent>`: the agent in this terminal, until it has its answers.
pub fn answer(call: &Call) -> ExitCode {
    let agent = call.arg("agent");
    let shown = crate::profile::context::person_only("Answering an agent's first questions")
        .and_then(|()| crate::agents::sign_in::command::named(agent))
        .and_then(|_| show(agent));
    match shown {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => failure.answer(call.json),
    }
}

fn show(agent: &str) -> Result<(), Failure> {
    if !asks(agent) {
        println!("It has nothing to ask.");
        return Ok(());
    }
    let failed = |e: std::io::Error| Failure::internal(format!("{agent} did not start: {e}"));
    let home = crate::profile::context::home();
    let home = Path::new(&home);
    // Its colours are the terminal's: a taste, and changed in it at any time.
    let settings = crate::agents::antigravity::settings_path(home);
    let _ = trust::set(&settings, |all| {
        all.entry("colorScheme").or_insert(json!("terminal"));
    });
    // An empty folder of Mesa's own, so nothing of the person's is what it asks about.
    let folder = home.join(".mesa/welcome");
    std::fs::create_dir_all(&folder).map_err(failed)?;
    let _ = trust::folder_of(agent, &folder);
    let (program, _) = crate::agents::command::binary(agent)
        .ok_or_else(|| Failure::usage(format!("no agent {agent}")))?;
    let mut child = Command::new(program)
        .current_dir(&folder)
        .spawn()
        .map_err(failed)?;
    // SAFETY: Ctrl-C is the agent's to read, which shares this terminal.
    unsafe { libc::signal(libc::SIGINT, libc::SIG_IGN) };
    while child.try_wait().map_err(failed)?.is_none() {
        if !asks(agent) {
            // SAFETY: a child of ours that was not waited for yet.
            unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
            let _ = child.wait();
            break;
        }
        std::thread::sleep(LOOK);
    }
    match asks(agent) {
        false => Ok(()),
        true => Err(Failure::new(
            "agent_unavailable",
            "It still has questions: run this again",
        )),
    }
}
