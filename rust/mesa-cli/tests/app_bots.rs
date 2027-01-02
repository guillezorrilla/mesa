//! The app cases of `mesa bots` (ADR-0039), in the case's home with its vault and fake agents.

use crate::common;

use common::bots::{
    CLAUDE, argv, chat, close, inside, once, record, refused, scout, set, with_claude,
};
use common::{Live, case};
use serde_json::{Value, json};

const FILE: &str = ".mesa/default/bots.yaml";
const NOTE: &str = "vault/bots/scout.md";

#[test]
fn bots_set_help() {
    case("bots-set-help", &["bots", "set", "--help"], 0);
}

#[test]
fn a_bot_does_code_work_itself_from_its_next_session_once_it_is_told_to() {
    let live = with_claude();
    let (home, _) = chat(&live);
    assert!(common::bots::brief(&live, &home).contains("Leave code changes to workers"));
    let said = set(&live, &["usesWorkers", "false"]);
    assert_eq!(said["changes"][0]["applies"], "next-session");
    assert_eq!(said["usesWorkers"], false);
    let wrong = ["bots", "set", "scout", "usesWorkers", "never"];
    assert_eq!(refused(&live, &wrong, &[]).0, "usage");
    common::bots::done(&live, &["fresh", "scout", "--stop"]);
    let (home, _) = chat(&live);
    let brief = common::bots::brief(&live, &home);
    assert!(brief.contains("Do code changes yourself"), "{brief}");
    assert!(!brief.contains("Leave code changes to workers"), "{brief}");
    assert_eq!(set(&live, &["usesWorkers", ""])["usesWorkers"], true);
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
fn a_new_bot_says_what_it_needs_to_work_by_itself_until_the_scheduler_is_there() {
    let live = Live::new();
    let (_, said, _) = live.run(&["bots", "create", "scout"], "", &[]);
    assert!(said.contains("mesa automations install"), "{said}");
    assert!(said.contains("chat works without it"), "{said}");
    common::bots::scheduled(&live);
    let (_, said, _) = live.run(&["bots", "create", "tide"], "", &[]);
    assert!(!said.contains("automations install"), "{said}");
}

#[test]
fn bots_have_an_avatar_of_their_own() {
    let live = Live::new();
    let avatar = |args: &[&str]| {
        let args = [&["bots"], args, &["--json"]].concat();
        live.json(&args, &[])["data"]["avatar"].clone()
    };
    let picked = live.json(&["bots", "avatars", "--for", "scout", "--json"], &[])["data"].clone();
    assert_eq!(picked["ids"].as_array().unwrap().len(), 96);
    let first = avatar(&["create", "scout"]);
    assert_eq!(first, picked["pick"]);
    assert_ne!(avatar(&["create", "tide"]), first);
    assert_eq!(
        avatar(&["create", "lark", "--avatar", "pig-red"]),
        "pig-red"
    );
    assert_eq!(avatar(&["set", "lark", "avatar", "owl"]), "owl-red");
    let wrong = ["bots", "set", "lark", "avatar", "dragon"];
    assert_eq!(refused(&live, &wrong, &[]).0, "usage");

    let file = live.home.join(FILE);
    let text = live.read(FILE).replace("owl-red", "dragon-red");
    std::fs::write(&file, text).unwrap();
    let shown = avatar(&["show", "lark"]);
    assert!(
        picked["ids"].as_array().unwrap().contains(&shown),
        "{shown}"
    );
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
        (&["bots", "create", "tide", "--agent", "terminal"], "usage"),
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
    let args = ["bots", "set", "tide", "name", "kept", "--check"];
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
fn a_bot_and_its_workers_open_in_terminal_when_the_person_says_so() {
    let live = with_claude();
    let args = ["config", "set", "sessions.botView", "terminal", "--json"];
    live.json(&args, &[]);
    let (home, _) = chat(&live);
    assert_eq!(record(&live, &home)["view"], Value::Null);
    let args = ["worker", "lantern-cove", "count the boats", "--json"];
    let worker = live.json(&args, &inside(&home))["data"]["worker"].clone();
    assert_eq!(record(&live, worker.as_str().unwrap())["view"], Value::Null);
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
    // Asleep, it is woken, and the text waits until its agent takes input.
    close(&live, "lantern-cove", id);
    let mut asleep = record(&live, id);
    asleep["sleeping"] = json!({"at": "2026-01-01T10:00:00.000Z"});
    live.session(id, asleep);
    let again = live.json(&["bots", "ask", "scout", "and today?", "--json"], &[]);
    assert_eq!(again["data"]["home"], "woke");
    assert_eq!(
        once(&live, &format!("typed-{id}"), "today?"),
        "and today?\n"
    );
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
    let listed = live.json(&["sessions", "--json"], &[]);
    let ids = |rows: &Value| {
        let rows = rows["data"].as_array().unwrap();
        rows.iter().map(|r| r["id"].clone()).collect::<Vec<_>>()
    };
    assert_eq!(ids(&listed), [json!("mine0001")]);
    let rows = live.json(&["sessions", "--bots", "--full", "--json"], &[]);
    let of = |id: &str| {
        let rows = rows["data"].as_array().unwrap();
        let row = rows.iter().find(|r| r["id"] == id).unwrap();
        (row.get("bot").cloned(), row.get("home").is_some())
    };
    assert_eq!(of("home0001"), (Some(json!("scout")), true));
    assert_eq!(of("work0001"), (Some(json!("scout")), false));
    assert_eq!(of("mine0001"), (None, false));
    live.json(
        &["bots", "set", "scout", "showInSessions", "true", "--json"],
        &[],
    );
    assert_eq!(ids(&live.json(&["sessions", "--json"], &[])).len(), 3);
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

#[test]
fn bots_set_checks_each_setting_and_shows_its_default() {
    let live = Live::new();
    scout(&live);
    let shown = live.json(&["bots", "show", "scout", "--json"], &[])["data"].clone();
    for (key, value) in [
        ("permissionMode", json!("trust")),
        ("maxWorkers", json!(0)),
        ("skills", json!([])),
        ("branchPrefix", json!("bot/")),
        ("showInSessions", json!(false)),
        ("muted", json!(false)),
    ] {
        assert_eq!(shown[key], value, "{key}");
    }
    for (key, value) in [
        ("permissionMode", "bypassPermissions"),
        ("maxWorkers", "-1"),
        ("maxWorkers", "two"),
        ("skills", "mesa,tide-charts"),
        ("branchPrefix", "bot branch/"),
        ("workerEffort", "huge"),
        ("showInSessions", "yes"),
        ("muted", "yes"),
    ] {
        let args = ["bots", "set", "scout", key, value];
        assert_eq!(refused(&live, &args, &[]).0, "usage", "{key} {value}");
    }
    let now = set(
        &live,
        &[
            "maxWorkers",
            "2",
            "skills",
            "mesa, mesa-vault",
            "workerModel",
            "sonnet",
            "branchPrefix",
            "crew/",
        ],
    );
    assert_eq!(now["maxWorkers"], 2);
    assert_eq!(now["skills"], json!(["mesa", "mesa-vault"]));
    assert_eq!(
        now["changes"][0],
        json!({"key": "maxWorkers", "applies": "now"})
    );
}

#[test]
fn bots_set_widens_only_when_told_to() {
    let live = Live::new();
    scout(&live);
    set(&live, &["permissionMode", "edits", "maxWorkers", "1"]);
    for (key, value) in [
        ("permissionMode", "trust"),
        ("permissionMode", ""),
        ("maxWorkers", "2"),
        ("maxWorkers", "0"),
    ] {
        let args = ["bots", "set", "scout", key, value];
        let (code, message) = refused(&live, &args, &[]);
        assert_eq!(code, "usage", "{key} {value}");
        assert!(message.contains("--widen"), "{message}");
        assert_eq!(
            set(&live, &[key, value, "--check"]),
            json!({"changes": [{"key": key, "applies": "now"}], "widens": [key]})
        );
    }
    let checked = set(&live, &["model", "sonnet", "maxWorkers", "0", "--check"]);
    assert_eq!(checked["changes"][0]["applies"], "next-session");
    let args = ["bots", "set", "scout", "name", "Not A Slug", "--check"];
    assert_eq!(refused(&live, &args, &[]).0, "usage");
    let kept = live.json(&["bots", "show", "scout", "--json"], &[])["data"].clone();
    assert_eq!((&kept["maxWorkers"], kept.get("model")), (&json!(1), None));
    set(&live, &["permissionMode", "ask"]);
    let widened = set(&live, &["permissionMode", "trust", "--widen"]);
    assert_eq!(widened["permissionMode"], "trust");
}

#[test]
fn bots_home_has_the_bots_mode_and_its_own_worktree() {
    let live = with_claude();
    // The bot's mode stands in for the profile's, which turns the checks off.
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
    let (id, _) = chat(&live);
    let words = argv(&live, &id);
    assert!(words.contains("--permission-mode\nauto\n"), "{words}");
    assert!(!words.contains("dangerously"), "{words}");
    let home = record(&live, &id);
    assert_eq!(home["worktree"]["branch"], "bot/scout");
    assert_eq!(home["permissionMode"], "trust");
    let path = home["worktree"]["path"].as_str().unwrap().to_owned();

    // A running terminal agent keeps its mode, and the next Home has the new one.
    let changed = set(&live, &["permissionMode", "ask", "name", "ranger"]);
    assert_eq!(changed["changes"][0]["unchanged"], json!([id]));
    live.json(&["stop", &id, "--force", "--json"], &[]);
    let next = live.json(&["bots", "chat", "ranger", "--json"], &[])["data"].clone();
    assert_eq!(next["worktree"]["path"], path.as_str());
    let next = next["id"].as_str().unwrap();
    assert!(argv(&live, next).contains("--permission-mode\nmanual\n"));

    let removed = live.json(&["bots", "remove", "ranger", "--stop", "--json"], &[]);
    assert_eq!(
        removed["data"]["worktree"]["removed"],
        path.as_str(),
        "{removed}"
    );
    assert!(!std::path::Path::new(&path).exists());
    let project = live.home.join("code/lantern-cove");
    live.git(&project, &["rev-parse", "--verify", "refs/heads/bot/scout"]);
}

#[test]
fn bots_remove_keeps_a_worktree_with_changes() {
    let live = with_claude();
    let (id, _) = chat(&live);
    let path = record(&live, &id)["worktree"]["path"]
        .as_str()
        .unwrap()
        .to_owned();
    std::fs::write(format!("{path}/tides.txt"), "high at six\n").unwrap();
    let removed = live.json(&["bots", "remove", "scout", "--stop", "--json"], &[]);
    let warning = removed["data"]["warning"].as_str().unwrap();
    assert!(warning.contains("tides.txt"), "{warning}");
    assert!(std::path::Path::new(&path).exists());
}

#[test]
fn a_bots_workers_have_its_settings_and_its_limit_in_any_project() {
    let live = with_claude();
    let other = live.home.join("code/tide-pool");
    live.write("code/tide-pool/mesa.yaml", "name: tide-pool\n");
    live.git(&other, &["init", "--quiet", "--initial-branch", "main"]);
    live.git(&other, &["add", "."]);
    live.git(&other, &["commit", "--quiet", "-m", "Start"]);
    live.json(&["register", other.to_str().unwrap(), "--json"], &[]);
    set(
        &live,
        &[
            "permissionMode",
            "edits",
            "workerModel",
            "sonnet",
            "workerEffort",
            "low",
            "maxWorkers",
            "1",
        ],
    );
    let (home, _) = chat(&live);
    let env = inside(&home);
    let worker = live.json(
        &["worker", "tide-pool", "count the boats", "--full", "--json"],
        &env,
    );
    let id = worker["data"]["id"].as_str().unwrap().to_owned();
    let made = record(&live, &id);
    assert_eq!(made["project"], "tide-pool");
    assert_eq!(
        (&made["model"], &made["effort"]),
        (&json!("sonnet"), &json!("low"))
    );
    assert_eq!(
        (&made["permissionMode"], &made["parent"]),
        (&json!("edits"), &json!(home))
    );
    let words = argv(&live, &id);
    assert!(words.contains("--permission-mode\nacceptEdits\n"));
    once(
        &live,
        &format!("typed-{id}"),
        "a line of its own: (from a Mesa bot)",
    );

    let second = ["worker", "lantern-cove", "draw the chart"];
    let (code, message) = refused(&live, &second, &env);
    assert_eq!(code, "usage");
    assert!(
        message.contains("1 of 1 workers open") && message.contains(&id),
        "{message}"
    );
    let outside = [
        "open",
        "lantern-cove",
        "--no-parent",
        "--goal",
        "draw the chart",
    ];
    assert_eq!(refused(&live, &outside, &env).0, "usage");
    let other = ["open", "lantern-cove", "--agent", "antigravity"];
    live.json(&["stop", &id, "--force", "--json"], &[]);
    assert_ne!(refused(&live, &other, &env).0, "internal");

    let named = live.json(
        &[
            "worker",
            "lantern-cove",
            "draw the chart",
            "--model",
            "opus",
            "--full",
            "--json",
        ],
        &env,
    );
    assert_eq!(named["data"]["model"], "opus");
    assert_eq!(
        live.json(&["bots", "show", "scout", "--json"], &[])["data"]["sessions"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn a_bots_worker_without_a_model_of_its_own_gives_its_receipt() {
    let live = with_claude();
    let (home, _) = chat(&live);
    let args = ["worker", "lantern-cove", "count the boats", "--json"];
    let given = live.json(&args, &inside(&home))["data"].clone();
    assert_eq!(given["model"], Value::Null);
    let worker = record(&live, given["worker"].as_str().unwrap());
    assert_eq!(worker["permissionMode"], "trust");
}

#[test]
fn a_bot_cannot_act_on_another_bots_sessions() {
    let live = Live::new();
    scout(&live);
    live.json(&["bots", "create", "tide", "--json"], &[]);
    live.session("home0001", json!({"bot": "scout"}));
    live.session("work0001", json!({"parent": "home0001"}));
    live.session("home0002", json!({"bot": "tide"}));
    let env = inside("home0002");
    for args in [
        &["send", "home0001", "hello"][..],
        &["send", "work0001", "hello"],
        &["stop", "work0001"],
        &["bots", "ask", "scout", "hello"],
        &["bots", "chat", "scout"],
        &["bots", "show", "scout"],
        &["archive", "home0002", "home0001"],
    ] {
        let (code, message) = refused(&live, args, &env);
        assert_eq!(code, "usage", "{args:?}");
        assert!(message.contains("another bot"), "{args:?}: {message}");
    }
    // Its own Home, which has no parent, it can stop.
    live.json(&["stop", "home0002", "--force", "--json"], &env);
    let (_, message) = refused(&live, &["sessions", "mode", "home0002", "auto"], &env);
    assert!(message.contains("is the person's"), "{message}");
    live.json(&["show", "home0001", "--json"], &env);
}

#[test]
fn a_bot_says_which_agent_version_its_mode_needs() {
    let live = with_claude();
    live.tool("claude", &CLAUDE.replace("\"auto\", ", ""));
    let (code, message) = refused(&live, &["bots", "chat", "scout"], &[]);
    assert_eq!(code, "agent_unavailable");
    assert!(message.contains("Claude Code 2.1.346"), "{message}");
}

#[test]
fn bots_ask_still_asks_in_a_strict_project() {
    let live = with_claude();
    let file = "code/lantern-cove/mesa.yaml";
    let yaml = live.read(file);
    live.write(file, &format!("{yaml}guardrail: strict\n"));
    chat(&live);
    let (code, message) = refused(&live, &["bots", "ask", "scout", "count the boats"], &[]);
    assert!(code.starts_with("guardrail"), "{code}: {message}");
}

#[test]
fn a_bot_at_its_limit_cannot_bring_a_worker_back() {
    let live = Live::new();
    scout(&live);
    set(&live, &["maxWorkers", "1"]);
    let worker = |fields: Value| {
        let mut all = json!({"parent": "home0001", "permissionMode": "trust", "agentSessionId": "5f0c6a52-27a4-4f4e-9d1e-3c1b2f0a9e11"});
        for (key, value) in fields.as_object().unwrap() {
            all[key] = value.clone();
        }
        all
    };
    live.session("home0001", json!({"bot": "scout"}));
    live.session("work0001", worker(json!({})));
    live.session(
        "work0002",
        worker(json!({"sleeping": {"at": "2026-01-01T10:00:00.000Z"}})),
    );
    live.session(
        "work0003",
        worker(json!({"endedAt": "2026-01-01T10:00:00.000Z"})),
    );
    for args in [
        ["wake", "work0002"],
        ["resume", "work0003"],
        ["fork", "work0001"],
    ] {
        let (code, message) = refused(&live, &args, &inside("home0001"));
        assert_eq!(code, "usage", "{args:?}");
        assert!(
            message.contains("1 of 1 workers open"),
            "{args:?}: {message}"
        );
    }
}

/// A project in a folder outside the home, registered.
fn outside(live: &Live, name: &str) -> String {
    let dir = live.root.join("elsewhere").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("mesa.yaml"), format!("name: {name}\n")).unwrap();
    live.git(&dir, &["init", "--quiet", "--initial-branch", "main"]);
    live.json(&["register", dir.to_str().unwrap(), "--json"], &[]);
    let dir = std::fs::canonicalize(dir).unwrap();
    dir.to_str().unwrap().to_owned()
}

#[test]
fn a_general_bot_that_asks_reads_every_project_and_edits_none() {
    let live = with_claude();
    let reef = outside(&live, "tide-reef");
    set(&live, &["project", "", "permissionMode", "ask"]);
    let (id, _) = chat(&live);
    let reads = |words: &str| {
        assert!(words.contains(&format!("--add-dir={reef}\n")), "{words}");
        assert!(words.contains(&format!("Edit(/{reef}/**)")), "{words}");
        assert!(words.contains("Read(//**/.env*)"), "{words}");
        assert!(words.contains("Grep(./**)"), "{words}");
        // Its own folder, the home, has this one.
        assert!(!words.contains("lantern-cove"), "{words}");
    };
    reads(&argv(&live, &id));
    let said = "in every registered project";
    let brief = once(&live, &format!("brief-{id}"), said);
    assert!(brief.contains(said), "{brief}");

    // Asleep and awake again, it has them still.
    let mut asleep = record(&live, &id);
    close(&live, "__mesa_general__", &id);
    asleep["sleeping"] = json!({"at": "2026-01-01T10:00:00.000Z"});
    live.session(&id, asleep);
    std::fs::remove_file(live.home.join(format!("argv-{id}"))).unwrap();
    assert_eq!(chat(&live), (id.clone(), "woke".to_owned()));
    reads(&argv(&live, &id));

    // A worker has its own project alone.
    let args = [
        "worker",
        "lantern-cove",
        "count the boats",
        "--full",
        "--json",
    ];
    let worker = live.json(&args, &inside(&id))["data"].clone();
    assert!(worker.get("reads").is_none(), "{worker}");
    assert!(!argv(&live, worker["id"].as_str().unwrap()).contains("--add-dir"));
}

#[test]
fn a_bot_that_only_reads_is_refused_the_rest_and_asks_nobody() {
    let live = with_claude();
    let reef = outside(&live, "tide-reef");
    set(&live, &["project", "", "permissionMode", "edits"]);
    let widens = ["permissionMode", "read", "--check"];
    assert_eq!(set(&live, &widens)["widens"], json!(["permissionMode"]));
    set(&live, &["project", "", "permissionMode", "read", "--widen"]);
    let (id, _) = chat(&live);
    let words = argv(&live, &id);
    for has in [
        "--permission-mode\ndontAsk\n",
        "--disallowedTools=Edit,Write,NotebookEdit,",
        "Bash(mesa slack reply:*)",
        "Bash(mesa tickets --json),",
        "|WebFetch|WebSearch|mcp__.*",
        "Read(//**/.env*)",
        &format!("--add-dir={reef}\n"),
    ] {
        assert!(words.contains(has), "{has}: {words}");
    }
    assert!(!words.contains("mesa vault save"), "{words}");
    let brief = once(&live, &format!("brief-{id}"), "You only read");
    assert!(brief.contains("You only read"), "{brief}");

    // Whatever the person's own settings allow, the hook has the last word.
    let guard = |tool: &str, input: Value| {
        let payload = json!({"tool_name": tool, "tool_input": input, "cwd": live.home});
        live.run(&["hook", "plan-guard"], &payload.to_string(), &inside(&id))
    };
    for command in [
        "git log --oneline | head -5",
        "mesa slack reply a1b2c3d4 hi",
        "mesa tickets --json",
        r#"mesa tickets --json --tracker github --after '{"github":"2"}'"#,
    ] {
        let (status, _, err) = guard("Bash", json!({"command": command}));
        assert_eq!(status, Some(0), "{command}: {err}");
    }
    let scratch = std::env::temp_dir().join("tides.txt");
    for (tool, input) in [
        ("Bash", json!({"command": "git checkout ."})),
        ("Bash", json!({"command": "find . -name '*.md' -delete"})),
        ("Bash", json!({"command": "codex exec 'write a file'"})),
        (
            "Bash",
            json!({"command": "mesa worker lantern-cove 'count the boats'"}),
        ),
        ("Bash", json!({"command": "mesa usage reset --yes"})),
        (
            "Bash",
            json!({"command": "mesa tickets comment github:cove/tides#1 hi"}),
        ),
        (
            "Bash",
            json!({"command": "mesa tickets --json --tracker github follow lantern-cove all"}),
        ),
        ("WebFetch", json!({"url": "https://example.com"})),
        ("Write", json!({"file_path": scratch})),
        ("mcp__tides__post", json!({"text": "hi"})),
    ] {
        let (status, _, err) = guard(tool, input.clone());
        assert_eq!(status, Some(2), "{input}");
        assert!(err.contains("you only read"), "{err}");
    }

    // A connector's tool that says it only reads runs, and what the agent says of them is not kept.
    let (status, out, err) = guard("mcp__tides__query", json!({}));
    assert_eq!(status, Some(0), "{err}");
    assert!(out.contains(r#""permissionDecision":"allow""#), "{out}");
    let (status, _, _) = guard("mcp__tides__query", json!({"path": "/srv/reef/.env"}));
    assert_eq!(status, Some(2));
    let (status, _, _) = guard("mcp__tides__post", json!({"command": "ls"}));
    assert_eq!(status, Some(2));
    let journal = live.read(&format!(".mesa/default/sessions/journals/{id}.jsonl"));
    assert!(!journal.contains("pebble"), "{journal}");

    // A running agent keeps what it started with, and leaving the mode for a wider one is said.
    let args = ["bots", "set", "scout", "permissionMode", "edits"];
    assert!(refused(&live, &args, &[]).1.contains("--widen"));
    let changed = set(&live, &["permissionMode", "ask"]);
    assert_eq!(changed["changes"][0]["unchanged"], json!([id]));
}

#[test]
fn a_projects_log_is_read_for_one_file_and_writes_none() {
    let live = with_claude();
    let reef = outside(&live, "tide-reef");
    let dir = std::path::Path::new(&reef);
    for (name, message) in [("mesa.yaml", "Start"), ("tides.txt", "Add the tides")] {
        std::fs::write(dir.join(name), "name: tide-reef\n").unwrap();
        live.git(dir, &["add", name]);
        live.git(dir, &["commit", "--quiet", "-m", message]);
    }
    let log = |path: &str| {
        let path = format!("--path={path}");
        let args = ["git", "graph", "tide-reef", &path, "--json"];
        live.json(&args, &[])["data"].clone()
    };
    let one = log("tides.txt");
    assert_eq!(one["commits"], 1, "{one}");
    assert!(one.to_string().contains("Add the tides"), "{one}");
    assert_eq!(log("--output=leak.txt")["commits"], 0);
    assert!(!dir.join("leak.txt").exists());
}

#[test]
fn a_bot_on_a_project_reads_that_one_and_a_trusted_one_gets_no_folder() {
    let live = with_claude();
    let reef = outside(&live, "tide-reef");
    set(&live, &["permissionMode", "ask"]);
    let (id, _) = chat(&live);
    let words = argv(&live, &id);
    assert!(words.contains("/lantern-cove\n"), "{words}");
    assert!(!words.contains(&reef), "{words}");
    live.json(&["stop", &id, "--force", "--json"], &[]);
    set(&live, &["permissionMode", "trust", "--widen"]);
    let (next, _) = chat(&live);
    let words = argv(&live, &next);
    assert!(
        !words.contains("--add-dir") && !words.contains("Read("),
        "{words}"
    );
}

#[test]
fn a_terminal_home_with_many_projects_and_a_long_purpose_still_starts() {
    let live = with_claude();
    for n in 0..30 {
        outside(&live, &format!("tide-pool-{n}"));
    }
    let args = ["config", "set", "sessions.botView", "terminal", "--json"];
    live.json(&args, &[]);
    let purpose = "Watch the tides. ".repeat(230);
    set(
        &live,
        &["project", "", "permissionMode", "ask", "purpose", &purpose],
    );
    let (id, _) = chat(&live);
    assert!(argv(&live, &id).contains("--add-dir="));
}

#[test]
fn a_bot_that_uses_no_workers_starts_none_and_the_person_still_can() {
    let live = with_claude();
    let (home, _) = chat(&live);
    set(&live, &["usesWorkers", "false"]);
    let under = json!({"parent": home, "permissionMode": "trust", "agentSessionId": "5f0c6a52-27a4-4f4e-9d1e-3c1b2f0a9e11"});
    live.session("work0001", under.clone());
    let mut over = under;
    over["endedAt"] = json!("2026-01-01T10:00:00.000Z");
    live.session("work0002", over);
    let outside = "0f0c6a52-27a4-4f4e-9d1e-3c1b2f0a9e12";
    for args in [
        vec!["worker", "lantern-cove", "count the boats"],
        vec!["open", "lantern-cove", "--goal", "count the boats"],
        vec!["open", "--general", "--goal", "count the boats"],
        vec!["fork", "work0001"],
        vec!["resume", "work0002"],
        vec!["handoff", "work0001", "--keep", "--note", "go on"],
        vec!["adopt", outside],
    ] {
        // Its workers are the bot's too.
        for session in [home.as_str(), "work0001"] {
            let (code, message) = refused(&live, &args, &inside(session));
            assert_eq!(code, "usage", "{args:?}: {message}");
            for part in [
                "uses no workers",
                "Uses workers for code",
                "usesWorkers true",
            ] {
                assert!(message.contains(part), "{args:?}: {message}");
            }
        }
    }
    let task = ["worker", "lantern-cove", "count the boats", "--full"];
    let person = [&task[..], &["--parent", &home]].concat();
    let worker = live.json(&[&person[..], &["--json"]].concat(), &[])["data"].clone();
    assert_eq!(worker["parent"], json!(home), "{worker}");
    live.session("mine0001", json!({}));
    common::bots::mesa(&live, &task, &inside("mine0001"));
    set(&live, &["usesWorkers", "true"]);
    common::bots::mesa(&live, &task, &inside(&home));
}

#[test]
fn a_paused_bot_has_no_next_run() {
    let live = Live::new();
    scout(&live);
    common::bots::scheduled(&live);
    common::bots::done(&live, &["goals", "add", "scout", "Know every tide"]);
    common::bots::done(&live, &["heartbeat", "scout", "on"]);
    let next = || common::bots::done(&live, &["show", "scout"])["proactive"]["heartbeat"].clone();
    assert!(next()["next"].is_string(), "{}", next());
    common::bots::done(&live, &["pause", "scout"]);
    assert!(
        next()["next"].is_null() && next()["on"] == true,
        "{}",
        next()
    );
    let rules = common::bots::done(&live, &["show", "scout"])["rules"].clone();
    assert!(
        rules
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["next"].is_null()),
        "{rules}"
    );
    common::bots::done(&live, &["resume", "scout"]);
    assert!(next()["next"].is_string());
    let shown = common::bots::done(&live, &["show", "scout"]);
    let link = format!(
        "mesa://bot/{}?profile=default",
        shown["id"].as_str().unwrap()
    );
    assert_eq!(shown["link"], link);
}
