//! Glue from the front door to `cli-help` (rust/crates/cli-help): what the CLI answers before a command runs.
//! `mesa hook` outside a Mesa session exits at once, as the entrypoint (mesa.ts) does; then
//! `--version`, the command list, an unknown command, any command's `--help`, and a usage error
//! in its arguments (cli/dispatch.rs); `mesa help` itself (cli/help.rs). Everything else goes on to the
//! command's own module.

use std::ffi::OsString;
use std::process::ExitCode;

use crate::cli::dispatch::{self, Step};

pub fn run(hook_output: impl std::io::Write) -> ExitCode {
    let argv: Vec<OsString> = std::env::args_os().skip(1).collect();
    // runCli has no such exit: only the entrypoint's start does.
    if hook_outside_session(&argv) && !crate::serve::served::active() {
        return ExitCode::SUCCESS;
    }
    match dispatch::argv().and_then(|args| dispatch::prelude(&args)) {
        Some(Step::Answered(code)) => code,
        Some(Step::Run(call)) if call.name == "help" => {
            crate::cli::help::answer(&call).unwrap_or_else(|| crate::cli::unanswered::run(&argv))
        }
        Some(Step::Run(call)) if call.name.split(' ').next() == Some("hook") => {
            crate::hooks::command::run(&call, hook_output)
        }
        _ => crate::cli::unanswered::run(&argv),
    }
}

/// An agent hook outside a Mesa session, which mesa.ts ends before anything loads (#22); `mesa
/// hook tmux` is tmux's, which never has a session id.
fn hook_outside_session(argv: &[OsString]) -> bool {
    argv.first().is_some_and(|w| w == "hook")
        && argv.get(1).is_none_or(|w| w != "tmux")
        && std::env::var_os("MESA_SESSION_ID").is_none_or(|id| id.is_empty())
}
