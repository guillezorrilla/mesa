mod adopt;
mod antigravity;
mod args;
mod backup;
mod board;
mod board_look;
mod checks;
mod child_reports;
mod cli;
mod cli_state;
mod codex_hooks;
mod codex_trust;
mod collate;
mod columns;
mod config;
mod config_set;
mod daily;
mod decision_log;
mod discover;
mod dispatch;
mod doctor;
mod exclude;
mod faro;
mod files;
mod fresh;
mod gcloud;
mod git;
mod git_insight;
mod git_text;
mod git_write;
mod guardrail;
mod help;
mod hook_events;
mod hook_file;
mod hook_fix;
mod hook_signals;
mod hooks;
mod impact;
mod impact_mark;
mod impact_records;
mod inbox;
mod inbox_doctor;
mod instructions;
mod js_json;
mod keychain;
mod keyed;
mod local_time;
mod locked;
mod logs_star;
mod logs_views;
mod lookups;
mod map;
mod match_sorter;
mod native_history;
mod obsidian;
mod opened;
mod original;
mod output;
mod piped;
mod pr_events;
mod process;
mod profile;
mod profiles;
mod projects;
mod prompts;
mod prs;
mod receipt_list;
mod receipt_write;
mod receipts;
mod records;
mod rewind;
mod scheduler;
mod schema;
mod screen;
mod search;
mod sidebar;
mod skill_run;
mod skills;
mod start;
mod state;
mod table;
mod task_create;
mod task_file;
mod ticket_views;
mod tmux;
mod toml;
mod units;
mod update;
mod usage;
mod usage_pricing;
mod usage_readers;
mod vault_bases;
mod vault_health;
mod vault_links;
mod vault_list;
mod vault_save;
mod vault_scope;
mod which;
mod worktree_create;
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
