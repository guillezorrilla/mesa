//! Which commands the Managed config lets run. Each passes here just before it runs
//! (cli/dispatch.rs): while the file is broken only the ones named here answer, so a new command is
//! refused until someone decides otherwise, and one that does nothing but what a switch turns off is
//! refused in that switch's words. The gate is not the only stop: a hook and a process that lives
//! long run on, so what sends and what starts an agent asks for itself.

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
    // Why nothing is sent.
    "audit status",
];

/// By switch, the commands that are for nothing else. `phone serve` and `slack serve` are not here:
/// launchd starts one that fails again, so they end by themselves.
pub(super) const SWITCHED: &[(&str, &[&str])] = &[
    (
        "bots.enabled",
        &[
            "bots create",
            "bots import",
            "bots suggest",
            "bots suggest accept",
            "bots apply",
            "bots chat",
            "bots ask",
            "bots resume",
            "bots fresh",
            "advisor ask",
            "advisor plan",
        ],
    ),
    ("feedback", &["feedback"]),
    (
        "forges.enabled",
        &[
            "prs",
            "prs setup",
            "prs show",
            "prs diff",
            "prs start",
            "prs publish",
            "prs merge",
            "prs verdict",
            "pr-events",
        ],
    ),
    // Not `library take`, which the app asks every few minutes, nor leaving.
    (
        "library.enabled",
        &[
            "library join",
            "library start",
            "library skill",
            "library change",
            "library diff",
            "library drop",
            "library propose",
            "library bots",
            "library bot",
            "library install",
            "library improvements",
            "library accept",
            "library leave-out",
            "library propose-bot",
            "library proposals",
            "library proposal",
            "library approve",
            "library send-back",
            "library history",
            "library take-back",
            "library people",
            "library invite",
            "library role",
            "library confirm",
            "library remove",
            "library owner",
            "library key",
            "library accept-key",
        ],
    ),
    (
        "logs.cloud",
        &[
            "logs gcp",
            "logs setup",
            "logs projects",
            "logs envs",
            "logs login",
            "logs enable",
            "logs errors",
            "logs errors samples",
            "logs counts",
            "logs volume",
            "logs deploys",
            "logs views import-metrics",
            "logs ask",
            "logs query",
        ],
    ),
    ("phone.pairing", &["phone pair", "phone push-test"]),
    (
        "sharing.enabled",
        &["share", "share update", "share read", "share store test"],
    ),
    (
        "slack.enabled",
        &[
            "slack connect",
            "slack people",
            "slack askers add",
            "slack reply",
        ],
    ),
    ("tools.install", &["doctor install"]),
    (
        "update.check",
        &["update check", "update install", "update revoked"],
    ),
];

static ANYWAY: AtomicBool = AtomicBool::new(false);

/// Whether this process runs a command that answers with a broken file too: it reads the profile's
/// own settings then.
pub(super) fn answers_anyway() -> bool {
    ANYWAY.load(Ordering::Relaxed)
}

/// Refuses command `name` when the company turned off what it is for, and while the Managed config
/// is broken, unless it still answers.
pub fn check(name: &str) -> Result<(), Failure> {
    let answers = ANSWERS.contains(&name);
    ANYWAY.store(answers, Ordering::Relaxed);
    match super::current() {
        Err(_) if answers => Ok(()),
        Err(broken) => Err(broken),
        Ok(_) => {
            let mut switches = SWITCHED.iter();
            let switch = switches.find(|(_, commands)| commands.contains(&name));
            switch.map_or(Ok(()), |(key, _)| super::rules::on(key))
        }
    }
}
