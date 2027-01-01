//! The app cases of `mesa bots apps` (ADR-0039): what a bot's agent has, and what its sessions and
//! its workers are started without.

use crate::common;

use common::bots::{argv, chat, done, inside, mesa, once, record, refused, set, with_claude};
use common::{Live, case};
use serde_json::{Value, json};

#[test]
fn bots_apps_help() {
    case("bots-apps-help", &["bots", "apps", "--help"], 0);
}

/// The bot `scout`, and agents that have apps: each holds a word that must never be printed.
fn with_apps() -> Live {
    let live = with_claude();
    let server = json!({"command": "true", "env": {"TOKEN": "pebble"}});
    let remote =
        json!({"url": "https://tides.example/mcp", "headers": {"Authorization": "pebble"}});
    let claude = json!({
        "mcpServers": {"tide-desk": server, "reef.log": remote},
        "claudeAiMcpEverConnected": ["claude.ai Harbour Mail", "claude.ai Tide Desk"],
    });
    live.write(".claude.json", &claude.to_string());
    std::fs::create_dir_all(live.home.join(".claude")).unwrap();
    live.write(
        ".claude/mcp-needs-auth-cache.json",
        r#"{"claude.ai Harbour Mail": {"timestamp": 1}}"#,
    );
    // A plugin the person turned off, which a project may turn on again.
    let plugin = live.home.join("cove-plugin");
    std::fs::create_dir_all(&plugin).unwrap();
    live.write(
        "cove-plugin/.mcp.json",
        r#"{"mcpServers": {"tide-desk": {"command": "true"}}}"#,
    );
    std::fs::create_dir_all(live.home.join(".claude/plugins")).unwrap();
    let installs = json!({"plugins": {"cove@market": [{"scope": "user", "installPath": plugin}]}});
    live.write(
        ".claude/plugins/installed_plugins.json",
        &installs.to_string(),
    );
    live.write(
        ".claude/settings.json",
        r#"{"enabledPlugins": {"cove@market": false}}"#,
    );
    live.tool(
        "codex",
        r#"case "$1" in --version) echo 'codex-cli 0.180.0'; exit 0 ;; --help) echo '--approve-for-me'; exit 0 ;; esac
case " $* " in *" app-server "*|*" exec "*|*" --no-daemon "*) ;; *) exit 0 ;; esac
printf '%s\n' "$@" > "$HOME/new-argv-$MESA_SESSION_ID"
mv "$HOME/new-argv-$MESA_SESSION_ID" "$HOME/argv-$MESA_SESSION_ID"
exec cat"#,
    );
    std::fs::create_dir_all(live.home.join(".codex/cache/codex_apps_tools")).unwrap();
    live.write(
        ".codex/config.toml",
        "developer_instructions = \"\"\"\nBe \"brief\".\n\"\"\"\n[mcp_servers.tide-desk]\nurl = \"https://tides.example/mcp\"\nbearer_token_env_var = \"pebble\"\n[mcp_servers.\"reef.log\"]\ncommand = \"true\"\n",
    );
    live.write(
        ".codex/cache/codex_apps_tools/one.json",
        r#"{"tools": [{"connector_id": "connector_1", "connector_name": "Tide Desk"}, {"connector_id": "connector_2", "connector_name": "Harbour Mail"}]}"#,
    );
    live
}

fn app<'a>(said: &'a Value, name: &str) -> &'a Value {
    let mut apps = said["apps"].as_array().unwrap().iter();
    apps.find(|app| app["name"] == name)
        .unwrap_or_else(|| panic!("no {name}: {said}"))
}

fn worker(live: &Live, home: &str, more: &[&str]) -> String {
    let args = [&["worker", "lantern-cove", "Round the heights"], more].concat();
    let said = mesa(live, &args, &inside(home));
    said["worker"].as_str().unwrap().to_owned()
}

/// The names Claude Code was told to deny in `argv`, which gives its settings once.
fn denied(argv: &str) -> Vec<String> {
    let mut given = argv.lines().filter_map(|l| l.strip_prefix("--settings="));
    let Some(settings) = given.next() else {
        return Vec::new();
    };
    assert_eq!(
        given.next(),
        None,
        "a later --settings drops the first: {argv}"
    );
    let settings: Value = serde_json::from_str(settings).unwrap();
    let names = settings["deniedMcpServers"]
        .as_array()
        .into_iter()
        .flatten();
    names
        .map(|n| n["serverName"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn lists_what_the_agent_has_by_name_and_never_a_token() {
    let live = with_apps();
    let said = done(&live, &["apps", "scout"]);
    assert!(!said.to_string().contains("pebble") && !said.to_string().contains("tides.example"));
    let desk = app(&said, "Tide Desk");
    assert_eq!(
        (&desk["on"], &desk["signedIn"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(
        desk["servers"],
        json!([{"name": "tide-desk", "from": "user"}, {"name": "claude.ai Tide Desk", "from": "connector"}])
    );
    assert_eq!(app(&said, "Harbour Mail")["signedIn"], false);
    assert_eq!(app(&said, "reef.log")["signedIn"], Value::Null);
    // A file that does not read is said, and the rest is listed.
    live.write(".claude.json", "{");
    let said = done(&live, &["apps", "scout"]);
    assert!(said["problem"].is_string(), "{said}");
    app(&said, "Harbour Mail");
}

#[test]
fn an_app_that_is_off_is_kept_from_the_home_and_its_workers_on_either_agent() {
    let live = with_apps();
    let (home, _) = chat(&live);
    assert!(denied(&argv(&live, &home)).is_empty());
    let said = done(&live, &["apps", "scout", "--off", "tide-desk"]);
    assert_eq!(app(&said, "Tide Desk")["on"], false);
    assert_eq!(said["waiting"], json!([home]), "it runs with what it had");

    let all = [
        "claude.ai Tide Desk",
        "claude.ai tide-desk",
        "plugin:cove:tide-desk",
        "tide-desk",
    ];
    // A separate chat is the bot's as its Home is.
    let apart = done(&live, &["chats", "start", "scout", "Count the boats"]);
    let apart = apart["session"].as_str().unwrap();
    assert_eq!(denied(&argv(&live, apart)), all);
    assert_eq!(denied(&argv(&live, &worker(&live, apart, &[]))), all);
    for view in ["structured", "terminal"] {
        let id = worker(&live, &home, &["--view", view]);
        assert_eq!(denied(&argv(&live, &id)), all, "{view}");
        // And what a worker starts is the bot's too.
        let under = worker(&live, &id, &["--view", view]);
        assert_eq!(denied(&argv(&live, &under)), all, "{view}");
    }
    for view in ["structured", "terminal"] {
        let id = worker(&live, &home, &["--agent", "codex", "--view", view]);
        let argv = once(&live, &format!("argv-{id}"), "enabled");
        for set in [
            "mcp_servers={\"tide-desk\"={url=\"http://127.0.0.1:1\",enabled=false}}",
            "apps.connector_1.enabled=false",
        ] {
            assert!(argv.lines().any(|line| line == set), "{view} {set}: {argv}");
        }
        assert!(
            !argv.contains("reef.log") && !argv.contains("connector_2"),
            "{argv}"
        );
    }

    let (fresh, _) = {
        done(&live, &["fresh", "scout", "--stop"]);
        chat(&live)
    };
    assert_eq!(denied(&argv(&live, &fresh)), all);
    let said = done(&live, &["apps", "scout", "--on", "Tide Desk"]);
    assert_eq!(app(&said, "Tide Desk")["on"], true);
    assert_eq!(record(&live, &fresh).get("appsOff"), None);
    let id = worker(&live, &fresh, &[]);
    assert!(denied(&argv(&live, &id)).is_empty());
}

#[test]
fn a_codex_config_that_does_not_read_stops_the_start() {
    let live = with_apps();
    done(&live, &["apps", "scout", "--off", "tide-desk"]);
    let (home, _) = chat(&live);
    let projects = mesa(&live, &["projects"], &[]);
    let mut projects = projects.as_array().unwrap().iter();
    let cove = projects.find(|p| p["name"] == "lantern-cove").unwrap();
    let folder = std::path::Path::new(cove["path"].as_str().unwrap()).join(".codex");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("config.toml"), "[mcp_servers").unwrap();
    for view in ["structured", "terminal"] {
        let args = ["worker", "lantern-cove", "Round", "--agent", "codex"];
        let args = [&args[..], &["--view", view]].concat();
        let (_, why) = refused(&live, &args, &inside(&home));
        assert!(
            why.contains("its apps cannot be turned off"),
            "{view}: {why}"
        );
    }
}

#[test]
fn a_connector_codex_has_no_copy_of_turns_all_its_connectors_off() {
    let live = with_apps();
    let claude = json!({"claudeAiMcpEverConnected": ["claude.ai Lantern Notes"]});
    live.write(".claude.json", &claude.to_string());
    done(&live, &["apps", "scout", "--off", "Lantern Notes"]);
    let (home, _) = chat(&live);
    let id = worker(&live, &home, &["--agent", "codex"]);
    let argv = once(&live, &format!("argv-{id}"), "features.apps");
    assert!(
        argv.lines().any(|line| line == "features.apps=false"),
        "{argv}"
    );
}

#[test]
fn a_bot_made_like_one_starts_without_the_apps_that_one_may_not_use() {
    let live = with_apps();
    done(&live, &["apps", "scout", "--off", "tide-desk"]);
    set(&live, &["usesWorkers", "false"]);
    let wren = done(&live, &["create", "wren", "--like", "scout"]);
    assert_eq!(wren["usesWorkers"], false);
    let said = done(&live, &["apps", "wren"]);
    assert_eq!(app(&said, "Tide Desk")["on"], false);
    let other = [
        "bots",
        "create",
        "tern",
        "--like",
        "scout",
        "--agent",
        "antigravity",
    ];
    assert_eq!(refused(&live, &other, &[]).0, "usage");
}

#[test]
fn a_session_that_was_not_told_is_told_the_next_time() {
    let live = with_apps();
    let (home, _) = chat(&live);
    let off = ["apps", "scout", "--off", "tide-desk"];
    done(&live, &off);
    let mut kept = record(&live, &home);
    assert!(
        kept.as_object_mut()
            .unwrap()
            .shift_remove("appsOff")
            .is_some()
    );
    live.write(
        &format!(".mesa/default/sessions/{home}.json"),
        &kept.to_string(),
    );
    done(&live, &off);
    assert!(record(&live, &home)["appsOff"].is_array());
}

#[test]
fn antigravity_has_no_switch_and_runs_no_bot_with_an_app_off() {
    let live = with_apps();
    std::fs::create_dir_all(live.home.join(".gemini/config")).unwrap();
    live.write(
        ".gemini/config/mcp_config.json",
        r#"{"mcpServers": {"reef.log": {"command": "true"}}}"#,
    );
    set(&live, &["agent", "antigravity"]);
    let said = done(&live, &["apps", "scout"]);
    assert_eq!(app(&said, "reef.log")["on"], true);
    assert!(said["noSwitch"].as_str().unwrap().contains("Antigravity"));
    let off = ["bots", "apps", "scout", "--off", "reef.log"];
    assert_eq!(refused(&live, &off, &[]).0, "usage");

    set(&live, &["agent", "claude"]);
    done(&live, &["apps", "scout", "--off", "reef.log"]);
    let back = ["bots", "set", "scout", "agent", "antigravity"];
    assert!(
        refused(&live, &back, &[])
            .1
            .contains("turn the bot's apps on")
    );
    let (home, _) = chat(&live);
    let args = ["worker", "lantern-cove", "Round", "--agent", "antigravity"];
    let (code, _) = refused(&live, &args, &inside(&home));
    assert_eq!(code, "agent_unavailable");
}

#[test]
fn only_the_person_chooses_and_only_among_what_is_there() {
    let live = with_apps();
    let (home, _) = chat(&live);
    let on = ["bots", "apps", "scout", "--on", "tide-desk"];
    assert!(
        refused(&live, &on, &inside(&home))
            .1
            .contains("the person's")
    );
    app(
        &mesa(&live, &["bots", "apps", "scout"], &inside(&home)),
        "Tide Desk",
    );
    let none = ["bots", "apps", "scout", "--off", "lamp"];
    assert_eq!(refused(&live, &none, &[]).0, "not_found");
    let both = [
        "bots", "apps", "scout", "--off", "reef.log", "--on", "reef-log",
    ];
    assert_eq!(refused(&live, &both, &[]).0, "usage");
}
