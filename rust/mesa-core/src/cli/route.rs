//! Routes a first word to the module that answers it; `None` is a command none takes (cli/unanswered.rs).

use std::process::ExitCode;

pub fn dispatch(command: &str, hook_output: impl std::io::Write) -> Option<ExitCode> {
    match command {
        "mesa" | "help" | "hook" => Some(crate::cli::prelude::run(hook_output)),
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
        | "statusline" | "type" | "update" | "usage" | "view" | "windows" | "worker" | "chat"
        | "awake" | "sleep" | "wait" | "init" | "attach" | "serve" | "feedback" | "host"
        | "bots" | "advisor" | "slack" | "share" | "library" | "audit" | "sign-in" | "sign-out"
        | "api" | "company" | "machines" | "code" | "scrollback" => {
            Some(crate::cli::commands::run(command))
        }
        "about" | "whats-new" => Some(crate::release::about::run(command)),
        "tasks" | "gates" => Some(crate::tasks::commands::run(command)),
        "git" => Some(crate::git::commands::run(command)),
        _ => None,
    }
}
