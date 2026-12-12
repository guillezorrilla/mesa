mod args;
mod board;
mod board_look;
mod checks;
mod cli;
mod collate;
mod columns;
mod config;
mod config_set;
mod daily;
mod dispatch;
mod faro;
mod files;
mod fresh;
mod gcloud;
mod git;
mod git_write;
mod help;
#[allow(dead_code)] // js_stringify: the impact branch reads it
mod hook_events;
mod hook_signals;
mod instructions;
mod js_number;
mod keychain;
mod keyed;
mod local_time;
mod locked;
mod logs_star;
mod logs_views;
mod lookups;
mod match_sorter;
mod obsidian;
mod opened;
mod original;
mod output;
mod piped;
mod process;
mod profile;
mod profiles;
mod projects;
mod prompts;
mod receipt_list;
mod receipt_write;
mod receipts;
#[allow(dead_code)] // get: the impact branch reads it
mod records;
mod schema;
mod screen;
mod search;
mod sidebar;
mod start;
mod state;
mod table;
mod task_create;
mod task_file;
mod tmux;
mod units;
mod update;
mod vault_bases;
mod vault_list;
mod vault_save;
mod vault_scope;
mod which;
mod worktrees;
mod yaml;
mod yaml_out;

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
