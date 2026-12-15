//! The app cases of `mesa bots` (ADR-0039), in the case's home with its vault and fake agents.
#![cfg(debug_assertions)]

mod common;

use common::{Live, case};
use serde_json::{Value, json};

const FILE: &str = ".mesa/default/bots.yaml";
const NOTE: &str = "vault/bots/scout.md";

#[test]
fn bots_create_help() {
    case("bots-create-help", &["bots", "create", "--help"], 0);
}

#[test]
fn bots_set_help() {
    case("bots-set-help", &["bots", "set", "--help"], 0);
}

/// The bot `scout` on lantern-cove, with a purpose.
fn scout(live: &Live) -> Value {
    let purpose = "Watch the tide tables.";
    let args = [
        "bots",
        "create",
        "scout",
        "--project",
        "lantern-cove",
        "--purpose",
        purpose,
        "--json",
    ];
    live.json(&args, &[])["data"].clone()
}

/// `mesa <args> --json` that must fail: its code and message.
fn refused(live: &Live, args: &[&str], env: &[(&str, &str)]) -> (String, String) {
    let args = [args, &["--json"]].concat();
    let (status, out, err) = live.run(&args, "", env);
    assert_ne!(status, Some(0), "mesa {args:?}: {out}");
    let said: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}"));
    let text = |key: &str| said["error"][key].as_str().unwrap().to_owned();
    (text("code"), text("message"))
}

#[test]
fn bots_list_is_empty_with_no_file_and_makes_none() {
    let live = Live::new();
    assert_eq!(
        live.json(&["bots", "list", "--json"], &[])["data"],
        json!([])
    );
    assert!(!live.home.join(FILE).exists());
    assert!(!live.home.join("vault/bots").exists());
}

#[test]
fn bots_create_writes_the_record_and_its_note() {
    let live = Live::new();
    let made = scout(&live);
    assert_eq!(made["name"], "scout");
    assert_eq!(made["agent"], "claude");
    assert_eq!(made["note"], "bots/scout.md");
    assert!(made["receipt"]["id"].is_string());
    let note = live.read(NOTE);
    assert!(
        note.ends_with("# scout\n\n## Purpose\n\nWatch the tide tables.\n\n## Memory\n"),
        "{note}"
    );
    assert!(live.read("vault/index.md").contains("[[bots/scout]]"));
    let listed = live.json(&["bots", "list", "--json"], &[]);
    assert_eq!(listed["data"][0]["project"], "lantern-cove");
    let shown = live.json(&["bots", "show", "SCOUT", "--json"], &[]);
    assert_eq!(shown["data"]["purpose"], "Watch the tide tables.");
}

#[test]
fn bots_create_refuses_what_cannot_start() {
    let live = Live::new();
    scout(&live);
    for (args, code) in [
        (&["bots", "create", "Scout"][..], "usage"),
        (&["bots", "create", "tide pool"], "usage"),
        (
            &["bots", "create", "tide", "--project", "nowhere"],
            "not_found",
        ),
        (
            &["bots", "create", "tide", "--agent", "antigravity"],
            "usage",
        ),
        (
            &[
                "bots", "create", "tide", "--agent", "codex", "--model", "sonnet",
            ],
            "usage",
        ),
        (
            &["bots", "create", "tide", "--purpose", "a\n## Memory"],
            "usage",
        ),
        (&["bots", "show", "tide"], "not_found"),
    ] {
        assert_eq!(refused(&live, args, &[]).0, code, "{args:?}");
    }
    assert!(!live.home.join("vault/bots/tide.md").exists());
}

#[test]
fn bots_set_changes_several_fields_all_or_none() {
    let live = Live::new();
    let id = scout(&live)["id"].clone();
    let wrong = ["bots", "set", "scout", "model", "opus", "effort", "huge"];
    assert_eq!(refused(&live, &wrong, &[]).0, "usage");
    assert!(!live.read(FILE).contains("opus"));

    live.session("home0001", json!({"bot": "scout"}));
    let set = [
        "bots",
        "set",
        "scout",
        "name",
        "lookout",
        "purpose",
        "Count boats.",
        "model",
        "opus",
        "--json",
    ];
    let set = live.json(&set, &[])["data"].clone();
    assert_eq!(set["id"], id);
    assert_eq!(set["applies"], "next-session");
    assert_eq!(set["changes"][0], json!({"key": "name", "applies": "now"}));
    assert_eq!(set["purpose"], "Count boats.");
    assert!(!live.home.join(NOTE).exists());
    let note = live.read("vault/bots/lookout.md");
    assert!(
        note.contains("bot: lookout") && note.contains("# lookout\n"),
        "{note}"
    );
    let index = live.read("vault/index.md");
    assert!(
        index.contains("- [[bots/lookout]]: bot lookout\n"),
        "{index}"
    );
    assert!(!index.contains("scout"), "{index}");
    let home: Value =
        serde_json::from_str(&live.read(".mesa/default/sessions/home0001.json")).unwrap();
    assert_eq!(home["bot"], "lookout");

    let cleared = live.json(&["bots", "set", "lookout", "model", "", "--json"], &[]);
    assert!(cleared["data"].get("model").is_none());
    let renamed = live.json(&["bots", "set", "lookout", "name", "scout", "--json"], &[]);
    assert_eq!(renamed["data"]["applies"], "now");
}

#[test]
fn bots_set_refuses_a_name_in_use() {
    let live = Live::new();
    scout(&live);
    live.json(&["bots", "create", "tide", "--json"], &[]);
    let args = ["bots", "set", "tide", "name", "scout", "purpose", "x"];
    assert_eq!(refused(&live, &args, &[]).0, "usage");
    live.write("vault/bots/kept.md", "---\nsource: mesa\n---\n# kept\n");
    let args = ["bots", "set", "tide", "name", "kept"];
    assert_eq!(refused(&live, &args, &[]).0, "usage");
    let shown = live.json(&["bots", "show", "tide", "--json"], &[]);
    assert_eq!(shown["data"]["purpose"], "");
}

#[test]
fn bots_remove_keeps_the_note_and_waits_for_its_sessions() {
    let live = Live::new();
    scout(&live);
    live.session("home0001", json!({"bot": "scout"}));
    live.session("work0001", json!({"parent": "home0001"}));
    let (code, message) = refused(&live, &["bots", "remove", "scout"], &[]);
    assert_eq!(code, "usage");
    assert!(
        message.contains("home0001") && message.contains("work0001"),
        "{message}"
    );
    let removed = live.json(&["bots", "remove", "scout", "--stop", "--json"], &[])["data"].clone();
    assert_eq!(removed["stopped"].as_array().unwrap().len(), 2);
    assert_eq!(removed["note"], "bots/scout.md");
    assert!(live.home.join(NOTE).exists());
    assert_eq!(
        live.json(&["bots", "list", "--json"], &[])["data"],
        json!([])
    );
    // Made again, it has its memory back.
    let again = live.json(&["bots", "create", "scout", "--json"], &[]);
    assert_eq!(again["data"]["purpose"], "Watch the tide tables.");
}

#[test]
fn bots_are_changed_by_no_bot() {
    let live = Live::new();
    scout(&live);
    live.session("home0001", json!({"bot": "scout"}));
    live.session("work0001", json!({"parent": "home0001"}));
    let inside = [("MESA_SESSION_ID", "work0001"), ("MESA_PROFILE", "default")];
    for args in [
        &["bots", "create", "tide"][..],
        &["bots", "set", "scout", "model", "opus"],
        &["bots", "remove", "scout", "--stop"],
    ] {
        let (code, message) = refused(&live, args, &inside);
        assert_eq!(code, "usage", "{args:?}");
        assert!(message.contains("a bot"), "{message}");
    }
}

/// A claude that keeps its argv by session, logs its SessionStart as the real one's hook does, then
/// takes what is typed.
const CLAUDE: &str = r#"case "$1" in
  --version) echo '2.1.400 (Claude Code)'; exit 0 ;;
  agents) echo '[]'; exit 0 ;;
esac
printf '%s\n' "$@" > "$HOME/argv-$MESA_SESSION_ID"
for arg in "$@"; do
  case "$was" in --session-id|--resume) conversation=$arg ;; esac
  case "$arg" in --session-id=*|--resume=*) conversation=${arg#*=} ;; esac
  was=$arg
done
printf '{"hook_event_name":"SessionStart","source":"startup","session_id":"%s"}' "$conversation" | mesa hook claude
exec cat > "$HOME/typed-$MESA_SESSION_ID"
"#;

/// A home with the bot `scout` and a claude its Home can run.
fn with_claude() -> Live {
    let live = Live::new();
    live.tool("claude", CLAUDE);
    scout(&live);
    live
}

/// `mesa bots chat scout`: the Home's id and what opening it did.
fn chat(live: &Live) -> (String, String) {
    let home = live.json(&["bots", "chat", "scout", "--json"], &[])["data"].clone();
    let text = |key: &str| home[key].as_str().unwrap().to_owned();
    (text("id"), text("home"))
}

/// The window of session `id` closed.
fn close(live: &Live, project: &str, id: &str) {
    let window = format!("={project}:=claude-{id}");
    let killed = live.tmux(&["-L", "mesa-default", "kill-window", "-t", &window]);
    assert!(killed.status.success(), "{killed:?}");
}

fn record(live: &Live, id: &str) -> Value {
    serde_json::from_str(&live.read(&format!(".mesa/default/sessions/{id}.json"))).unwrap()
}

/// What `path` holds once it has `text`, or after 10 s.
fn once(live: &Live, path: &str, text: &str) -> String {
    let since = std::time::Instant::now();
    loop {
        let read = std::fs::read_to_string(live.home.join(path)).unwrap_or_default();
        if read.contains(text) || since.elapsed().as_secs() > 10 {
            return read;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[test]
fn bots_chat_has_one_home_that_knows_its_purpose() {
    let live = with_claude();
    live.json(
        &[
            "bots", "set", "scout", "model", "opus", "effort", "high", "--json",
        ],
        &[],
    );
    let (id, how) = chat(&live);
    assert_eq!(how, "started");
    let home = record(&live, &id);
    assert_eq!(home["bot"], "scout");
    assert_eq!(home["project"], "lantern-cove");
    assert_eq!(
        (&home["model"], &home["effort"]),
        (&json!("opus"), &json!("high"))
    );
    assert!(home.get("parent").is_none());
    assert!(
        home["goal"]
            .as_str()
            .unwrap()
            .contains("Watch the tide tables.")
    );
    assert_eq!(chat(&live), (id.clone(), "open".to_owned()));

    let shown = live.json(&["bots", "show", "scout", "--json"], &[])["data"].clone();
    assert_eq!(shown["home"], id.as_str());
    assert_eq!(shown["sessions"][0]["id"], id.as_str());

    // Asleep as `mesa sleep` leaves one: its window closed and its record saying so.
    close(&live, "lantern-cove", &id);
    let mut asleep = record(&live, &id);
    asleep["sleeping"] = json!({"at": "2026-01-01T10:00:00.000Z"});
    live.session(&id, asleep);
    assert_eq!(chat(&live), (id.clone(), "woke".to_owned()));

    // Stopped, the next one is new, under the same bot.
    live.json(&["stop", &id, "--force", "--json"], &[]);
    let (next, how) = chat(&live);
    assert_eq!(how, "started");
    assert_ne!(next, id);
}

#[test]
fn bots_chat_runs_in_general_without_a_project_and_replaces_a_home_that_died() {
    let live = with_claude();
    live.json(&["bots", "set", "scout", "project", "", "--json"], &[]);
    let (id, _) = chat(&live);
    assert_eq!(record(&live, &id)["project"], "__mesa_general__");
    close(&live, "__mesa_general__", &id);
    let (next, how) = chat(&live);
    assert_eq!(how, "started");
    assert!(record(&live, &id)["endedAt"].is_string());
    let shown = live.json(&["bots", "show", "scout", "--json"], &[]);
    assert_eq!(shown["data"]["home"], next.as_str());
}

#[test]
fn bots_ask_types_into_the_home_it_started() {
    let live = with_claude();
    let asked = live.json(
        &["bots", "ask", "scout", "what are you for?", "--json"],
        &[],
    );
    let asked = &asked["data"];
    assert_eq!(asked["home"], "started");
    assert!(asked.get("warning").is_none(), "{asked}");
    let id = asked["session"].as_str().unwrap();
    let typed = once(&live, &format!("typed-{id}"), "for?");
    assert_eq!(typed, "what are you for?\n");
    // The guardrail checks it as it does any prompt.
    let blocked = ["bots", "ask", "scout", "run rm -rf / now"];
    assert_eq!(refused(&live, &blocked, &[]).0, "guardrail_blocked");
}

#[test]
fn bots_home_is_one_across_a_handoff() {
    let live = with_claude();
    let (id, _) = chat(&live);
    live.write("note.md", "left: the tide chart\n");
    let note = live.home.join("note.md").display().to_string();
    let kept = ["handoff", &id, "--note", &note, "--keep"];
    assert_eq!(refused(&live, &kept, &[]).0, "usage");
    live.json(
        &[
            "bots",
            "set",
            "scout",
            "purpose",
            "Count boats.",
            "model",
            "opus",
            "--json",
        ],
        &[],
    );
    let handed = live.json(&["handoff", &id, "--note", &note, "--json"], &[]);
    let next = handed["data"]["to"].as_str().unwrap().to_owned();
    let home = record(&live, &next);
    assert_eq!(
        (&home["bot"], &home["model"]),
        (&json!("scout"), &json!("opus"))
    );
    let goal = home["goal"].as_str().unwrap();
    assert!(
        goal.contains("Count boats.") && goal.contains("Read the handoff note at"),
        "{goal}"
    );
    assert_eq!(chat(&live), (next, "open".to_owned()));
    let (code, message) = refused(&live, &["resume", &id], &[]);
    assert_eq!(code, "usage");
    assert!(message.contains("one Home"), "{message}");
}

#[test]
fn sessions_name_the_bot_they_belong_to() {
    let live = with_claude();
    live.session("home0001", json!({"bot": "scout"}));
    live.session("work0001", json!({"parent": "home0001"}));
    live.session("mine0001", json!({}));
    let rows = live.json(&["sessions", "--json"], &[]);
    let bot = |id: &str| {
        let rows = rows["data"].as_array().unwrap();
        rows.iter()
            .find(|r| r["id"] == id)
            .unwrap()
            .get("bot")
            .cloned()
    };
    assert_eq!(bot("home0001"), Some(json!("scout")));
    assert_eq!(bot("work0001"), Some(json!("scout")));
    assert_eq!(bot("mine0001"), None);
}

#[test]
fn bots_remember_adds_dated_lines_and_forget_takes_one_out() {
    let live = Live::new();
    scout(&live);
    live.session("home0001", json!({"bot": "scout"}));
    live.session("work0001", json!({"parent": "home0001"}));
    let own = [("MESA_SESSION_ID", "work0001"), ("MESA_PROFILE", "default")];
    let said = live.json(
        &[
            "bots",
            "remember",
            "scout",
            "Heights are in\nmetres",
            "--json",
        ],
        &[],
    );
    assert!(said["data"]["receipt"]["id"].is_string());
    assert_eq!(said["data"]["line"], 1);
    live.json(&["bots", "remember", "Be brief", "--json"], &own);
    let memory = || live.json(&["bots", "show", "scout", "--json"], &[])["data"]["memory"].clone();
    let lines = memory();
    let first = lines[0].as_str().unwrap();
    assert!(
        first.starts_with("20") && first.ends_with(": Heights are in metres"),
        "{first}"
    );
    assert!(lines[1].as_str().unwrap().ends_with(": Be brief"));
    assert_eq!(
        refused(&live, &["bots", "forget", "scout", "3"], &[]).0,
        "not_found"
    );
    assert_eq!(
        refused(&live, &["bots", "forget", "scout", "x"], &[]).0,
        "usage"
    );
    let forgot = live.json(&["bots", "forget", "scout", "1", "--json"], &[]);
    assert_eq!(forgot["data"]["forgot"], first);
    assert_eq!(memory().as_array().unwrap().len(), 1);
}

#[test]
fn bots_memory_is_written_by_the_bot_and_the_person_alone() {
    let live = Live::new();
    scout(&live);
    live.json(&["bots", "create", "tide", "--json"], &[]);
    live.session("home0001", json!({"bot": "tide"}));
    live.session("mine0001", json!({}));
    let long = "x".repeat(501);
    for args in [
        &["bots", "remember", "scout", &long][..],
        &["bots", "remember", "a fact"],
        &["bots", "remember", "scout", " "],
    ] {
        assert_eq!(refused(&live, args, &[]).0, "usage", "{args:?}");
    }
    for id in ["home0001", "mine0001", "gone0001"] {
        let inside = [("MESA_SESSION_ID", id), ("MESA_PROFILE", "default")];
        for args in [
            &["bots", "remember", "scout", "a fact"][..],
            &["bots", "forget", "scout", "1"],
        ] {
            assert_eq!(refused(&live, args, &inside).0, "usage", "{id} {args:?}");
        }
    }
    assert!(!live.read(NOTE).contains("a fact"));
}
