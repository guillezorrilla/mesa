//! The `mesa` binary: argv routed by its first word to mesa-core, which answers it.

mod cli;

use std::ffi::OsString;
use std::process::ExitCode;

use mesa_core::{dispatch, own_programs, served, unanswered};

fn main() -> ExitCode {
    served::take();
    own_programs();
    unanswered::report();
    let argv: Vec<OsString> = std::env::args_os().collect();
    if let Ok(matches) = cli::command().try_get_matches_from(&argv) {
        let (command, _) = matches.subcommand().unwrap_or((cli::ROOT, &matches));
        if let Some(code) = dispatch(command) {
            return code;
        }
    }
    unanswered::run(&argv[1..])
}
