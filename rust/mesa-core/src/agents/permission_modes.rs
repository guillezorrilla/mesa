//! Permission modes: those each agent has, and the one table of a bot's modes in them (ADR-0039).

use serde_json::{Value, json};

/// Claude Code's `--permission-mode` values.
pub(crate) const CLAUDE_PERMISSION_MODES: [&str; 6] = [
    "acceptEdits",
    "auto",
    "bypassPermissions",
    "manual",
    "dontAsk",
    "plan",
];
/// Codex's presets: id, approval policy, sandbox as its app-server names it.
pub(crate) const CODEX_PRESETS: [(&str, &str, &str); 3] = [
    ("read-only", "on-request", "readOnly"),
    ("auto", "on-request", "workspaceWrite"),
    ("full-access", "never", "dangerFullAccess"),
];

/// A bot's permission mode in each agent's words.
pub(crate) struct BotMode {
    pub name: &'static str,
    pub claude: &'static str,
    /// Its Codex preset, and who answers what Codex asks: the person, or its automatic review.
    pub codex: &'static str,
    codex_policy: &'static str,
    codex_sandbox: &'static str,
    pub codex_reviewer: &'static str,
}

/// A bot's modes, from the one that asks most to the one that asks nobody. None turns an agent's
/// own checks off: `bypassPermissions` and Codex's bypass stay the profile's launch setting.
const BOT_MODES: [BotMode; 4] = [
    BotMode {
        name: "ask",
        claude: "manual",
        codex: "read-only",
        codex_policy: "on-request",
        codex_sandbox: "read-only",
        codex_reviewer: "user",
    },
    // What it may not do is refused, and the person is not asked.
    BotMode {
        name: READ,
        claude: "dontAsk",
        codex: "read-only",
        codex_policy: "never",
        codex_sandbox: "read-only",
        codex_reviewer: "user",
    },
    BotMode {
        name: "edits",
        claude: "acceptEdits",
        codex: "auto",
        codex_policy: "on-request",
        codex_sandbox: "workspace-write",
        codex_reviewer: "user",
    },
    BotMode {
        name: "trust",
        claude: "auto",
        codex: "auto",
        codex_policy: "on-request",
        codex_sandbox: "workspace-write",
        codex_reviewer: AUTO_REVIEW,
    },
];
/// The mode that only reads and asks nobody.
pub(crate) const READ: &str = "read";
/// The mode of a session started from a share (ADR-0041), which reads another person's words: it asks
/// the person whatever the profile's launch settings say. No bot has it.
pub(crate) const SHARED: &str = "shared";
const SHARED_MODE: BotMode = BotMode {
    name: SHARED,
    claude: "manual",
    codex: "auto",
    codex_policy: "on-request",
    codex_sandbox: "workspace-write",
    codex_reviewer: "user",
};
/// What a session's record may have as its mode: a bot's, or `SHARED`.
pub(crate) const RECORD_MODE_NAMES: &[&str] = &["ask", READ, "edits", "trust", SHARED];
/// The names of `BOT_MODES`, in its order.
pub(crate) const BOT_MODE_NAMES: &[&str] = &["ask", READ, "edits", "trust"];
pub(crate) const DEFAULT_BOT_MODE: &str = "trust";
/// Codex's reviewer behind `--approve-for-me`.
pub(crate) const AUTO_REVIEW: &str = "auto_review";

pub(crate) fn bot_mode(name: &str) -> Option<&'static BotMode> {
    BOT_MODES.iter().find(|mode| mode.name == name)
}

fn session_mode(name: &str) -> Option<&'static BotMode> {
    bot_mode(name).or((name == SHARED).then_some(&SHARED_MODE))
}

/// Where `name` is from asking most to asking nobody.
pub(crate) fn rank(name: &str) -> usize {
    let at = BOT_MODE_NAMES.iter().position(|mode| *mode == name);
    at.unwrap_or(BOT_MODE_NAMES.len())
}

/// The launch defaults of a session whose record has `permission`: that mode in place of the
/// profile's `agents`, which every other session starts with, and what the company manages over both.
pub(crate) fn session_defaults(agents: &Value, permission: Option<&str>) -> Value {
    use crate::profile::managed::agents::launched;
    let Some(mode) = permission.and_then(session_mode) else {
        return launched(agents.clone(), false);
    };
    let mut agents = json!({
        // What it may run unasked follows its mode (agents/command.rs `claude_allow`).
        "mode": mode.name,
        "claude": {"permissionMode": mode.claude},
        "codex": {
            "approvalPolicy": mode.codex_policy,
            "sandbox": mode.codex_sandbox,
            "reviewer": mode.codex_reviewer,
        },
    });
    if mode.name == READ {
        // As a managed sandbox: not widened for more folders.
        agents["codex"]["managed"] = json!(true);
    }
    launched(agents, true)
}

/// What a bot's Codex session is told: its sandbox blocks these until Codex asks for more, which
/// it did not do by itself in the live run of ADR-0039.
pub(crate) const CODEX_SANDBOX_NOTE: &str = "Your sandbox has no network and cannot write .git or Mesa's own files. Run git commit, git push, gh, mesa and any command that needs the network asking for escalated permissions; a DNS failure or Operation not permitted is the sandbox, not a real result.";

/// What a Codex session of a bot in `READ` is told in its place.
const CODEX_READ_NOTE: &str = "Your sandbox only reads, with no network, and nobody is asked for more: a refusal, a DNS failure or Operation not permitted is the sandbox and final. Answer from the files you can read, and say what you could not do. You cannot answer in Slack or on a ticket or pull request, so give that answer here.";

/// The note of a bot's Codex session in `mode`.
pub(crate) fn codex_note(mode: &str) -> &'static str {
    match mode {
        READ => CODEX_READ_NOTE,
        _ => CODEX_SANDBOX_NOTE,
    }
}

/// Why the installed `agent` cannot start in `permission`, when it cannot.
pub(crate) fn refusal(agent: &str, permission: Option<&str>) -> Option<String> {
    let mode = session_mode(permission?)?;
    let (whose, sets) = match mode.name {
        SHARED => (
            "a session started from a share runs",
            "a session started from a share needs".to_owned(),
        ),
        name => (
            "a bot's sessions run",
            format!("the bot's permissionMode {name} starts it with"),
        ),
    };
    let (word, needed) = match agent {
        "claude" => (format!("\"{}\"", mode.claude), "Claude Code 2.1.346"),
        "codex" if mode.codex_reviewer == AUTO_REVIEW => {
            ("--approve-for-me".to_owned(), "Codex 0.169.0")
        }
        "codex" => return None,
        _ => {
            return Some(format!(
                "{whose} claude or codex, not {agent}: it has no mode for {}",
                mode.name
            ));
        }
    };
    let help = crate::shared::process::run(agent, &["--help"], 20);
    if help.is_some_and(|ran| ran.ok && ran.stdout.contains(&word)) {
        return None;
    }
    Some(format!(
        "the installed {agent} has no {word} mode, which {sets}: it needs {needed} or later"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::command::{Launch, dangerous_flags, host_args, launch_flags};

    fn flags(agent: &str, mode: &str) -> String {
        let profile = json!({"claude": {"skipPermissions": true}, "codex": {"bypass": true}});
        let defaults = session_defaults(&profile, Some(mode));
        assert!(dangerous_flags(agent, &defaults, None).is_empty());
        let launch = Launch {
            defaults: &defaults,
            model: None,
            effort: None,
            reads: None,
        };
        launch_flags(agent, &launch, None, &[]).join(" ")
    }

    #[test]
    fn a_bots_mode_replaces_the_profiles_and_never_turns_checks_off() {
        assert_eq!(flags("claude", "trust"), "--permission-mode auto");
        assert_eq!(flags("claude", "edits"), "--permission-mode acceptEdits");
        assert_eq!(flags("claude", "ask"), "--permission-mode manual");
        assert_eq!(flags("codex", "trust"), "--approve-for-me");
        let asks = "--ask-for-approval=on-request -c approvals_reviewer=user --sandbox=";
        assert_eq!(flags("codex", "edits"), format!("{asks}workspace-write"));
        assert_eq!(flags("codex", "ask"), format!("{asks}read-only"));
        assert_eq!(flags("claude", READ), "--permission-mode dontAsk");
        let never = "--ask-for-approval=never -c approvals_reviewer=user --sandbox=read-only";
        assert_eq!(flags("codex", READ), never);
        assert_eq!(flags("claude", SHARED), "--permission-mode manual");
        assert_eq!(flags("codex", SHARED), format!("{asks}workspace-write"));
        let profile = json!({"claude": {"skipPermissions": true}});
        assert_eq!(session_defaults(&profile, None), profile);
    }

    #[test]
    fn a_structured_codex_gets_the_same_mode() {
        let defaults = session_defaults(&json!({}), Some("trust"));
        let launch = Launch {
            defaults: &defaults,
            model: None,
            effort: None,
            reads: None,
        };
        let args = host_args("codex", &launch, None, &[], &[]).join(" ");
        assert!(
            args.contains("approvals_reviewer=\"auto_review\""),
            "{args}"
        );
        assert!(args.contains("sandbox_mode=\"workspace-write\""), "{args}");
    }

    #[test]
    fn every_mode_is_one_its_agent_has() {
        for (mode, name) in BOT_MODES.iter().zip(BOT_MODE_NAMES) {
            assert_eq!(mode.name, *name);
            assert!(CLAUDE_PERMISSION_MODES.contains(&mode.claude));
            assert!(CODEX_PRESETS.iter().any(|p| p.0 == mode.codex));
        }
        assert_eq!(RECORD_MODE_NAMES, [BOT_MODE_NAMES, &[SHARED]].concat());
        assert!(bot_mode(SHARED).is_none());
        assert!(rank("ask") < rank(READ) && rank(READ) < rank("edits"));
        assert!(rank("ask") < rank("edits") && rank("edits") < rank("trust"));
    }
}
