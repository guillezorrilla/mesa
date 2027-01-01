//! The agents Mesa starts in a window, as agents/agents.ts `AGENTS[agent].start` and
//! `startCommand` write their command lines, over launch-flags.ts (the profile's `agents` defaults
//! and the session's own model and effort) and names.ts (labels, binaries, capabilities).

use std::path::Path;

use serde_json::Value;

use crate::agents::claude_rules::{claude_allow, only_reads, unasked};
use crate::agents::codex::terminal_identity;
use crate::agents::permission_modes::{AUTO_REVIEW, READ};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::process::shell_word;
use crate::shared::programs::install::how;

pub(crate) fn skill_prefix(agent: &str) -> &'static str {
    if agent == "codex" { "$" } else { "/" }
}

/// `AGENT_LABELS`.
pub fn label(agent: &str) -> &str {
    match agent {
        "claude" => "Claude Code",
        "codex" => "Codex",
        "antigravity" => "Antigravity CLI",
        other => other,
    }
}

/// `AGENT_EXECUTABLES` and each agent's `install`; `None` for a name Mesa does not know.
pub fn binary(agent: &str) -> Option<(&'static str, &'static str)> {
    match agent {
        "claude" => Some(("claude", how("claude"))),
        "codex" => Some(("codex", how("codex"))),
        "antigravity" => Some(("agy", how("agy"))),
        _ => None,
    }
}

/// The agent `--agent` names, before anything is read; none without it.
pub(crate) fn requested(call: &Call) -> Result<Option<&str>, Failure> {
    match call.values.value("agent") {
        Some("agy") => Ok(Some("antigravity")),
        Some(name) if binary(name).is_none() => Err(Failure::usage(
            "--agent must be claude, codex or antigravity (agy)",
        )),
        agent => Ok(agent),
    }
}

/// `supportsAgentCapability` (AGENT_CAPABILITIES) for the capabilities a start reads.
pub fn supports(agent: &str, capability: &str) -> bool {
    capabilities(agent)[capability] == true
}

/// `AGENT_CAPABILITIES`: the native operations qualified on each agent's verified version.
pub fn capabilities(agent: &str) -> serde_json::Value {
    let (version, state) = match agent {
        "claude" => ("2.1.358", "hook-and-listing"),
        "codex" => ("0.180.0", "hook-or-screen"),
        "antigravity" => ("1.6.7", "hook-or-screen"),
        _ => return serde_json::Value::Null,
    };
    // What a bot can have on it: whether only Chat holds it to that, and what the person should know.
    let chat = agent == "antigravity";
    let bots = match agent {
        "codex" => serde_json::json!({
            "read": {"chatOnly": false, "note": CODEX_READ_LIMIT},
            "appsOff": {"chatOnly": false},
        }),
        _ => serde_json::json!({"read": {"chatOnly": chat}, "appsOff": {"chatOnly": chat}}),
    };
    let (claude, codex) = (agent == "claude", agent == "codex");
    let both = claude || codex;
    serde_json::json!({
        "verifiedVersion": version,
        "interactive": true, "headless": true, "nativeId": true, "resume": true,
        "plan": !codex, "goal": true, "background": claude, "fork": true, "adopt": both,
        "history": both, "search": both, "context": true, "addDir": true, "worker": true,
        "nativeState": state, "bots": bots,
    })
}

/// A search says what it looks for, and Codex makes it outside its sandbox: refused as on the others. It has one of its
/// own and one among its connectors, which says it only reads.
const NO_WEB: [&str; 2] = [
    "web_search=\"disabled\"",
    "apps.connector_openai_search_service.enabled=false",
];

const CODEX_READ_LIMIT: &str = "A command you once told Codex to always allow still runs, outside its read-only sandbox. Your rules are in ~/.codex/rules";

/// The view session `record` starts again in, whatever it had, when it can only run in that one: a bot's settings may
/// have changed since.
pub(crate) fn needed_view(record: &serde_json::Map<String, Value>) -> Option<&'static str> {
    let text = |key: &str| record.get(key).and_then(Value::as_str);
    let needs = needs_chat(
        text("agent")?,
        text("permissionMode"),
        record.get("appsOff"),
    );
    needs.map(|_| "structured")
}

/// Why a session of `agent` cannot run in Terminal view for a bot in the mode `permission` with the apps `off`; none when it can.
pub(crate) fn needs_chat(
    agent: &str,
    permission: Option<&str>,
    off: Option<&Value>,
) -> Option<String> {
    let bots = &capabilities(agent)["bots"];
    let off = off
        .and_then(Value::as_array)
        .is_some_and(|off| !off.is_empty());
    let what = if permission == Some(READ) && bots["read"]["chatOnly"] == true {
        "only read"
    } else if off && bots["appsOff"]["chatOnly"] == true {
        "start without an app"
    } else {
        return None;
    };
    Some(format!(
        "{} can {what} in Structured view only, as Mesa hosts it there",
        label(agent)
    ))
}

/// The tools a bot that only reads does not have.
const EDIT_TOOLS: [&str; 3] = ["Edit", "Write", "NotebookEdit"];

/// `plainWord`: as is when it holds nothing the shell reads, else single-quoted.
pub fn plain_word(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_@%+=:,./-".contains(&b));
    if plain {
        word.to_owned()
    } else {
        shell_word(word)
    }
}

/// What a session starts with besides its agent: the profile's `agents` (LaunchDefaults) and its
/// own model and effort (SessionModel).
pub struct Launch<'a> {
    pub defaults: &'a Value,
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
    /// The folders a bot's Home that asks reads besides its own (bots/home/reads.rs); Claude Code's only.
    pub reads: Option<&'a [String]>,
}

/// `codexSandbox`: workspace-write for extra folders unless danger-full-access is configured, or the
/// company chose the sandbox.
fn codex_sandbox<'a>(codex: &'a Value, dirs: &[String]) -> Option<&'a str> {
    let sandbox = codex["sandbox"].as_str();
    if codex["managed"] != true && !dirs.is_empty() && sandbox != Some("danger-full-access") {
        Some("workspace-write")
    } else {
        sandbox
    }
}

/// `sandboxOverride`'s warning, when Codex gets workspace-write for its extra folders.
pub const SANDBOX_OVERRIDE_WARNING: &str = "Codex runs read-only in this profile; this session gets workspace-write so it can change the other projects";

/// `sandboxOverride`: whether a read-only Codex profile's sandbox is widened for `dirs`.
pub fn sandbox_override(agent: &str, defaults: &Value, dirs: &[String]) -> bool {
    let codex = &defaults["codex"];
    agent == "codex"
        && codex["bypass"] != true
        && codex["sandbox"] == "read-only"
        && codex_sandbox(codex, dirs) != Some("read-only")
}

/// Antigravity's settings, for one session, that make it ask before an edit and a command.
const ANTIGRAVITY_ASKS: &str = r#"{"agentMode":"","toolPermission":"request-review"}"#;

/// `launchFlags`: `defaultFlags` then `modelArgs`, one argument each.
pub fn launch_flags(
    agent: &str,
    launch: &Launch,
    mode: Option<&str>,
    dirs: &[String],
) -> Vec<String> {
    let d = launch.defaults;
    let mut flags: Vec<String> = Vec::new();
    match agent {
        "claude" => {
            if d["claude"]["skipPermissions"] == true && mode.is_none() {
                flags.push("--dangerously-skip-permissions".into());
            }
            // A bot's mode, or the one it had last (agents/permission_modes.rs); the session's own plan mode wins.
            if let Some(own) = d["claude"]["permissionMode"]
                .as_str()
                .filter(|_| mode.is_none())
            {
                flags.extend(["--permission-mode".into(), own.to_owned()]);
            }
        }
        "codex" => {
            let codex = &d["codex"];
            if codex["bypass"] == true {
                flags.push("--dangerously-bypass-approvals-and-sandbox".into());
            } else {
                let reviewer = codex["reviewer"].as_str();
                // --approve-for-me has a policy and a sandbox of its own, so the managed ones are
                // given one by one.
                let own = reviewer == Some(AUTO_REVIEW) && codex["managed"] != true;
                if own {
                    flags.push("--approve-for-me".into());
                } else if let Some(policy) = codex["approvalPolicy"].as_str() {
                    flags.push(format!("--ask-for-approval={policy}"));
                }
                // The person's own Codex settings may name the other reviewer.
                if let Some(reviewer) = reviewer.filter(|_| !own) {
                    flags.extend(["-c".into(), format!("approvals_reviewer={reviewer}")]);
                }
                // --approve-for-me brings workspace-write, and Codex refuses --sandbox beside it.
                if let Some(sandbox) = codex_sandbox(codex, dirs).filter(|_| !own) {
                    flags.push(format!("--sandbox={sandbox}"));
                }
                if only_reads(launch) {
                    flags.extend(
                        NO_WEB
                            .iter()
                            .flat_map(|set| ["-c".into(), (*set).to_owned()]),
                    );
                }
            }
        }
        _ => {
            let agy = &d["antigravity"];
            if agy["skipPermissions"] == true {
                flags.push("--dangerously-skip-permissions".into());
            }
            match agy["mode"].as_str().filter(|_| mode.is_none()) {
                // Its own default is auto, and `--mode` has no word for asking: the setting has.
                Some("default") => flags.push(format!("--settings={ANTIGRAVITY_ASKS}")),
                Some(configured) => flags.push(format!("--mode={configured}")),
                None => {}
            }
            if agy["sandbox"] == true {
                flags.push("--sandbox".into());
            }
        }
    }
    let model = launch.model.filter(|m| !m.is_empty());
    let effort = launch.effort.filter(|e| !e.is_empty());
    match agent {
        "claude" => {
            if let Some(m) = model {
                flags.extend(["--model".into(), m.to_owned()]);
            }
            if let Some(e) = effort {
                flags.extend(["--effort".into(), e.to_owned()]);
            }
        }
        "codex" => {
            if let Some(m) = model {
                flags.extend(["-m".into(), m.to_owned()]);
            }
            if let Some(e) = effort {
                flags.extend(["-c".into(), format!("model_reasoning_effort={e}")]);
            }
        }
        _ => {
            if let Some(m) = model {
                flags.push(format!("--model={m}"));
            }
            if let Some(e) = effort {
                flags.push(format!("--effort={e}"));
            }
        }
    }
    flags
}

/// `dangerousFlags`: the launch flags that turn off the agent's permission checks or sandbox.
pub fn dangerous_flags(agent: &str, defaults: &Value, mode: Option<&str>) -> Vec<String> {
    let launch = Launch {
        defaults,
        model: None,
        effort: None,
        reads: None,
    };
    launch_flags(agent, &launch, mode, &[])
        .into_iter()
        .filter(|f| {
            matches!(
                f.as_str(),
                "--dangerously-skip-permissions"
                    | "--dangerously-bypass-approvals-and-sandbox"
                    | "--sandbox=danger-full-access"
            )
        })
        .collect()
}

/// `addDirArgs`: `--add-dir=<path>` (Claude Code, Antigravity CLI) or `--add-dir <path>` (Codex).
fn add_dir_args(agent: &str, dirs: &[String]) -> Vec<String> {
    if agent == "codex" {
        dirs.iter()
            .flat_map(|d| ["--add-dir".to_owned(), d.clone()])
            .collect()
    } else {
        dirs.iter().map(|d| format!("--add-dir={d}")).collect()
    }
}

/// addDirArgs as shell words, each after a space.
fn add_dirs(agent: &str, dirs: &[String]) -> String {
    add_dir_args(agent, dirs)
        .iter()
        .map(|a| format!(" {}", shell_word(a)))
        .collect()
}

/// prs/review-guard.ts `reviewDeny`: a review session's Claude Code deny rules (REVIEW_DENY), the
/// PR writes it must leave to `mesa prs`; none for another agent (canPost) or session.
pub fn review_deny(agent: &str, review: Option<&Value>) -> Vec<String> {
    match review.is_some_and(crate::shared::formats::js_json::truthy) {
        true => deny(
            agent,
            &[
                "gh pr review",
                "gh pr comment",
                "gh pr merge",
                "gh api",
                "mesa prs finish",
                "mesa prs merge",
                "mesa prs resolve",
            ],
        ),
        false => Vec::new(),
    }
}

/// The deny rules of an advisor's sessions (bots/advisor/): a review's, and it never pushes.
/// shortcut: Codex has no such rules, and `git -C <dir> push` gets past these; the forge's branch
/// protection is what holds then.
pub fn advisor_deny(agent: &str) -> Vec<String> {
    deny(
        agent,
        &[
            "gh pr review",
            "gh pr comment",
            "gh pr merge",
            "gh pr edit",
            "gh pr close",
            "gh api",
            "mesa prs finish",
            "mesa prs merge",
            "mesa prs resolve",
            "git push",
        ],
    )
}

/// Claude Code's deny rules for the commands `prefixes` start and twg's writes to a pull request.
fn deny(agent: &str, prefixes: &[&str]) -> Vec<String> {
    if agent != "claude" {
        return Vec::new();
    }
    let mut prefixes: Vec<String> = prefixes.iter().map(|prefix| (*prefix).to_owned()).collect();
    // twg takes `bitbucket` or `bb`, and `pull-requests` or `prs`.
    for product in ["bitbucket", "bb"] {
        for noun in ["pull-requests", "prs"] {
            for write in [
                "approve",
                "merge",
                "decline",
                "request-changes",
                "comment create",
                "comment resolve",
                "comment reopen",
            ] {
                prefixes.push(format!("twg {product} {noun} {write}"));
            }
        }
    }
    prefixes.iter().map(|p| format!("Bash({p}:*)")).collect()
}

/// The adapters' `hostArgs`: what `mesa host` gives its agent as argv words (ADR-0029), Claude
/// Code's start flags without the session id or a goal, Codex's `app-server` `-c` overrides
/// (launch-flags.ts `codexServerOverrides`), Antigravity's `acp` flags, which has none for what
/// `acp_start` gives.
pub fn host_args(
    agent: &str,
    launch: &Launch,
    mode: Option<&str>,
    dirs: &[String],
    disallowed: &[String],
) -> Vec<String> {
    if agent == "codex" {
        let codex = &launch.defaults["codex"];
        let bypass = crate::shared::formats::js_json::truthy(&codex["bypass"]);
        let sandbox = if bypass {
            Some("danger-full-access")
        } else {
            codex_sandbox(codex, dirs)
        };
        let policy = if bypass {
            Some("never")
        } else {
            codex["approvalPolicy"].as_str()
        };
        let toml = |v: &str| crate::shared::formats::js_json::compact(&Value::from(v));
        let mut overrides = Vec::new();
        if let Some(policy) = policy.filter(|p| !p.is_empty()) {
            overrides.push(format!("approval_policy={}", toml(policy)));
        }
        if let Some(sandbox) = sandbox.filter(|s| !s.is_empty()) {
            overrides.push(format!("sandbox_mode={}", toml(sandbox)));
        }
        if let Some(reviewer) = codex["reviewer"].as_str() {
            overrides.push(format!("approvals_reviewer={}", toml(reviewer)));
        }
        if !dirs.is_empty() {
            let roots = crate::shared::formats::js_json::compact(&Value::from(dirs.to_vec()));
            overrides.push(format!("sandbox_workspace_write.writable_roots={roots}"));
        }
        if let Some(model) = launch.model.filter(|m| !m.is_empty()) {
            overrides.push(format!("model={}", toml(model)));
        }
        if let Some(effort) = launch.effort.filter(|e| !e.is_empty()) {
            overrides.push(format!("model_reasoning_effort={}", toml(effort)));
        }
        if only_reads(launch) {
            overrides.extend(NO_WEB.map(str::to_owned));
        }
        return overrides
            .into_iter()
            .flat_map(|o| ["-c".to_owned(), o])
            .collect();
    }
    if agent == "antigravity" {
        let own = &launch.defaults["antigravity"];
        let flags = [
            ("skipPermissions", "--dangerously-skip-permissions"),
            ("sandbox", "--sandbox"),
        ];
        let set = flags.into_iter().filter(|(key, _)| own[*key] == true);
        let mut args: Vec<String> = set.map(|(_, flag)| flag.to_owned()).collect();
        args.extend(add_dir_args(agent, dirs));
        return args;
    }
    let mut args = Vec::new();
    if mode.is_some() {
        args.extend(["--permission-mode".to_owned(), "plan".to_owned()]);
    }
    args.extend(launch_flags(agent, launch, mode, &[]));
    args.extend(disallowed_tools(launch, disallowed));
    args.push(claude_allow(launch));
    args.extend(add_dir_args(agent, dirs));
    args.extend(add_dir_args(agent, launch.reads.unwrap_or_default()));
    args
}

/// What Antigravity's ACP session is given once it is open, and what it runs unasked, which its
/// server takes no rule for.
pub fn acp_start(launch: &Launch, mode: Option<&str>) -> crate::agents::antigravity::acp::Start {
    let own = |v: Option<&str>| v.map(str::to_owned);
    crate::agents::antigravity::acp::Start {
        model: own(launch.model),
        effort: own(launch.effort),
        mode: own(mode.or(launch.defaults["antigravity"]["mode"].as_str())),
        unasked: unasked(launch),
        ..Default::default()
    }
}

fn flag_words(agent: &str, launch: &Launch, mode: Option<&str>, dirs: &[String]) -> String {
    launch_flags(agent, launch, mode, dirs)
        .iter()
        .map(|f| format!(" {}", plain_word(f)))
        .collect()
}

/// `goalWord`: the goal as one shell word after a space, or nothing.
fn goal_word(goal: Option<&str>) -> String {
    goal.map_or(String::new(), |g| format!(" {}", shell_word(g)))
}

/// What `startCommand` takes of the session.
pub struct Start<'a> {
    pub id: &'a str,
    pub logs: &'a str,
    pub agent_session_id: Option<&'a str>,
    pub goal: Option<&'a str>,
    pub mode: Option<&'a str>,
    /// Claude Code's deny rules (reviewDeny).
    pub disallowed: &'a [String],
    pub dirs: &'a [String],
}

/// `startCommand`: the command a session's window runs. Antigravity's log folder is made here
/// (prepareAntigravityLog), as core makes it; `None` when it cannot be.
pub fn start_command(agent: &str, launch: &Launch, s: &Start) -> Option<String> {
    let flags = |mode| flag_words(agent, launch, mode, s.dirs);
    Some(match agent {
        "antigravity" => {
            let log = format!("{}/{}.agy.log", s.logs, s.id);
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(Path::new(s.logs))
                .ok()?;
            let goal = s.goal.map_or(String::new(), |g| {
                format!(" --prompt-interactive {}", shell_word(g))
            });
            format!(
                "umask 077; exec agy --log-file {}{}{}{}{goal}",
                shell_word(&log),
                if s.mode.is_some() { " --mode=plan" } else { "" },
                flags(s.mode),
                add_dirs(agent, s.dirs)
            )
        }
        "codex" => format!(
            "codex --no-daemon{}{}{}{}",
            terminal_identity(),
            flags(None),
            add_dirs(agent, s.dirs),
            s.goal
                .map_or(String::new(), |g| format!(" --{}", goal_word(Some(g))))
        ),
        _ => {
            let deny = claude_deny(launch, s.disallowed);
            format!(
                "claude --session-id {}{}{}{deny} {}{}{}{}",
                s.agent_session_id?,
                if s.mode.is_some() {
                    " --permission-mode plan"
                } else {
                    ""
                },
                flags(s.mode),
                shell_word(&claude_allow(launch)),
                add_dirs(agent, s.dirs),
                add_dirs(agent, launch.reads.unwrap_or_default()),
                // Never a flag: it would get round what the settings and the company allow.
                match s.goal {
                    Some(goal) if goal.starts_with('-') => format!(" --{}", goal_word(s.goal)),
                    _ => goal_word(s.goal),
                }
            )
        }
    })
}

/// What a resume's command (the adapters' `resume`) takes of the session: its conversation, the
/// window's id (Antigravity's log) and folder (Codex's -C).
pub struct Resume<'a> {
    pub id: &'a str,
    pub logs: &'a str,
    pub conversation: &'a str,
    pub folder: &'a str,
    pub mode: Option<&'a str>,
    pub dirs: &'a [String],
    /// Claude Code's deny rules (a review's, reviewDeny).
    pub disallowed: &'a [String],
}

/// The deny rules `disallowed`, those of the folders a Home reads and those of a bot that only
/// reads, as one argument; none without any.
fn disallowed_tools(launch: &Launch, disallowed: &[String]) -> Option<String> {
    let mut rules = disallowed.to_vec();
    if only_reads(launch) {
        rules.extend(EDIT_TOOLS.map(str::to_owned));
    }
    // Secrets are closed to one that only reads, whatever folders it has.
    let folders = launch.reads.or(only_reads(launch).then_some(&[]));
    rules.extend(
        folders
            .map(crate::bots::home::reads::denied)
            .unwrap_or_default(),
    );
    (!rules.is_empty()).then(|| format!("--disallowedTools={}", rules.join(",")))
}

/// agents.ts `claudeDeny`: the deny rules as one shell word, none without any.
pub(crate) fn claude_deny(launch: &Launch, disallowed: &[String]) -> String {
    disallowed_tools(launch, disallowed)
        .map_or(String::new(), |rules| format!(" {}", shell_word(&rules)))
}

/// The adapters' `resume`: the command that reopens conversation `r`;
/// `None` when Antigravity's log folder cannot be made (prepareAntigravityLog).
pub fn resume_command(agent: &str, launch: &Launch, r: &Resume) -> Option<String> {
    let plan = |words: &'static str| if r.mode.is_some() { words } else { "" };
    Some(match agent {
        "antigravity" => {
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(Path::new(r.logs))
                .ok()?;
            format!(
                "umask 077; exec agy --log-file {} --conversation {}{}{}{}",
                shell_word(&format!("{}/{}.agy.log", r.logs, r.id)),
                shell_word(r.conversation),
                plan(" --mode=plan"),
                flag_words(agent, launch, r.mode, &[]),
                add_dirs(agent, r.dirs)
            )
        }
        "codex" => format!(
            "codex --no-daemon{}{} resume {} -C {}{}",
            terminal_identity(),
            flag_words(agent, launch, None, r.dirs),
            shell_word(r.conversation),
            shell_word(r.folder),
            add_dirs(agent, r.dirs)
        ),
        _ => format!(
            "claude --resume {}{}{}{} {}{}{}",
            r.conversation,
            plan(" --permission-mode plan"),
            flag_words(agent, launch, r.mode, &[]),
            claude_deny(launch, r.disallowed),
            shell_word(&claude_allow(launch)),
            add_dirs(agent, r.dirs),
            add_dirs(agent, launch.reads.unwrap_or_default())
        ),
    })
}

use std::os::unix::fs::DirBuilderExt;

/// The efforts `agent` takes.
pub(crate) fn efforts(agent: &str) -> &'static [&'static str] {
    match agent {
        "claude" => &["low", "medium", "high", "xhigh", "max"],
        "codex" => &["minimal", "low", "medium", "high", "xhigh"],
        _ => &crate::agents::antigravity::lines::EFFORTS,
    }
}

/// `requireSessionModel`: a model or effort the agent cannot start with, as core words it.
pub fn session_model_refusal(
    agent: &str,
    model: Option<&str>,
    effort: Option<&str>,
) -> Option<String> {
    if model.is_none() && effort.is_none() {
        return None;
    }
    if binary(agent).is_none() {
        return Some(format!("{agent} takes no --model or --effort"));
    }
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    if let Some(m) = model {
        let ok = m.bytes().next().is_some_and(word)
            && m.bytes().all(|b| word(b) || b".:/@[]-".contains(&b));
        if !ok {
            return Some(format!(
                "--model is one model name, not {}",
                serde_json::to_string(m).ok()?
            ));
        }
        // CLAUDE_MODEL: /^(claude|opus|sonnet|haiku|fable)\b/
        let claude = ["claude", "opus", "sonnet", "haiku", "fable"]
            .iter()
            .any(|p| m.starts_with(p) && !m.as_bytes().get(p.len()).is_some_and(|b| word(*b)));
        if agent == "codex" && claude {
            return Some(format!(
                "codex runs no Claude model such as {m}; pick a Codex model"
            ));
        }
        // It may offer one by its full id, on some accounts, but not by Claude Code's aliases.
        if agent == "antigravity" && claude && !m.starts_with("claude-") {
            return Some(format!(
                "antigravity has no model {m}; mesa agents models lists what it runs"
            ));
        }
    }
    let levels = efforts(agent);
    match effort {
        Some(e) if !levels.contains(&e) => Some(format!(
            "{agent} --effort is one of {}, not {e}",
            levels.join(", ")
        )),
        _ => None,
    }
}

/// `requireGoalCommandRuns`: a goal opening `/goal` whose condition is too long to run.
pub fn goal_command_refusal(goal: Option<&str>, agent: &str) -> Option<String> {
    // goalCondition: /^\/goal(?:\s([\s\S]*))?$/, every line after it, trimmed.
    let rest = goal?.strip_prefix("/goal")?;
    let condition = match rest.chars().next() {
        None => "",
        Some(c) if crate::shared::formats::schema::is_js_space(c) => &rest[c.len_utf8()..],
        Some(_) => return None,
    };
    let length = crate::shared::formats::schema::js_trim(condition)
        .encode_utf16()
        .count();
    (length > 4000).then(|| {
        format!(
            "the /goal condition is {length} characters, over the 4000 {} takes: shorten it, or keep the long part in a file the goal names",
            label(agent)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn claude_command_quotes_the_goal() {
        let defaults = json!({"claude": {"skipPermissions": true}, "codex": {}, "antigravity": {}});
        let launch = Launch {
            defaults: &defaults,
            model: Some("opus"),
            effort: None,
            reads: None,
        };
        let s = Start {
            id: "x",
            logs: "/l",
            agent_session_id: Some("u"),
            goal: Some("it's"),
            mode: None,
            disallowed: &[],
            dirs: &[],
        };
        let c = start_command("claude", &launch, &s).unwrap();
        assert!(c.starts_with("claude --session-id u --dangerously-skip-permissions --model opus '--allowedTools=Bash(mesa vault context:*),"));
        assert!(c.ends_with(" 'it'\\''s'"));
        let goal = Some("--dangerously-skip-permissions");
        let c = start_command("claude", &launch, &Start { goal, ..s }).unwrap();
        assert!(
            c.ends_with(" -- --dangerously-skip-permissions")
                || c.ends_with(" -- '--dangerously-skip-permissions'")
        );
    }

    #[test]
    fn a_review_session_never_finishes_the_review() {
        let review = json!({"pr": 12});
        let finish = "Bash(mesa prs finish:*)".to_owned();
        assert!(review_deny("claude", Some(&review)).contains(&finish));
        assert!(advisor_deny("claude").contains(&finish));
        assert!(!review_deny("claude", None).contains(&finish));
    }

    #[test]
    fn a_home_reads_its_folders_and_edits_none_of_them() {
        let bot = crate::agents::permission_modes::session_defaults(&json!({}), Some("ask"));
        let folders = ["/srv/reef".to_owned()];
        let launch = Launch {
            defaults: &bot,
            model: None,
            effort: None,
            reads: Some(&folders),
        };
        let resume = Resume {
            id: "x",
            logs: "/nowhere",
            conversation: "u",
            folder: "/srv",
            mode: None,
            dirs: &[],
            disallowed: &[],
        };
        let hosted = host_args("claude", &launch, None, &[], &[]).join(" ");
        let resumed = resume_command("claude", &launch, &resume).unwrap();
        for line in [hosted, resumed] {
            assert!(line.contains("--add-dir=/srv/reef"), "{line}");
            assert!(line.contains("Read(//**/.env*)"), "{line}");
            assert!(line.contains("Edit(//srv/reef/**)"), "{line}");
        }
        // Codex reads every folder in its sandbox, and an extra one is one it may write.
        let codex = resume_command("codex", &launch, &resume).unwrap();
        assert!(codex.contains("--sandbox=read-only"), "{codex}");
        assert!(!codex.contains("--add-dir"), "{codex}");
    }

    #[test]
    fn a_bot_that_only_reads_has_no_tool_that_edits() {
        let denied = |mode| {
            let defaults = crate::agents::permission_modes::session_defaults(
                &json!({"claude": {}, "codex": {}, "antigravity": {}}),
                Some(mode),
            );
            let launch = Launch {
                defaults: &defaults,
                model: None,
                effort: None,
                reads: None,
            };
            disallowed_tools(&launch, &[])
        };
        assert_eq!(denied("ask"), None);
        let read = denied("read").unwrap();
        assert!(read.starts_with("--disallowedTools=Edit,Write,NotebookEdit,Read(//**/.env*)"));
    }

    #[test]
    fn models_are_checked() {
        assert_eq!(
            session_model_refusal("codex", Some("opus-4"), None).unwrap(),
            "codex runs no Claude model such as opus-4; pick a Codex model"
        );
        assert!(session_model_refusal("codex", Some("opusx"), None).is_none());
        assert!(
            session_model_refusal("claude", Some("-x"), None)
                .unwrap()
                .contains("\"-x\"")
        );
        assert!(session_model_refusal("antigravity", Some("opus"), None).is_some());
        assert!(session_model_refusal("antigravity", Some("gemini-helium"), Some("max")).is_some());
        assert!(
            session_model_refusal("antigravity", Some("gemini-helium"), Some("xhigh")).is_none()
        );
        assert!(goal_command_refusal(Some("/goal x"), "antigravity").is_none());
    }
}
