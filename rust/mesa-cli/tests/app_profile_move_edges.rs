//! The app cases of `mesa profile move` where one thing hangs on another: what a note shows, a bot the
//! target has already, a view two projects follow, and two moves of one project.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::moves::{MOVE, four_projects, holds_nothing_else, keys, moved, note, tree};
use serde_json::{Value, json};

/// The profile work with a vault and nothing in it.
fn target(live: &Live) {
    let vault = live.home.join("work-vault").display().to_string();
    live.json(
        &["profile", "create", "work", "--vault", &vault, "--json"],
        &[],
    );
}

fn go(live: &Live) -> Value {
    live.json(&[&MOVE[..], &["--yes", "--json"]].concat(), &[])["data"].clone()
}

fn why<'a>(said: &'a Value, list: &str, key: &str) -> &'a str {
    let mut all = said[list].as_array().unwrap().iter();
    let unit = all.find(|u| u["key"] == key);
    unit.unwrap_or_else(|| panic!("no {key} in {list}: {said:#}"))["why"]
        .as_str()
        .unwrap()
}

#[test]
fn what_a_note_shows_is_read_before_it_goes() {
    let live = four_projects();
    live.write("vault/raw/export.csv", "boat,owner\nLark,quiet-harbor\n");
    live.write("vault/raw/both.png", "not really a picture");
    live.write("vault/raw/lantern-cove plan.pdf", "not really a plan");
    note(
        &live,
        "wiki/Lamp list.md",
        Some("lantern-cove"),
        "![[export.csv]] ![[both.png]]",
    );
    let canvas =
        json!({"nodes": [{"id": "a", "type": "file", "file": "raw/both.png"}], "edges": []});
    live.write("vault/wiki/Board.canvas", &canvas.to_string());
    let said = moved(&live, &["--yes"]);
    assert!(why(&said, "asks", "note:raw/export.csv").contains("it also mentions quiet-harbor"));
    why(&said, "asks", "note:raw/both.png");
    why(&said, "asks", "note:raw/lantern-cove plan.pdf");
    holds_nothing_else(&live);
}

#[test]
fn the_path_of_a_note_that_stays_is_not_written() {
    let live = four_projects();
    target(&live);
    note(
        &live,
        "projects/quiet-harbor/plan.md",
        Some("quiet-harbor"),
        "Of the harbor.",
    );
    note(
        &live,
        "wiki/Lamp list.md",
        Some("lantern-cove"),
        "After [[plan]].",
    );
    live.write("work-vault/wiki/plan.md", "Another plan\n");
    go(&live);
    assert!(
        live.read("work-vault/wiki/Lamp list.md")
            .contains("After [[plan]].")
    );
    holds_nothing_else(&live);
}

#[test]
fn a_link_that_would_lead_to_another_note_gets_its_whole_path() {
    let live = four_projects();
    target(&live);
    live.write("work-vault/raw/Lamp oil.md", "Another lamp oil\n");
    go(&live);
    let text = live.read("work-vault/wiki/decisions/Tide tables.md");
    assert!(text.contains("See [[wiki/Lamp oil]]"), "{text}");
}

#[test]
fn a_bot_the_target_has_by_that_name_keeps_its_sessions_here() {
    let live = four_projects();
    target(&live);
    let args = [
        "--profile",
        "work",
        "bots",
        "create",
        "scout",
        "--purpose",
        "Another.",
        "--json",
    ];
    live.json(&args, &[]);
    let mut record: Value =
        serde_json::from_str(&live.read(".mesa/default/sessions/a1a1a1a1.json")).unwrap();
    record["bot"] = json!("scout");
    live.write(".mesa/default/sessions/a1a1a1a1.json", &record.to_string());
    let said = go(&live);
    assert!(
        keys(&said, "clashes").contains(&"bot:scout".to_owned()),
        "{said:#}"
    );
    assert_eq!(
        why(&said, "asks", "session:a1a1a1a1"),
        "it belongs to the bot scout, which stays"
    );
    assert!(!live.home.join(".mesa/work/sessions/a1a1a1a1.json").exists());
}

#[test]
fn a_project_the_target_has_with_other_settings_is_a_clash() {
    let live = four_projects();
    target(&live);
    let text = live.read(".mesa/default/registry.yaml");
    let text = text.replace(
        "name: lantern-cove\n",
        "name: lantern-cove\n    label: The Cove\n",
    );
    live.write(".mesa/default/registry.yaml", &text);
    let path = live.home.join("code/lantern-cove");
    let there = format!(
        "projects:\n  - name: lantern-cove\n    path: {}\n",
        path.display()
    );
    live.write(".mesa/work/registry.yaml", &there);
    let said = go(&live);
    assert!(why(&said, "clashes", "project:lantern-cove").contains("already"));
    let id = said["move"].as_str().unwrap();
    live.json(&["profile", "moves", "finish", id, "--yes", "--json"], &[]);
    assert!(
        live.read(".mesa/default/registry.yaml")
            .contains("The Cove")
    );
}

#[test]
fn a_view_the_target_had_stays_when_the_copy_goes() {
    let live = four_projects();
    target(&live);
    let view =
        json!({"name": "Lamps", "provider": "jira", "site": "tide.example", "jql": "text ~ lamps"});
    live.write(
        ".mesa/work/tickets.yaml",
        &json!({"views": [view]}).to_string(),
    );
    let follows =
        json!({"lantern-cove": ["Lamps"], "tide-mill": ["Lamps"], "quiet-harbor": ["Lamps"]});
    let ours = json!({"views": [view], "follows": follows});
    live.write(".mesa/default/tickets.yaml", &ours.to_string());
    let said = go(&live);
    assert!(live.read(".mesa/work/tickets.yaml").contains("tide-mill"));
    let id = said["move"].as_str().unwrap();
    live.json(&["profile", "moves", "undo", id, "--yes", "--json"], &[]);
    let left = live.read(".mesa/work/tickets.yaml");
    assert!(
        left.contains("Lamps") && !left.contains("tide-mill"),
        "{left}"
    );
    // And a view that another project here follows stays when the original goes.
    let id = go(&live)["move"].as_str().unwrap().to_owned();
    live.json(&["profile", "moves", "finish", &id, "--yes", "--json"], &[]);
    let left = live.read(".mesa/default/tickets.yaml");
    assert!(
        left.contains("text ~ lamps") && !left.contains("tide-mill"),
        "{left}"
    );
}

#[test]
fn taking_a_second_move_back_lets_no_record_of_the_first_out() {
    let live = four_projects();
    target(&live);
    let one = [
        "profile",
        "move",
        "lantern-cove",
        "--to",
        "work",
        "--yes",
        "--json",
    ];
    live.json(&one, &[]);
    let held = |live: &Live| -> Value {
        serde_json::from_str(&live.read(".mesa/work/audit/moved.json")).unwrap()
    };
    let first = held(&live);
    live.write(".mesa/default/handoffs/a1a1a1a1.md", "Written since\n");
    let second = go(&live)["move"].as_str().unwrap().to_owned();
    assert!(tree(&live, ".mesa/work").contains_key("handoffs/a1a1a1a1.md"));
    live.json(
        &["profile", "moves", "undo", &second, "--yes", "--json"],
        &[],
    );
    let after = tree(&live, ".mesa/work");
    assert!(!after.contains_key("handoffs/a1a1a1a1.md"));
    assert!(after.contains_key("sessions/a1a1a1a1.json"));
    assert_eq!(held(&live), first);
}

#[test]
fn a_second_run_follows_what_changed_and_keeps_what_the_target_set() {
    let live = four_projects();
    target(&live);
    let tickets =
        |prompts: Value| json!({"follows": {"lantern-cove": []}, "prompts": prompts}).to_string();
    let file = ".mesa/default/tickets.yaml";
    live.write(file, &tickets(json!({"lantern-cove": "trim"})));
    go(&live);
    assert!(live.read(".mesa/work/tickets.yaml").contains("trim"));
    live.write(file, &tickets(json!({})));
    let label = |profile: &str, more: &str| {
        let path = format!(".mesa/{profile}/registry.yaml");
        let own = live.home.join("code/lantern-cove").display().to_string();
        let text = live
            .read(&path)
            .replace(&own, &format!("{own}\n    {more}"));
        live.write(&path, &text);
    };
    label("work", "visits: 7");
    label("default", "label: The Cove");
    let said = go(&live);
    assert!(!live.read(".mesa/work/tickets.yaml").contains("trim"));
    let registry = live.read(".mesa/work/registry.yaml");
    assert!(
        registry.contains("visits: 7") && registry.contains("The Cove"),
        "{registry}"
    );
    // A file and an item that are new since keep the session and the bot here.
    live.write(".mesa/default/handoffs/a1a1a1a1.md", "Written since\n");
    let item = [
        "bots", "items", "add", "scout", "New", "--done", "It is.", "--json",
    ];
    live.json(&item, &[]);
    let id = said["move"].as_str().unwrap();
    let done = live.json(&["profile", "moves", "finish", id, "--yes", "--json"], &[]);
    let stays = keys(&done["data"], "stays");
    for key in ["session:a1a1a1a1", "bot:scout", "project:lantern-cove"] {
        assert!(stays.contains(&key.to_owned()), "{done:#}");
    }
}
