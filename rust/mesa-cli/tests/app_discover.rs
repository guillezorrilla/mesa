//! The app cases of `mesa discover` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::{Live, case};

#[test]
fn discover_adopt_file_text() {
    case(
        "discover-adopt-file-text",
        &["discover", "adopt", "/etc/hosts"],
        3,
    );
}

#[test]
fn discover_adopt_help() {
    case("discover-adopt-help", &["discover", "adopt", "--help"], 0);
}

#[test]
fn discover_adopt_json() {
    case(
        "discover-adopt-json",
        &["discover", "adopt", "README.md", "--json"],
        3,
    );
}

#[test]
fn discover_days_json() {
    case(
        "discover-days-json",
        &["discover", "--days", "7", "--json"],
        0,
    );
}

#[test]
fn discover_days_range_json() {
    case(
        "discover-days-range-json",
        &["discover", "--days", "0", "--json"],
        2,
    );
}

#[test]
fn discover_days_word_json() {
    case(
        "discover-days-word-json",
        &["discover", "--days", "week", "--json"],
        2,
    );
}

#[test]
fn discover_help() {
    case("discover-help", &["discover", "--help"], 0);
}

#[test]
fn discover_json() {
    case("discover-json", &["discover", "--json"], 0);
}

#[test]
fn example_002_discover() {
    case("example-002-discover", &["discover"], 0);
}

/// `discover adopt <folder> --ids <id> --live`: a Claude Code conversation running outside Mesa
/// (a listing from a scripted `claude agents`, its pid a sleep this test owns) reopened in a Mesa
/// window with `claude --resume`, and, as it launched with permission checks off, the guardrail
/// receipt it writes.
#[test]
fn discover_adopt_live_reopens_a_running_session_with_its_receipt() {
    let live = Live::new();
    let mut running = std::process::Command::new("/bin/sleep")
        .arg("30")
        .spawn()
        .unwrap();
    let project = live.home.join("code/lantern-cove");
    let sid = "7d1e2f30-1111-4c2d-9e8f-0a1b2c3d4e5f";
    let listing = serde_json::json!([{"sessionId": sid, "cwd": project, "pid": running.id(),
        "startedAt": 1_767_261_600_000u64, "state": "working"}]);
    live.write("claude-agents.json", &listing.to_string());
    live.tool(
        "claude",
        "[ \"$1\" = agents ] && { cat \"$HOME/claude-agents.json\"; exit 0; }\nprintf '%s|' \"$@\" >> \"$HOME/claude-args\"; echo >> \"$HOME/claude-args\"\n",
    );
    live.json(
        &[
            "config",
            "set",
            "agents.claude.skipPermissions",
            "true",
            "--json",
        ],
        &[],
    );
    let path = project.to_str().unwrap();
    let adopted = live.json(
        &["discover", "adopt", path, "--ids", sid, "--live", "--json"],
        &[],
    );
    let _ = running.kill();
    let _ = running.wait();
    let data = &adopted["data"];
    assert_eq!(
        (&data["adopted"], &data["failed"]),
        (&serde_json::json!([]), &serde_json::json!([])),
        "{adopted}"
    );
    let reopened = &data["reopened"][0];
    assert_eq!(
        (&reopened["agentSessionId"], &reopened["agent"]),
        (&sid.into(), &"claude".into())
    );
    let id = reopened["id"].as_str().unwrap();
    let record: serde_json::Value =
        serde_json::from_str(&live.read(&format!(".mesa/default/sessions/{id}.json"))).unwrap();
    assert_eq!(
        (&record["agentSessionId"], &record["adopted"]),
        (&sid.into(), &true.into())
    );
    let receipt = live.read(&format!(
        "vault/{}",
        data["receipt"]["path"].as_str().unwrap()
    ));
    assert!(
        receipt.contains("Adopted 1 session on lantern-cove"),
        "{receipt}"
    );
    assert!(
        receipt.contains("--dangerously-skip-permissions"),
        "{receipt}"
    );
    // The window's claude starts in the case's tmux, a moment after the command answers.
    // The fake claude also answers --version first, so wait for the resume call itself.
    let args = live.home.join("claude-args");
    let since = std::time::Instant::now();
    let mut started = String::new();
    while since.elapsed().as_secs() < 20 {
        started = std::fs::read_to_string(&args).unwrap_or_default();
        if started.contains("--resume") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        started.contains(&format!("--resume|{sid}|--dangerously-skip-permissions|")),
        "{started}"
    );
}

/// A conversation only taken in never ran in Mesa, so a launch's restore leaves it closed.
#[test]
fn a_conversation_only_recorded_is_not_one_a_restart_ended() {
    let live = Live::new();
    let project = live.home.join("code/lantern-cove");
    let sid = "7d1e2f30-2222-4c2d-9e8f-0a1b2c3d4e5f";
    live.tool("claude", "[ \"$1\" = agents ] && echo '[]'; exit 0\n");
    // Booted long ago, so an exit with no status of its own would count as a restart's.
    live.tool("sysctl", "echo '{ sec = 1700000000, usec = 0 }'\n");
    live.write(
        &format!(".claude/projects/lantern-cove/{sid}.jsonl"),
        &format!(
            "{}\n",
            serde_json::json!({"type": "user", "sessionId": sid, "cwd": project,
                "timestamp": "2026-12-01T10:00:00.000Z",
                "message": {"role": "user", "content": "Chart the cove"}})
        ),
    );
    let path = project.to_str().unwrap();
    let adopted = live.json(&["discover", "adopt", path, "--ids", sid, "--json"], &[]);
    assert_eq!(
        adopted["data"]["adopted"][0]["agentSessionId"], sid,
        "{adopted}"
    );
    let restored = live.json(&["resume", "--all", "--interrupted", "--json"], &[]);
    assert_eq!(
        restored["data"]["items"],
        serde_json::json!([]),
        "{restored}"
    );
    let asked = live.json(&["resume", "--all", "--json"], &[]);
    assert_eq!(asked["data"]["items"][0]["ok"], true, "{asked}");
}
