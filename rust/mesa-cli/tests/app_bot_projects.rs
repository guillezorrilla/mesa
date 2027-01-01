//! The app cases of a bot with several projects, one kept to its projects, and one made like another.

use crate::common;

use common::Live;
use common::bots::{done, inside, mesa, refused, scheduled, scout, set, tick, with_claude};
use serde_json::{Value, json};

const KEPT: &str = "kept to its projects";

/// A registered project with one commit.
fn project(live: &Live, name: &str) {
    let dir = live.home.join("code").join(name);
    live.write(
        &format!("code/{name}/mesa.yaml"),
        &format!("name: {name}\n"),
    );
    live.git(&dir, &["init", "--quiet", "--initial-branch", "main"]);
    live.git(&dir, &["add", "."]);
    live.git(&dir, &["commit", "--quiet", "-m", "Start"]);
    live.json(&["register", dir.to_str().unwrap(), "--json"], &[]);
}

/// scout on lantern-cove and tide-pool, kept to them, with lark-nest registered too, and its session.
fn kept(live: &Live) {
    for name in ["tide-pool", "lark-nest"] {
        project(live, name);
    }
    set(
        live,
        &["otherProjects", "tide-pool", "onlyProjects", "true"],
    );
    live.session(
        "home0001",
        json!({"bot": "scout", "project": "lantern-cove"}),
    );
}

/// `mesa automations add` of a daily rule of scout on `project`.
fn rule(name: &str, project: &str) -> String {
    json!({"name": name, "project": project, "bot": "scout", "enabled": true, "when": "cron",
        "cron": "0 9 * * *", "run": "ask", "prompt": "Count the boats"})
    .to_string()
}

#[test]
fn a_bot_kept_to_its_projects_starts_no_worker_in_another() {
    let live = with_claude();
    kept(&live);
    let env = inside("home0001");
    for args in [
        vec!["worker", "lark-nest", "count the boats"],
        vec!["open", "lark-nest", "--goal", "count the boats"],
        vec![
            "open",
            "tide-pool",
            "--goal",
            "count the boats",
            "--with",
            "lark-nest",
        ],
        vec!["open", "--general", "--goal", "count the boats"],
        // Where one that does code work itself would do it.
        vec!["worktrees", "create", "lark-nest", "boats"],
    ] {
        let (code, message) = refused(&live, &args, &env);
        assert_eq!(code, "usage", "{args:?}: {message}");
        assert!(message.contains(KEPT), "{args:?}: {message}");
        assert!(message.contains("lantern-cove, tide-pool"), "{message}");
    }
    let bots = done(&live, &["show", "scout"]);
    assert_eq!(bots["sessions"].as_array().unwrap().len(), 1, "{bots}");
    let worker = ["worker", "tide-pool", "count the boats", "--full"];
    assert_eq!(mesa(&live, &worker, &env)["project"], "tide-pool");
    // The person is not kept, and neither is a bot with the switch off.
    let open = ["open", "lark-nest", "--goal", "count the boats"];
    mesa(&live, &open, &[]);
    let person = ["worker", "lark-nest", "count the boats", "--full"];
    set(&live, &["onlyProjects", "false", "--widen"]);
    assert_eq!(mesa(&live, &person, &env)["project"], "lark-nest");
}

#[test]
fn a_bot_kept_to_its_projects_has_no_rule_in_another() {
    let live = Live::new();
    scout(&live);
    project(&live, "lark-nest");
    mesa(
        &live,
        &["automations", "add", &rule("scout early", "lark-nest")],
        &[],
    );
    let set = set(&live, &["onlyProjects", "true"]);
    assert_eq!(set["stopped"], json!(["scout early"]));
    let (_, message) = refused(
        &live,
        &["automations", "add", &rule("scout late", "lark-nest")],
        &[],
    );
    assert!(message.contains(KEPT), "{message}");
    mesa(
        &live,
        &["automations", "add", &rule("scout daily", "lantern-cove")],
        &[],
    );
    // One it had before the switch does not run.
    scheduled(&live);
    let out = tick(&live).to_string();
    assert!(out.contains(KEPT), "{out}");
}

#[test]
fn a_bot_kept_to_its_projects_changes_no_ticket_of_another() {
    let live = Live::new();
    scout(&live);
    kept(&live);
    let env = inside("home0001");
    live.write(
        ".mesa/default/tickets.yaml",
        "views:\n  - {name: Quay, provider: github, repo: tide-co/quay}\n  - {name: Nest, provider: github, repo: tide-co/nest}\nfollows: {tide-pool: [Quay], lark-nest: [Nest]}\n",
    );
    for args in [
        vec!["tickets", "comment", "github:tide-co/nest#12", "Seen"],
        vec!["tickets", "move", "github:tide-co/nest#12", "done"],
        vec!["tickets", "progress", "github:tide-co/nest#12"],
        vec!["tickets", "assign", "github:tide-co/nest#12"],
    ] {
        let (_, message) = refused(&live, &args, &env);
        assert!(message.contains(KEPT), "{args:?}: {message}");
        // Its own gets as far as the tracker, which this home cannot reach.
        let own = args.iter().map(|a| a.replace("nest", "quay"));
        let own: Vec<String> = own.collect();
        let own: Vec<&str> = own.iter().map(String::as_str).collect();
        let (_, out, _) = live.run(&own, "", &env);
        assert!(!out.contains(KEPT), "{own:?}: {out}");
    }
}

#[test]
fn a_bot_kept_to_its_projects_searches_their_notes_and_its_own() {
    let live = Live::new();
    scout(&live);
    kept(&live);
    for name in ["lantern-cove", "tide-pool", "lark-nest"] {
        live.write(
            &format!("vault/projects/{name}/decisions/2026-01-02-brass.md"),
            &format!("---\ncreated: 2026-01-02\nproject: {name}\n---\n\nThe brass bell rings.\n"),
        );
    }
    live.write(
        "vault/bots/scout/bell.md",
        "---\ncreated: 2026-01-02\n---\n\nThe brass bell is mine.\n",
    );
    let paths = |env: &[(&str, &str)]| -> Vec<String> {
        let found = mesa(&live, &["vault", "search", "brass", "bell"], env);
        let items = found["items"].as_array().unwrap().iter();
        items
            .map(|i| i["path"].as_str().unwrap().to_owned())
            .collect()
    };
    let env = inside("home0001");
    let (person, bot) = (paths(&[]), paths(&env));
    assert!(person.iter().any(|p| p.contains("lark-nest")), "{person:?}");
    assert!(!bot.iter().any(|p| p.contains("lark-nest")), "{bot:?}");
    for own in ["lantern-cove", "tide-pool", "bots/scout/"] {
        assert!(bot.iter().any(|p| p.contains(own)), "{own}: {bot:?}");
    }
    let (_, message) = refused(&live, &["vault", "context", "lark-nest"], &env);
    assert!(message.contains(KEPT), "{message}");
}

#[test]
fn only_the_person_sets_the_projects_and_one_project_stays_as_it_was() {
    let live = Live::new();
    let bot = scout(&live);
    assert!(
        bot.get("otherProjects").is_none() && bot.get("onlyProjects").is_none(),
        "{bot}"
    );
    kept(&live);
    let change = ["bots", "set", "scout", "onlyProjects", "false"];
    assert_ne!(refused(&live, &change, &inside("home0001")).0, "internal");
    // Off lets it do more, so it takes --widen.
    let (_, message) = refused(&live, &change, &[]);
    assert!(message.contains("--widen"), "{message}");
    let unknown = ["bots", "set", "scout", "otherProjects", "no-such"];
    refused(&live, &unknown, &[]);
    // One unregistered since stops no other change.
    mesa(&live, &["unregister", "tide-pool"], &[]);
    set(&live, &["muted", "true"]);
    project(&live, "harbour-lights");

    // Made with several, it is kept to them unless the person says not.
    let many = [
        "create",
        "wren",
        "--project",
        "harbour-lights",
        "--other-projects",
        "lark-nest,harbour-lights",
    ];
    let wren = done(&live, &many);
    assert_eq!(wren["otherProjects"], json!(["lark-nest"]));
    assert_eq!(wren["onlyProjects"], true);
    let free = [
        "create",
        "tern",
        "--project",
        "harbour-lights",
        "--other-projects",
        "lark-nest",
        "--only-projects",
        "false",
    ];
    assert_eq!(done(&live, &free)["onlyProjects"], Value::Bool(false));
}

#[test]
fn a_bot_made_like_another_gets_its_purpose_settings_and_rules_off() {
    let live = Live::new();
    scout(&live);
    for name in ["tide-pool", "lark-nest"] {
        project(&live, name);
    }
    set(
        &live,
        &[
            "model",
            "sonnet",
            "maxWorkers",
            "2",
            "askers",
            "github:pebble",
            "asks.jira",
            "off",
        ],
    );
    mesa(
        &live,
        &["automations", "add", &rule("scout daily", "lantern-cove")],
        &[],
    );
    live.write(
        "vault/bots/scout/bell.md",
        "---\ncreated: 2026-01-02\n---\n\nThe brass bell is mine.\n",
    );
    let like = [
        "create",
        "wren",
        "--like",
        "scout",
        "--project",
        "tide-pool",
        "--other-projects",
        "lark-nest",
    ];
    let wren = done(&live, &like);
    assert_eq!(
        (&wren["model"], &wren["maxWorkers"]),
        (&json!("sonnet"), &json!(2))
    );
    assert_eq!(wren["asksOff"], json!(["jira"]));
    assert!(
        wren.get("askers").is_none() && wren["goals"] == json!([]),
        "{wren}"
    );
    assert_eq!(wren["onlyProjects"], true);
    assert_eq!(wren["skipped"], json!([]));
    let rule = &wren["rules"][0];
    assert_eq!(
        (
            &rule["name"],
            &rule["project"],
            &rule["bot"],
            &rule["enabled"]
        ),
        (
            &json!("wren daily"),
            &json!("tide-pool"),
            &json!("wren"),
            &json!(false)
        )
    );
    assert!(
        live.read("vault/bots/wren.md")
            .contains("Watch the tide tables.")
    );
    assert!(!live.home.join("vault/bots/wren").exists());
    for (name, flag) in [("gull", "--dry-run"), ("scout", "--connect-later")] {
        refused(
            &live,
            &["bots", "create", name, "--like", "scout", flag],
            &[],
        );
    }
    // The note of a bot that was removed has its memory.
    done(&live, &["remove", "wren"]);
    let (_, message) = refused(&live, &["bots", "create", "wren", "--like", "scout"], &[]);
    assert!(message.contains("bots/wren.md already"), "{message}");
    // The one it was made from is as it was.
    let rules = mesa(&live, &["automations", "list"], &[]);
    assert!(rules.to_string().contains("scout daily"), "{rules}");
}
