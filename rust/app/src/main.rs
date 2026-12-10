mod args;
mod checks;
mod cli;
mod collate;
mod columns;
mod config;
mod dispatch;
mod files;
mod fresh;
mod gcloud;
mod git;
mod help;
mod locked;
mod lookups;
mod obsidian;
mod opened;
mod original;
mod output;
mod profile;
mod projects;
mod schema;
mod sidebar;
mod start;
mod state;
mod table;
mod units;
mod which;
mod yaml;

use std::ffi::OsString;
use std::process::ExitCode;

fn main() -> ExitCode {
    original::report_fallbacks();
    let argv: Vec<OsString> = std::env::args_os().collect();
    if std::env::var_os("RUST_ANYTHING_MODE").is_none_or(|mode| mode != "old")
        && let Ok(matches) = cli::command().try_get_matches_from(&argv)
    {
        let (command, sub) = matches.subcommand().unwrap_or((cli::ROOT, &matches));
        if let Some(code) = units::dispatch(command, sub) {
            return code;
        }
    }
    original::run(&argv[1..])
}
