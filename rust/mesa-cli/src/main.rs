//! The `mesa` binary: argv routed by its first word to mesa-core, which answers it.

mod cli;

use std::ffi::OsString;
use std::process::ExitCode;

use mesa_core::{askpass, dispatch, elsewhere, own_programs, served, unanswered};

fn main() -> ExitCode {
    // `ssh` asks with one word, which is no command.
    if let Some(code) = askpass() {
        return code;
    }
    served::take();
    own_programs();
    unanswered::report();
    // Before anything here reads the argv: a call for a machine has no way to run on this one.
    if let Some(code) = elsewhere() {
        return code;
    }
    let argv: Vec<OsString> = std::env::args_os().collect();
    if let Ok(matches) = cli::command().try_get_matches_from(&argv) {
        let (command, _) = matches.subcommand().unwrap_or((cli::ROOT, &matches));
        if let Some(code) = dispatch(command, std::io::stdout()) {
            return code;
        }
    }
    unanswered::run(&argv[1..])
}
