//! What still answers while the Managed config is broken. Every command passes here just before it
//! runs (cli/dispatch.rs), and one that is not named is refused, so a new command is refused until
//! someone decides otherwise. The gate is not the only stop: a hook and a process that lives long
//! run on, so what sends and what starts an agent asks for itself.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::cli::output::Failure;

/// Looking at sessions, leaving them and stopping them, saying what is wrong, and the records the
/// agents' hooks keep.
const ANSWERS: &[&str] = &[
    "about",
    "about licenses",
    "help",
    "whats-new",
    "doctor",
    "diagnostics",
    // What the app opens with; each call it makes is a command of its own.
    "serve",
    "profile",
    "profile list",
    "sessions",
    "show",
    "chat",
    "panel",
    "prompt",
    "logs",
    "windows",
    "view",
    "wait",
    "attach",
    "resize",
    "read",
    "unread",
    "stop",
    "interrupt",
    "hook",
    "hook tmux",
    "hook ask-guard",
    "hook plan-guard",
    "statusline",
];

static ANYWAY: AtomicBool = AtomicBool::new(false);

/// Whether this process runs a command that answers with a broken file too: it reads the profile's
/// own settings then.
pub(super) fn answers_anyway() -> bool {
    ANYWAY.load(Ordering::Relaxed)
}

/// Refuses command `name` while the Managed config is broken, unless it still answers.
pub fn check(name: &str) -> Result<(), Failure> {
    let answers = ANSWERS.contains(&name);
    ANYWAY.store(answers, Ordering::Relaxed);
    match super::current() {
        Err(_) if answers => Ok(()),
        read => read.map(drop),
    }
}
