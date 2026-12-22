//! What the Managed config says of agents: which may start, the flags none may carry, and what a
//! refused one leaves behind (ADR-0042).
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::bots::{self, CLAUDE, refused};
use serde_json::{Value, json};

/// A codex that keeps its argv by session, then takes what is typed.
const CODEX: &str = r#"case "$1" in
  --version) echo 'codex-cli 0.150.0'; exit 0 ;;
esac
printf '%s\n' "$@" > "$HOME/argv-$MESA_SESSION_ID"
exec cat > "$HOME/typed-$MESA_SESSION_ID"
"#;

/// A home with a claude and a codex, its profile asking for `agents`.
fn home(agents: &str) -> Live {
    let live = Live::new();
    live.tool("claude", CLAUDE);
    live.tool("codex", CODEX);
    live.json(&["config", "set", "agents", agents, "--json"], &[]);
    live
}

fn open(live: &Live, args: &[&str]) -> String {
    let all = [
        &["open", "lantern-cove", "--goal", "Read the tide."],
        args,
        &["--json"],
    ]
    .concat();
    let data = live.json(&all, &[])["data"].clone();
    let id = data["id"].as_str().or(data["session"]["id"].as_str());
    id.unwrap().to_owned()
}

/// The words session `id`'s agent started with, one a line.
fn argv(live: &Live, id: &str) -> String {
    bots::started(live, id);
    live.read(&format!("argv-{id}"))
}

fn blocked(live: &Live) -> Vec<Value> {
    let said = live.json(&["receipts", "--kind", "guardrail", "--json"], &[])["data"].clone();
    let all = said
        .as_array()
        .or(said["receipts"].as_array())
        .unwrap()
        .clone();
    all.into_iter()
        .filter(|r| r["receipt"]["status"] == "blocked")
        .collect()
}

#[test]
fn an_agent_that_is_not_allowed_starts_nowhere_and_leaves_a_receipt() {
    let live = home("{}");
    let conversation = "36c173f2-803e-4845-bd97-a032b37c6d6d";
    live.session("cdx00001", json!({"agent": "codex", "agentSessionId": conversation, "endedAt": "2026-01-01T11:00:00.000Z", "lastState": {"state": "done", "confidence": 1, "at": "2026-01-01T11:00:00.000Z", "source": "hook"}}));
    live.session("cld00001", json!({}));
    let outside = "11111111-2222-4333-8444-555555555555";
    let folder = live.home.join("code/lantern-cove").display().to_string();
    let first = json!({"timestamp": "2026-01-01T10:00:00.000Z", "type": "session_meta", "payload": {"id": outside, "timestamp": "2026-01-01T10:00:00.000Z", "cwd": folder, "originator": "codex-tui", "source": "cli"}});
    let rollout = format!(".codex/sessions/2026/01/01/rollout-2026-01-01T10-00-00-{outside}.jsonl");
    live.write(&rollout, &format!("{first}\n"));
    let rule = "{name: tide, project: lantern-cove, when: cron, cron: '* * * * *', run: open, goal: Read the tide., agent: codex, guardrail: allow}";
    live.json(&["automations", "add", rule, "--json"], &[]);
    live.managed(json!({"agents": {"allowed": ["claude"]}}));
    let goal = ["--goal", "Read the tide."];
    let mut left = 0;
    for args in [
        &[&["open", "lantern-cove", "--agent", "codex"][..], &goal].concat()[..],
        &[
            &["open", "lantern-cove", "--agent", "antigravity"][..],
            &goal,
        ]
        .concat(),
        &[
            &[
                "open",
                "lantern-cove",
                "--agent",
                "codex",
                "--after",
                "cld00001",
            ][..],
            &goal,
        ]
        .concat(),
        &["resume", "cdx00001"],
        &["fork", "cdx00001"],
        &["adopt", outside, "--project", "lantern-cove"],
        &["adopt", outside, "--project", "lantern-cove", "--no-resume"],
        &["swap", "cld00001", "codex"],
        &[
            "run",
            "mesa-vault",
            "--project",
            "lantern-cove",
            "--agent",
            "codex",
        ],
    ] {
        let (code, message) = refused(&live, args, &[]);
        assert_eq!(code, "managed_blocked", "{args:?}: {message}");
        assert!(
            message.ends_with("is not allowed by your company"),
            "{message}"
        );
        assert!(
            message.contains("(codex)") || message.contains("(antigravity)"),
            "{message}"
        );
        let kept = blocked(&live).len();
        assert_eq!(kept, left + 1, "{args:?}");
        left = kept;
    }
    bots::scheduled(&live);
    let ran = bots::tick(&live);
    assert!(
        ran.to_string()
            .contains("Codex (codex) is not allowed by your company"),
        "{ran}"
    );
    assert_eq!(blocked(&live).len(), left + 1);
}

#[test]
fn a_queued_start_that_is_refused_leaves_a_receipt() {
    let live = home("{}");
    let first = open(&live, &[]);
    bots::started(&live, &first);
    let next = open(&live, &["--agent", "codex", "--after", &first]);
    live.managed(json!({"agents": {"allowed": ["claude"]}}));
    live.json(&["stop", &first, "--json"], &[]);
    let shown = live.json(&["show", &next, "--json"], &[]).to_string();
    assert!(shown.contains("\"failed\""), "{shown}");
    assert_eq!(blocked(&live).len(), 1);
}

#[test]
fn a_forbidden_flag_is_on_no_launch() {
    let live = home(
        "{claude: {skipPermissions: true}, codex: {bypass: true, sandbox: danger-full-access, approvalPolicy: never}}",
    );
    let before = [open(&live, &[]), open(&live, &["--agent", "codex"])];
    assert!(argv(&live, &before[0]).contains("--dangerously-skip-permissions"));
    assert!(argv(&live, &before[1]).contains("--dangerously-bypass-approvals-and-sandbox"));
    live.managed(json!({"agents": {
        "claude": {"skipPermissions": false}, "codex": {"bypass": false},
        "antigravity": {"skipPermissions": false},
    }}));
    let after = [open(&live, &[]), open(&live, &["--agent", "codex"])];
    for id in &after {
        let argv = argv(&live, id);
        assert!(!argv.contains("dangerously"), "{argv}");
        assert!(!argv.contains("danger-full-access"), "{argv}");
    }
    // The one that ran with it does not come back with it.
    live.json(&["stop", &before[0], "--json"], &[]);
    let back = live.json(&["resume", &before[0], "--json"], &[])["data"].to_string();
    let argvs = std::fs::read_dir(&live.home).unwrap().flatten();
    let names = argvs.map(|f| f.file_name().to_string_lossy().into_owned());
    let known = |id: &str| before.iter().chain(&after).any(|k| k == id);
    let mut ids = names.filter_map(|n| Some(n.strip_prefix("argv-")?.to_owned()));
    let resumed = ids
        .find(|id| !known(id) && back.contains(id.as_str()))
        .unwrap_or(back);
    let resumed = argv(&live, &resumed);
    assert!(resumed.contains("--resume"), "{resumed}");
    assert!(!resumed.contains("dangerously"), "{resumed}");
}

#[test]
fn codex_runs_with_the_managed_policy_and_sandbox() {
    let live = home("{codex: {bypass: true}}");
    live.managed(json!({"agents": {"codex": {
        "sandbox": "read-only", "approvalPolicy": "on-request",
    }}}));
    let argv = argv(&live, &open(&live, &["--agent", "codex"]));
    assert!(argv.contains("--sandbox=read-only"), "{argv}");
    assert!(argv.contains("--ask-for-approval=on-request"), "{argv}");
}

#[test]
fn a_mode_that_needs_a_forbidden_flag_is_refused() {
    let live = home("{}");
    let chat = open(&live, &["--view", "structured"]);
    bots::started(&live, &chat);
    live.managed(json!({"agents": {"claude": {"skipPermissions": false}}}));
    let (code, message) = refused(
        &live,
        &["sessions", "mode", &chat, "bypassPermissions"],
        &[],
    );
    assert_eq!(code, "managed_blocked", "{message}");
    assert!(
        message.contains("bypassPermissions is turned off by your company"),
        "{message}"
    );
    let mode = [
        "config",
        "set",
        "run.permissionMode",
        "bypassPermissions",
        "--json",
    ];
    live.json(&mode, &[]);
    let run = ["run", "mesa-vault", "--project", "lantern-cove"];
    let (code, message) = refused(&live, &run, &[]);
    assert_eq!(code, "managed_blocked", "{message}");
}

#[test]
fn every_project_is_strict_when_the_company_says_so() {
    let live = Live::new();
    let check = [
        "guardrail",
        "check",
        "Read the tide.",
        "--project",
        "lantern-cove",
        "--json",
    ];
    assert_eq!(live.json(&check, &[])["data"]["verdict"], "allow");
    live.managed(json!({"guardrail": "strict"}));
    let said = live.json(&check, &[])["data"].clone();
    assert_eq!(said["verdict"], "ask");
    assert_eq!(said["reason"], "project lantern-cove has guardrail: strict");
}

#[test]
fn doctor_lists_the_running_sessions_it_would_refuse() {
    let live = home("{}");
    let id = open(&live, &["--agent", "codex"]);
    bots::started(&live, &id);
    live.managed(json!({"agents": {"allowed": ["claude"]}}));
    assert!(
        live.json(&["sessions", "--json"], &[])
            .to_string()
            .contains(&id)
    );
    let said = live.said(&["doctor", "--json"], "", &[]);
    let checks = said["data"]["checks"].as_array().unwrap();
    let row = checks.iter().find(|c| c["name"] == "managed").unwrap();
    let listed = row["sessions"].as_array().unwrap();
    assert_eq!((listed.len(), &listed[0]["session"]), (1, &json!(id)));
}
