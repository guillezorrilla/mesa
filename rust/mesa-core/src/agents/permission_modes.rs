//! Permission modes: those each agent has, and the one table of a bot's modes in them (ADR-0039).

use serde_json::{Map, Value, json};

/// Claude Code's `--permission-mode` values.
pub(crate) const CLAUDE_PERMISSION_MODES: [&str; 6] = [
    "acceptEdits",
    "auto",
    "bypassPermissions",
    "manual",
    "dontAsk",
    "plan",
];
/// Codex's presets: id, approval policy, sandbox in app-server and command-line spelling.
pub(crate) const CODEX_PRESETS: [(&str, &str, &str, &str); 3] = [
    ("read-only", "on-request", "readOnly", "read-only"),
    ("auto", "on-request", "workspaceWrite", "workspace-write"),
    (
        "full-access",
        "never",
        "dangerFullAccess",
        "danger-full-access",
    ),
];

/// The exact preset a terminal launch names. Leave custom combinations alone.
pub(crate) fn codex_preset(codex: &Value) -> Option<&'static str> {
    if codex["bypass"] == true {
        return Some("full-access");
    }
    CODEX_PRESETS
        .iter()
        .find(|p| codex["approvalPolicy"] == p.1 && codex["sandbox"] == p.3)
        .map(|p| p.0)
}

/// Antigravity's modes, as its ACP server names them (agents/antigravity/acp.rs); `default` asks each time.
pub(crate) const ANTIGRAVITY_MODES: [&str; 4] = ["auto", "default", "accept-edits", "plan"];

/// A mode kept across starts, checked against the agent and managed policy again at launch.
pub(crate) const KEPT_MODES: &[&str] = &[
    "auto",
    "default",
    "accept-edits",
    "plan",
    "acceptEdits",
    "dontAsk",
    "read-only",
    "full-access",
];

/// The modes `agent` can be given while it runs, in its own words.
pub(crate) fn modes(agent: &str) -> Vec<&'static str> {
    match agent {
        "claude" => CLAUDE_PERMISSION_MODES.to_vec(),
        // Its plan mode is beside its presets: the one it had stays while it plans.
        "codex" => {
            let presets = CODEX_PRESETS.iter().map(|p| p.0);
            presets.chain(["plan"]).collect()
        }
        _ => ANTIGRAVITY_MODES.to_vec(),
    }
}

/// A bot's permission mode in each agent's words.
pub(crate) struct BotMode {
    pub name: &'static str,
    pub claude: &'static str,
    /// Its Codex preset, and who answers what Codex asks: the person, or its automatic review.
    pub codex: &'static str,
    codex_policy: &'static str,
    codex_sandbox: &'static str,
    pub codex_reviewer: &'static str,
    pub antigravity: &'static str,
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
        antigravity: "default",
    },
    // What it may not do is refused, and the person is not asked.
    BotMode {
        name: READ,
        claude: "dontAsk",
        codex: "read-only",
        codex_policy: "never",
        codex_sandbox: "read-only",
        codex_reviewer: "user",
        // Each request is refused by Mesa: its hook, then its host (agents/only_reads.rs).
        antigravity: "default",
    },
    BotMode {
        name: "edits",
        claude: "acceptEdits",
        codex: "auto",
        codex_policy: "on-request",
        codex_sandbox: "workspace-write",
        codex_reviewer: "user",
        antigravity: "accept-edits",
    },
    BotMode {
        name: "trust",
        claude: "auto",
        codex: "auto",
        codex_policy: "on-request",
        codex_sandbox: "workspace-write",
        codex_reviewer: AUTO_REVIEW,
        antigravity: "auto",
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
    antigravity: "default",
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
    defaults(agents, permission, None)
}

/// `session_defaults` of the session of `record`, started again in the mode it had last
/// (sessions/host/mode_kept.rs): what an agent starts in by itself differs between its terminal and
/// its Chat. Claude Code's gives way to a bot's or a share's, and to the profile's skipPermissions.
pub(crate) fn record_defaults(agents: &Value, record: &Map<String, Value>) -> Value {
    let text = |key: &str| record.get(key).and_then(Value::as_str);
    let own = text("agent").zip(text("agentMode"));
    defaults(agents, text("permissionMode"), own)
}

fn defaults(agents: &Value, permission: Option<&str>, own: Option<(&str, &str)>) -> Value {
    use crate::profile::managed::agents::launched;
    let preset = own
        .filter(|(agent, _)| *agent == "codex" && permission.is_none())
        .and_then(|(_, mode)| CODEX_PRESETS.iter().find(|p| p.0 == mode))
        .filter(|p| crate::profile::managed::agents::mode("codex", p.0).is_ok());
    let had = |mut agents: Value| {
        if let Some((_, policy, _, sandbox)) = preset {
            // An explicit preset also holds over bypass and the extra folders' workspace-write.
            agents["codex"] =
                json!({"approvalPolicy": policy, "sandbox": sandbox, "managed": true});
        }
        match own {
            Some(("antigravity", mode)) if ANTIGRAVITY_MODES.contains(&mode) => {
                agents["antigravity"]["mode"] = json!(mode)
            }
            Some(("claude", mode))
                if permission.is_none()
                    && agents["claude"]["skipPermissions"] != true
                    && KEPT_MODES.contains(&mode)
                    && (mode == "default" || CLAUDE_PERMISSION_MODES.contains(&mode)) =>
            {
                agents["claude"]["permissionMode"] = json!(mode);
            }
            _ => {}
        }
        agents
    };
    let Some(mode) = permission.and_then(session_mode) else {
        return launched(had(agents.clone()), preset.is_some());
    };
    let mut agents = json!({
        // What it may run unasked follows its mode (agents/claude_rules.rs `claude_allow`).
        "mode": mode.name,
        "claude": {"permissionMode": mode.claude},
        "codex": {
            "approvalPolicy": mode.codex_policy,
            "sandbox": mode.codex_sandbox,
            "reviewer": mode.codex_reviewer,
        },
        "antigravity": {"mode": mode.antigravity},
    });
    if mode.name == READ {
        // As a managed sandbox: not widened for more folders.
        agents["codex"]["managed"] = json!(true);
    }
    launched(had(agents), true)
}

/// What a bot's Codex session is told: its sandbox blocks these until Codex asks for more, which
/// it did not do by itself in the live run of ADR-0039.
pub(crate) const CODEX_SANDBOX_NOTE: &str = "Your sandbox has no network and cannot write .git or Mesa's own files. Run git commit, git push, gh, mesa and any command that needs the network asking for escalated permissions; a DNS failure or Operation not permitted is the sandbox, not a real result.";

/// What every Antigravity session is told (hooks/pointer.rs): on `auto` its sandbox blocks these until the command asks to
/// leave it, which Antigravity then reviews itself (docs/spikes/antigravity-acp.md).
pub(crate) const ANTIGRAVITY_SANDBOX_NOTE: &str = "In auto mode your sandbox has no network and cannot write .git or Mesa's own files. Run git commit, git push, gh, mesa and any command that needs the network with run_command's BypassSandbox set to true; Could not resolve host or Operation not permitted is the sandbox, not a real result.";

/// What a Codex session of a bot in `READ` is told in its place.
const CODEX_READ_NOTE: &str = "Your sandbox only reads, with no network, and nobody is asked for more: a refusal, a DNS failure or Operation not permitted is the sandbox and final. Answer from the files you can read and from your connectors' tools that only read. Run mesa commands with the mesa_read tool when you have it: mesa tickets show <key> reads a ticket, and mesa tickets --json lists them. Say what you could not do, and never try it another way.";

/// The note of a bot's Codex session in `mode`.
pub(crate) fn codex_note(mode: &str) -> &'static str {
    match mode {
        READ => CODEX_READ_NOTE,
        _ => CODEX_SANDBOX_NOTE,
    }
}

/// Why the installed `agent` cannot start in `permission`, when it cannot.
pub(crate) fn refusal(agent: &str, permission: Option<&str>) -> Option<String> {
    lacking(agent, permission).map(|(said, _)| said)
}

/// What the installed `agent` needs before a bot on it can only read, in words for a screen.
pub(crate) fn read_needs(agent: &str) -> Option<String> {
    lacking(agent, Some(READ)).map(|(_, needed)| format!("it needs {needed} or later"))
}

/// What is said of an installed agent that has no such mode, and the version that has.
fn lacking(agent: &str, permission: Option<&str>) -> Option<(String, &'static str)> {
    let mode = session_mode(permission?)?;
    let sets = match mode.name {
        SHARED => "a session started from a share needs".to_owned(),
        name => format!("the bot's permissionMode {name} starts it with"),
    };
    let (word, needed) = match agent {
        "claude" => (format!("\"{}\"", mode.claude), "Claude Code 2.1.346"),
        "codex" if mode.codex_reviewer == AUTO_REVIEW => {
            ("--approve-for-me".to_owned(), "Codex 0.169.0")
        }
        "antigravity" if mode.name == READ => (OWN_FOLDER.to_owned(), ANTIGRAVITY_OWN),
        // `auto` came last of what its modes need.
        "antigravity" => ("auto, plan".to_owned(), "Antigravity CLI 1.6"),
        _ => return None,
    };
    lacks(agent, &word, needed, &sets).map(|said| (said, needed))
}

/// Why an app cannot be kept from a session of the installed Antigravity.
pub(crate) fn no_own_folder() -> Option<String> {
    lacks(
        "antigravity",
        OWN_FOLDER,
        ANTIGRAVITY_OWN,
        "a bot with an app off needs",
    )
}

const OWN_FOLDER: &str = "--gemini-dir";
const ANTIGRAVITY_OWN: &str = "Antigravity CLI 1.6.7";

fn lacks(agent: &str, word: &str, needed: &str, sets: &str) -> Option<String> {
    let (program, _) = crate::agents::command::binary(agent)?;
    let asks: &[&str] = match word {
        OWN_FOLDER => &["acp", "--help"],
        _ => &["--help"],
    };
    let help = crate::shared::process::run(program, asks, 20);
    // `agy` prints its help on stderr.
    if help.is_some_and(|ran| ran.ok && [ran.stdout, ran.stderr].concat().contains(word)) {
        return None;
    }
    Some(format!(
        "the installed {agent} has no {word}, which {sets}: it needs {needed} or later"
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
        let asks_agy = r#"--settings={"agentMode":"","toolPermission":"request-review"}"#;
        assert_eq!(flags("antigravity", "trust"), "--mode=auto");
        assert_eq!(flags("antigravity", "edits"), "--mode=accept-edits");
        assert_eq!(flags("antigravity", "ask"), asks_agy);
        assert_eq!(flags("antigravity", SHARED), asks_agy);
        assert_eq!(flags("claude", READ), "--permission-mode dontAsk");
        let never = "--ask-for-approval=never -c approvals_reviewer=user --sandbox=read-only";
        assert_eq!(flags("codex", READ), never);
        assert_eq!(flags("claude", SHARED), "--permission-mode manual");
        assert_eq!(flags("codex", SHARED), format!("{asks}workspace-write"));
        let profile = json!({"claude": {"skipPermissions": true}});
        assert_eq!(session_defaults(&profile, None), profile);
    }

    #[test]
    fn antigravity_starts_again_in_the_mode_it_had() {
        let of = |record: Value| {
            let defaults = record_defaults(
                &json!({"antigravity": {"mode": "auto"}}),
                record.as_object().unwrap(),
            );
            defaults["antigravity"]["mode"].clone()
        };
        assert_eq!(of(json!({"agent": "antigravity"})), "auto");
        let had = json!({"agent": "antigravity", "agentMode": "default"});
        assert_eq!(of(had), "default");
        let bot = json!({"agent": "antigravity", "agentMode": "plan", "permissionMode": "edits"});
        assert_eq!(of(bot), "plan");
        assert_eq!(of(json!({"agent": "claude", "agentMode": "plan"})), "auto");
    }

    #[test]
    fn claude_starts_again_in_the_mode_it_had_with_no_more_allowed() {
        let args = |profile: Value, record: Value| {
            let defaults = record_defaults(&profile, record.as_object().unwrap());
            let launch = Launch {
                defaults: &defaults,
                model: None,
                effort: None,
                reads: None,
            };
            host_args("claude", &launch, None, &[], &[]).join(" ")
        };
        let plain = args(json!({}), json!({"agent": "claude"}));
        let had = json!({"agent": "claude", "agentMode": "auto"});
        // Its mode alone: the commands it runs unasked are a person's session's, not a bot's.
        assert_eq!(
            args(json!({}), had.clone()),
            format!("--permission-mode auto {plain}")
        );
        let skips = json!({"claude": {"skipPermissions": true}});
        let skipping = args(skips.clone(), json!({"agent": "claude"}));
        assert_eq!(args(skips, had), skipping);
        let bot = json!({"agent": "claude", "agentMode": "auto", "permissionMode": "ask"});
        assert!(args(json!({}), bot).starts_with("--permission-mode manual "));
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
            assert!(ANTIGRAVITY_MODES.contains(&mode.antigravity));
        }
        assert_eq!(RECORD_MODE_NAMES, [BOT_MODE_NAMES, &[SHARED]].concat());
        assert!(bot_mode(SHARED).is_none());
        assert!(rank("ask") < rank(READ) && rank(READ) < rank("edits"));
        assert!(rank("ask") < rank("edits") && rank("edits") < rank("trust"));
    }
}
