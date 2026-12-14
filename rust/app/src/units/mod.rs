//! Routes a first word to the unit that answers it; `None` is a command no unit takes (unanswered.rs).

use std::process::ExitCode;

use clap::ArgMatches;

mod cli_help;
pub(crate) mod format;
mod git_path;
pub(crate) mod profile_paths;
pub(crate) mod release_notes;

pub fn dispatch(command: &str, matches: &ArgMatches) -> Option<ExitCode> {
    match command {
        "mesa" | "help" | "hook" => Some(cli_help::run(command, matches)),
        "show" | "archive" | "unarchive" | "goal" | "read" | "unread" | "diff" | "interrupt"
        | "sessions" | "config" | "projects" | "answer" | "browser" | "files" | "force-start"
        | "fork" | "handoff" | "image" | "logs" | "merge" | "panel" | "prompt" | "review"
        | "rm" | "send" | "stop" | "swap" | "vault" | "wake" | "unregister" | "tickets"
        | "import" | "worktrees" | "instructions" | "check" | "prompts" | "queue" | "grid"
        | "decisions" | "ports" | "diagnostics" | "prs" | "profile" | "installs"
        | "automations" | "notifications" | "progress" | "rename" | "resume" | "resize"
        | "keys" | "skills" | "sources" | "workflow" | "report" | "dependency" | "history"
        | "receipts" | "adopt" | "agents" | "backup" | "commands" | "daily" | "decide"
        | "discover" | "doctor" | "guardrail" | "hooks" | "impact" | "log" | "map" | "obsidian"
        | "open" | "phone" | "pr-events" | "register" | "reports" | "rewind" | "run" | "search"
        | "sidebar" | "statusline" | "type" | "update" | "usage" | "view" | "windows"
        | "worker" | "chat" | "awake" | "sleep" | "wait" | "init" | "attach" | "serve"
        | "feedback" | "host" => Some(profile_paths::run(command, matches)),
        "about" | "whats-new" => Some(release_notes::run(command, matches)),
        "tasks" | "gates" => Some(format::run(command, matches)),
        "git" => Some(git_path::run(command, matches)),
        _ => None,
    }
}
