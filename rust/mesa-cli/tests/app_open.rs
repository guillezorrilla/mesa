//! The app cases of `mesa open` (tests/cases), each run by tests/common.

use crate::common;

use common::{Live, case};

#[test]
fn example_003_open() {
    case(
        "example-003-open",
        &["open", "my-app", "--goal", "Fix the flaky login test"],
        7,
    );
}

#[test]
fn example_004_open() {
    case(
        "example-004-open",
        &["open", "my-app", "--from", "ENG-123", "--as", "goal"],
        3,
    );
}

#[test]
fn example_005_open() {
    case(
        "example-005-open",
        &["open", "my-api", "--with", "my-web", "--worktree"],
        3,
    );
}

#[test]
fn example_023_open() {
    case(
        "example-023-open",
        &[
            "open",
            "lantern-cove",
            "--goal",
            "Fix the flaky tide-table test, then open a PR",
            "--branch",
            "fix/tide-flake",
        ],
        7,
    );
}

#[test]
fn example_042_open() {
    case(
        "example-042-open",
        &[
            "open",
            "lantern-cove",
            "--after",
            "b2c3d4e5",
            "--goal",
            "Review the PR b2c3d4e5 opened",
            "--branch",
            "review/tide-flake",
        ],
        3,
    );
}

#[test]
fn open_after_none_json() {
    case(
        "open-after-none-json",
        &["open", "lantern-cove", "--after", "zzzz9999", "--json"],
        3,
    );
}

#[test]
fn open_attach_json() {
    case(
        "open-attach-json",
        &["open", "lantern-cove", "--attach", "--json"],
        2,
    );
}

#[test]
fn open_attach_text() {
    case(
        "open-attach-text",
        &["open", "lantern-cove", "--attach", "--goal", "x"],
        2,
    );
}

#[test]
fn open_background_codex_json() {
    case(
        "open-background-codex-json",
        &[
            "open",
            "lantern-cove",
            "--background",
            "--agent",
            "codex",
            "--json",
        ],
        7,
    );
}

#[test]
fn open_both_json() {
    case(
        "open-both-json",
        &[
            "open",
            "lantern-cove",
            "--worktree",
            "a",
            "--branch",
            "b",
            "--json",
        ],
        2,
    );
}

#[test]
fn open_checkout_missing_json() {
    case(
        "open-checkout-missing-json",
        &[
            "open",
            "lantern-cove",
            "--checkout",
            "nowhere",
            "--goal",
            "x",
            "--json",
        ],
        3,
    );
}

#[test]
fn open_checkout_not_worktree_json() {
    case(
        "open-checkout-not-worktree-json",
        &["open", "lantern-cove", "--checkout", ".", "--json"],
        2,
    );
}

#[test]
fn open_empty_goal_text() {
    case(
        "open-empty-goal-text",
        &["open", "lantern-cove", "--goal", " "],
        2,
    );
}

#[test]
fn open_from_worktree_json() {
    case(
        "open-from-worktree-json",
        &[
            "open",
            "my-app",
            "--from",
            "ENG-123",
            "--worktree",
            "--json",
        ],
        3,
    );
}

#[test]
fn open_help() {
    case("open-help", &["open", "--help"], 0);
}

#[test]
fn open_json() {
    case("open-json", &["open", "--json"], 2);
}

#[test]
fn open_parent_none_json() {
    case(
        "open-parent-none-json",
        &["open", "lantern-cove", "--parent", "abcd1234", "--json"],
        3,
    );
}

#[test]
fn open_terminal_goal_json() {
    case(
        "open-terminal-goal-json",
        &[
            "open",
            "lantern-cove",
            "--terminal",
            "--goal",
            "g",
            "--json",
        ],
        2,
    );
}

#[test]
fn open_unknown_text() {
    case("open-unknown-text", &["open", "nowhere"], 3);
}

#[test]
fn open_with_self_json() {
    case(
        "open-with-self-json",
        &["open", "lantern-cove", "--with", "lantern-cove", "--json"],
        7,
    );
}

/// `open <project> --from <link>` for an item not imported yet: the page fetched (from a server
/// on 127.0.0.1 through MESA_TEST_BASE_URL, curl let through only there), its snapshot kept, one
/// import-notes run (a scripted claude) landing its note, then the session started from it.
#[test]
fn open_from_a_link_imports_it_with_notes_first() {
    let live = Live::new();
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.local_addr().unwrap());
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let heard = asked.clone();
    std::thread::spawn(move || {
        use std::io::{BufRead, Write};
        for stream in server.incoming() {
            let mut stream = stream.unwrap();
            let mut line = String::new();
            std::io::BufReader::new(&stream)
                .read_line(&mut line)
                .unwrap();
            heard.lock().unwrap().push(line.trim_end().to_owned());
            let body = "<html><head><title>Tide alarms</title></head><body><article><h1>Tide alarms</h1><p>Ring a bell an hour before high tide, every day, for each harbour the keeper follows.</p></article></body></html>";
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    live.tool(
        "curl",
        "config=$(cat)\ncase \"$config\" in\n  'url = \"http://127.0.0.1:'*) printf '%s\\n' \"$config\" | /usr/bin/curl --noproxy '*' -K - ;;\n  *) echo 'fake curl: 127.0.0.1 only' >&2; exit 97 ;;\nesac\n",
    );
    // The Write notes run is `claude -p /import-notes ... --session-id <id>`; the session's own
    // claude, started in the case's tmux, ends at once.
    live.tool(
        "claude",
        r#"printf '%s|' "$@" >> "$HOME/claude-args"; echo >> "$HOME/claude-args"
[ "$1" = -p ] || exit 0
test -f .claude/skills/obsidian-markdown/SKILL.md || exit 1
note='<!-- note: wiki/notes/tide-alarms.md -->\n# Tide alarms\n\nA bell rings an hour before high tide.'
printf '{"type":"result","subtype":"success","is_error":false,"result":"%s","session_id":"%s","duration_ms":5}\n' "$note" "$4"
"#,
    );
    let opened = live.json(
        &[
            "open",
            "lantern-cove",
            "--from",
            "https://docs.example.com/tide",
            "--json",
        ],
        &[("MESA_TEST_BASE_URL", &base)],
    );
    let data = &opened["data"];
    assert_eq!(
        data["from"],
        serde_json::json!({"source": "web", "id": "docs-example-com-tide", "title": "Tide alarms"}),
        "{opened}"
    );
    assert!(data.get("warning").is_none(), "{opened}");
    let goal = data["goal"].as_str().unwrap();
    assert!(
        goal.starts_with(
            "Work on the imported web page Tide alarms\nSource: https://docs.example.com/tide\n"
        ),
        "{goal}"
    );
    assert_eq!(
        *asked.lock().unwrap(),
        ["GET /docs.example.com/tide HTTP/1.1"]
    );
    let snapshots = live.home.join("vault/raw/web/docs-example-com-tide");
    let snapshot = std::fs::read_dir(&snapshots)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert!(
        std::fs::read_to_string(snapshot)
            .unwrap()
            .contains("Ring a bell an hour before high tide")
    );
    assert!(
        live.read("vault/wiki/notes/tide-alarms.md")
            .contains("A bell rings an hour before high tide.")
    );
    assert!(live.read("vault/index.md").contains("tide-alarms"));
    let runs = live.read("claude-args");
    assert!(
        runs.lines()
            .any(|l| l.starts_with("-p|/import-notes raw/web/docs-example-com-tide/")),
        "{runs}"
    );
}

#[test]
fn api_ask_moves_the_same_session_to_projects() {
    let live = Live::new();
    live.tool("claude", "exit 0\n");
    let opened = live.json(
        &[
            "open",
            "--general",
            "--no-parent",
            "--agent",
            "claude",
            "--goal",
            "Explain this request.",
            "--api-ask",
            "--json",
        ],
        &[],
    );
    let row = &opened["data"];
    assert_eq!(row["apiAsk"], true, "{opened}");
    let id = row["id"].as_str().unwrap();
    live.json(&["stop", id, "--json"], &[]);
    let resumed = live.json(&["resume", id, "--json"], &[]);
    let resumed_id = common::bots::opened(&resumed["data"]);
    let id = resumed_id.as_str();
    let current = live.json(&["show", id, "--json"], &[]);
    assert_eq!(current["data"]["apiAsk"], true, "{current}");
    let moved = live.json(&["api", "extract", "--json", "--", id], &[]);
    assert_eq!(moved["data"]["id"], id, "{moved}");
    assert_eq!(moved["data"]["goal"], row["goal"]);
    assert_eq!(moved["data"]["agentSessionId"], row["agentSessionId"]);
    assert!(moved["data"].get("apiAsk").is_none());
}
