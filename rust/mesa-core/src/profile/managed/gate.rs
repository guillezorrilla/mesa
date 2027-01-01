//! Which commands the Managed config lets run. Each passes here just before it runs
//! (cli/dispatch.rs): while the file is broken only the ones named here answer, so a new command is
//! refused until someone decides otherwise, and one that does nothing but what a switch turns off is
//! refused in that switch's words. The gate is not the only stop: a hook and a process that lives
//! long run on, so what sends and what starts an agent asks for itself.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::cli::dispatch::Call;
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
    // The sidebar puts the sessions under them.
    "projects",
    "show",
    "chat",
    "panel",
    "scrollback",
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
    // It only takes a sign-in away.
    "sign-out",
    // A machine added before still opens; adding one is refused.
    "machines",
    "machines list",
    "machines test",
    "machines terminal",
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
            "bots chats start",
            "bots groups create",
            "bots team create",
            "bots groups go",
            "bots groups post",
            "bots pass",
            "bots send",
            "bots items check",
            "bots items comment",
            "bots items hand",
            "bots look now",
            "bots waits add",
            "bots memory tidy",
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
            "prs file",
            "prs ask",
            "prs checks",
            "prs log",
            "prs send",
            "prs create",
            "prs start",
            "prs publish",
            "prs finish",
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
            "library look",
            "library adopt",
            "library move",
            "library access",
            "library find-people",
            "library give-access",
            "library end-access",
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
            "library propose-note",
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
        &[
            "share",
            "share request",
            "share update",
            "share read",
            "share store test",
        ],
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

/// What starts an agent, sends to one or queues work for one: refused while the sign-in the company
/// requires is missing, before anything is written. A start and a send ask for themselves too, as a hook
/// or a queued start comes past no gate. `answer`, `type` and `keys` are only commands, so they are asked
/// here alone; a session goes on in its own terminal.
const WORKS: &[&str] = &[
    "open",
    "worker",
    "resume",
    "fork",
    "adopt",
    "discover adopt",
    "handoff",
    "force-start",
    "wake",
    "swap",
    "run",
    "send",
    "answer",
    "type",
    "keys",
    "sessions model",
    "sessions mode",
    "image send",
    "browser annotate-send",
    "review send",
    "review change-send",
    "review notes send",
    "prs send",
    "reports reply",
    "reports allow",
    "reports deny",
    "sessions continue-limited",
    "tasks create",
    "tasks retry",
    "automations approve",
    "automations run",
    "bots chat",
    "bots ask",
    "bots chats start",
    "bots groups go",
    "bots groups post",
    "bots pass",
    "bots send",
    "bots items check",
    "bots items comment",
    "bots items hand",
    "bots waits add",
    "bots resume",
    "bots fresh",
    "advisor ask",
    "advisor plan",
    "advisor answer",
    "advisor go",
    "advisor correct",
    "prs start",
    "git fix",
    "logs ask",
];

static ANYWAY: AtomicBool = AtomicBool::new(false);

/// Whether this process runs a command that answers with a broken file too: it reads the profile's
/// own settings then.
pub(super) fn answers_anyway() -> bool {
    ANYWAY.load(Ordering::Relaxed)
}

/// Refuses `call` when the company turned off what it is for, or it works with agents and the sign-in the
/// company requires is missing, and while the Managed config is broken, unless it still answers.
pub fn check(call: &Call) -> Result<(), Failure> {
    let name = call.name.as_str();
    let answers = ANSWERS.contains(&name);
    ANYWAY.store(answers, Ordering::Relaxed);
    match super::current() {
        Err(_) if answers => Ok(()),
        Err(broken) => Err(broken),
        Ok(None) => Ok(()),
        Ok(Some(managed)) => {
            if WORKS.contains(&name) {
                crate::signin::before_work(call, &managed)?;
            }
            let mut switches = SWITCHED.iter();
            let switch = switches.find(|(_, commands)| commands.contains(&name));
            switch.map_or(Ok(()), |(key, _)| super::rules::on(key))
        }
    }
}
