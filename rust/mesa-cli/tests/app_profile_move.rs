//! The app cases of `mesa profile move`: two of four projects copied to another profile, the original
//! removed, the copy taken back, and what goes wrong on the way (ADR-0047).
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::bots::refused;
use common::moves::{
    MOVE, four_projects, go, holds_nothing_else, keys, moved, moves, note, profile, target,
};
use serde_json::{Value, json};

#[test]
fn what_would_move_is_said_and_nothing_is_changed() {
    let live = four_projects();
    let before = profile(&live, "default", "vault");
    let said = moved(&live, &["--dry-run"]);
    assert_eq!(said["to"]["new"], true);
    assert_eq!(said["copied"], false);
    assert_eq!(
        keys(&said, "goes"),
        [
            "automation:nightly",
            "bot:scout",
            "import:raw/Imported tides.md",
            "note:raw/lamp.png",
            "note:wiki/Lamp oil.md",
            "note:wiki/decisions/Tide tables.md",
            "project:lantern-cove",
            "project:tide-mill",
            "prompt:trim",
            // Of the home every case starts with.
            "receipt:01KDXA0000000000000000000A",
            "receipt:01KDXB000000000000000000M1",
            "session:a1a1a1a1",
            "session:b2b2b2b2",
        ],
        "{said:#}"
    );
    // And the Receipt of making the bot, which has no project of its own.
    let mut asks = keys(&said, "asks");
    asks.retain(|key| !key.starts_with("receipt:"));
    assert_eq!(keys(&said, "asks").len(), asks.len() + 1);
    assert_eq!(
        asks,
        [
            "note:wiki/Both.md",
            "note:wiki/Nobody.md",
            "prompt:review",
            "session:c3c3c3c3"
        ]
    );
    assert_eq!(
        said["asks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["key"] == "note:wiki/Both.md")
            .unwrap()["why"],
        "it also mentions quiet-harbor"
    );
    // A person reads the titles: no brackets of a link, and not the note a Receipt ends in.
    assert!(
        said["asks"]
            .to_string()
            .contains("\"title\":\"Made bot scout\"")
    );
    assert_eq!(keys(&said, "running"), ["session:e5e5e5e5"]);
    assert_eq!(profile(&live, "default", "vault"), before);
    assert!(!live.home.join(".mesa/work").exists() && !live.home.join("work-vault").exists());
}

#[test]
fn the_chosen_projects_go_and_nothing_else_does() {
    let live = four_projects();
    let before = profile(&live, "default", "vault");
    let said = moved(&live, &["--yes"]);
    assert_eq!(said["copied"], true);
    assert_eq!(profile(&live, "default", "vault"), before);
    holds_nothing_else(&live);

    let registry = live.read(".mesa/work/registry.yaml");
    assert!(
        registry.contains("lantern-cove") && registry.contains("tide-mill"),
        "{registry}"
    );
    for path in [
        "wiki/Lamp oil.md",
        "wiki/decisions/Tide tables.md",
        "raw/Imported tides.md",
        "raw/lamp.png",
    ] {
        assert_eq!(
            live.read(&format!("work-vault/{path}")),
            live.read(&format!("vault/{path}"))
        );
    }
    assert!(live.read("work-vault/index.md").contains("Lamp oil"));
    let receipt = "receipts/2026/01/20260102T101500Z-action-01KDXB000000000000000000M1.md";
    let next = live
        .read(&format!("vault/{receipt}"))
        .replace("profile: default", "profile: work");
    assert_eq!(live.read(&format!("work-vault/{receipt}")), next);
    let record: Value =
        serde_json::from_str(&live.read(".mesa/work/sessions/b2b2b2b2.json")).unwrap();
    assert_eq!(record["archivedAt"], "2026-01-03T10:00:00.000Z");
    assert_eq!(
        live.read(".mesa/work/sessions/logs/a1a1a1a1.log"),
        "trimmed\n"
    );
    let usage: Value = serde_json::from_str(&live.read(".mesa/work/usage/2026-01.json")).unwrap();
    assert_eq!(usage[0]["id"], "a1a1a1a1-row");
    let work =
        |args: &[&str]| live.json(&[&["--profile", "work"], args, &["--json"]].concat(), &[]);
    let bots = work(&["bots", "list"])["data"].clone();
    assert!(
        bots[0]["name"] == "scout" && bots[0]["paused"].is_object(),
        "{bots:#}"
    );
    let rules = work(&["automations", "list"])["data"].clone();
    assert!(rules.to_string().contains("\"enabled\":false"), "{rules:#}");
    assert_eq!(work(&["prompts"])["data"][0]["name"], "trim");
    assert_eq!(work(&["vault", "health"])["ok"], true);
}

#[test]
fn a_second_run_places_nothing_again_and_takes_what_the_person_says() {
    let live = four_projects();
    let first = moved(&live, &["--yes"]);
    let copied = profile(&live, "work", "work-vault");
    let again = moved(&live, &["--yes"]);
    assert_eq!(again["move"], first["move"]);
    assert!(
        again["goes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|u| u["there"] == true),
        "{again:#}"
    );
    assert_eq!(profile(&live, "work", "work-vault"), copied);
    let said = moved(&live, &["--yes", "--take", "note:wiki/Nobody.md"]);
    assert!(keys(&said, "goes").contains(&"note:wiki/Nobody.md".to_owned()));
    assert!(live.home.join("work-vault/wiki/Nobody.md").exists());
    let (code, _) = refused(
        &live,
        &[&MOVE[..], &["--dry-run", "--take", "note:wiki/Typo.md"]].concat(),
        &[],
    );
    assert_eq!(code, "usage");
}

#[test]
fn an_interrupted_move_leaves_the_original_whole_and_goes_on() {
    let live = four_projects();
    let before = profile(&live, "default", "vault");
    moved(&live, &["--yes"]);
    let whole = profile(&live, "work", "work-vault");
    // As a move that was cut off among the files: the later ones and every list are missing.
    let id = moves(&live)[0]["id"].as_str().unwrap().to_owned();
    let path = format!(".mesa/default/moves/{id}.json");
    let mut journal: Value = serde_json::from_str(&live.read(&path)).unwrap();
    journal["state"] = json!("copying");
    live.write(&path, &journal.to_string());
    for gone in [
        ".mesa/work/registry.yaml",
        ".mesa/work/bots.json",
        ".mesa/work/prompts.json",
        "work-vault/wiki/Lamp oil.md",
        ".mesa/work/sessions/b2b2b2b2.json",
    ] {
        let _ = std::fs::remove_file(live.home.join(gone));
    }
    live.write(".mesa/work/registry.yaml", "projects: []\n");
    let (_, message) = refused(&live, &["profile", "moves", "finish", &id, "--yes"], &[]);
    assert!(message.contains("cut off"), "{message}");
    assert_eq!(profile(&live, "default", "vault"), before);
    moved(&live, &["--yes"]);
    let [own, vault] = profile(&live, "work", "work-vault");
    assert_eq!(vault, whole[1]);
    assert_eq!(own["prompts.json"], whole[0]["prompts.json"]);
    assert_eq!(
        own["sessions/b2b2b2b2.json"],
        whole[0]["sessions/b2b2b2b2.json"]
    );
    assert_eq!(moves(&live)[0]["state"], "copied");
}

#[test]
fn a_folder_that_takes_no_file_stops_the_move_with_the_original_whole() {
    use std::os::unix::fs::PermissionsExt;
    let live = four_projects();
    let before = profile(&live, "default", "vault");
    target(&live);
    let wiki = live.home.join("work-vault/wiki");
    let mode =
        |mode| std::fs::set_permissions(&wiki, std::fs::Permissions::from_mode(mode)).unwrap();
    mode(0o500);
    refused(&live, &[&MOVE[..], &["--yes"]].concat(), &[]);
    mode(0o700);
    assert_eq!(profile(&live, "default", "vault"), before);
    assert_eq!(moves(&live)[0]["state"], "copying");
    assert_eq!(go(&live, &["--yes"])["copied"], true);
    assert_eq!(moves(&live).as_array().unwrap().len(), 1);
    holds_nothing_else(&live);
}

#[test]
fn what_the_target_has_already_is_listed_and_left() {
    let live = four_projects();
    target(&live);
    live.write("work-vault/wiki/Lamp oil.md", "Another lamp oil\n");
    let save = [
        "--profile",
        "work",
        "prompts",
        "save",
        "trim",
        "Another trim",
        "--json",
    ];
    live.json(&save, &[]);
    let other = live.home.join("elsewhere");
    let entry = format!(
        "projects:\n  - name: tide-mill\n    path: {}\n",
        other.display()
    );
    live.write(".mesa/work/registry.yaml", &entry);
    let said = go(&live, &["--yes"]);
    // The other tide-mill keeps its name, so ours stays, and so does its note.
    assert_eq!(
        keys(&said, "clashes"),
        ["project:tide-mill", "prompt:trim"],
        "{said:#}"
    );
    assert_eq!(said["projects"], json!(["lantern-cove"]));
    assert_eq!(
        live.read("work-vault/wiki/Lamp oil.md"),
        "Another lamp oil\n"
    );
    assert!(
        live.read(".mesa/work/prompts.json")
            .contains("Another trim")
    );
    assert!(live.read(".mesa/work/registry.yaml").contains("elsewhere"));
}

#[test]
fn the_original_goes_on_a_yes_of_its_own() {
    let live = four_projects();
    let before = profile(&live, "default", "vault");
    let said = moved(&live, &["--yes"]);
    let id = said["move"].as_str().unwrap();
    let copied = profile(&live, "work", "work-vault");
    let (code, _) = refused(&live, &["profile", "moves", "finish", id], &[]);
    assert_eq!(code, "usage");
    assert_eq!(profile(&live, "default", "vault"), before);
    // One note is written to in between: it stays, and so does its project's entry.
    note(
        &live,
        "wiki/Lamp oil.md",
        Some("tide-mill"),
        "Written since.",
    );
    let finish = ["profile", "moves", "finish", id, "--yes", "--json"];
    let done = live.json(&finish, &[])["data"].clone();
    let stays = keys(&done, "stays");
    assert_eq!(
        stays,
        [
            "note:wiki/Lamp oil.md",
            "project:lantern-cove",
            "project:tide-mill"
        ],
        "{done:#}"
    );
    assert!(live.home.join("vault/wiki/Lamp oil.md").exists());
    assert!(
        !live
            .home
            .join(".mesa/default/sessions/a1a1a1a1.json")
            .exists()
    );
    assert_eq!(profile(&live, "work", "work-vault"), copied);
    // It is copied too, the running session ends, and then the rest goes.
    let ended = json!({"endedAt": "2026-01-04T11:00:00.000Z"});
    live.session("e5e5e5e5", ended);
    moved(&live, &["--yes"]);
    assert!(
        live.read("work-vault/wiki/Lamp oil.md")
            .contains("Written since.")
    );
    let done = live.json(&finish, &[])["data"].clone();
    assert_eq!(done["stays"], json!([]), "{done:#}");
    // The note, its project, the session that ended and the other project: what went before is not counted.
    assert_eq!(done["removed"], 4, "{done:#}");
    assert_eq!(moves(&live)[0]["state"], "finished");
    let registry = live.read(".mesa/default/registry.yaml");
    assert!(
        !registry.contains("lantern-cove") && registry.contains("quiet-harbor"),
        "{registry}"
    );
    let [own, vault] = profile(&live, "default", "vault");
    for path in ["wiki/Boat list.md", "wiki/Both.md", "wiki/Nobody.md"] {
        assert_eq!(vault[path], before[1][path]);
    }
    assert_eq!(
        own["sessions/d4d4d4d4.json"],
        before[0]["sessions/d4d4d4d4.json"]
    );
    let usage = &own["usage/2026-01.json"];
    assert!(usage.contains("d4d4d4d4-row") && !usage.contains("a1a1a1a1-row"));
    assert!(!own.contains_key("usage.json"));
    assert!(own["prompts.json"].contains("boats") && !own["prompts.json"].contains("trim"));
    let (_, message) = refused(&live, &["profile", "moves", "undo", id, "--yes"], &[]);
    assert!(message.contains("move the projects back"), "{message}");
}

#[test]
fn a_bots_items_get_numbers_of_their_own_and_tickets_go_with_their_project() {
    let live = four_projects();
    let item = |profile: &str, bot: &str, title: &str| {
        let args = [
            "--profile",
            profile,
            "bots",
            "items",
            "add",
            bot,
            title,
            "--done",
            "It is.",
            "--json",
        ];
        live.json(&args, &[]);
    };
    item("default", "mate", "Paint the boat");
    item("default", "scout", "Read the tide");
    // The command asks the tracker about a view, so the file is written here.
    let view = |name: &str| json!({"name": name, "provider": "jira", "site": "tide.example", "jql": format!("text ~ {name}")});
    let tickets = json!({
        "views": [view("Lamps"), view("Boats")],
        "follows": {"lantern-cove": ["Lamps"], "quiet-harbor": ["Boats"]},
    });
    live.write(".mesa/default/tickets.yaml", &tickets.to_string());
    target(&live);
    live.json(
        &[
            "--profile",
            "work",
            "bots",
            "create",
            "keeper",
            "--purpose",
            "Keep.",
            "--json",
        ],
        &[],
    );
    item("work", "keeper", "One");
    item("work", "keeper", "Two");
    moved(&live, &["--yes"]);
    let items = |profile: &str| {
        let tasks: Value =
            serde_json::from_str(&live.read(&format!(".mesa/{profile}/tasks.json"))).unwrap();
        let all = tasks["tasks"].as_array().unwrap().iter();
        let all = all.filter(|t| t["number"].is_u64());
        all.map(|t| {
            (
                t["title"].as_str().unwrap().to_owned(),
                t["number"].as_u64().unwrap(),
            )
        })
        .collect::<Vec<_>>()
    };
    let of = |title: &str, number| (title.to_owned(), number);
    assert_eq!(
        items("work"),
        [of("One", 1), of("Two", 2), of("Read the tide", 3)]
    );
    let tickets = live.read(".mesa/work/tickets.yaml");
    assert!(
        tickets.contains("Lamps") && !tickets.contains("Boats"),
        "{tickets}"
    );
    let copied = profile(&live, "work", "work-vault");
    let id = moves(&live)[0]["id"].as_str().unwrap().to_owned();
    moved(&live, &["--yes"]);
    assert_eq!(profile(&live, "work", "work-vault"), copied);
    live.json(&["profile", "moves", "undo", &id, "--yes", "--json"], &[]);
    assert_eq!(items("work"), [of("One", 1), of("Two", 2)]);
    assert!(!live.read(".mesa/work/tickets.yaml").contains("Lamps"));
}

#[test]
fn a_copy_is_taken_back() {
    let live = four_projects();
    target(&live);
    let before = profile(&live, "default", "vault");
    let target = profile(&live, "work", "work-vault");
    let said = moved(&live, &["--yes"]);
    let id = said["move"].as_str().unwrap();
    // What changed there stays, and goes once it is as it was.
    let lamp = live.read("work-vault/wiki/Lamp oil.md");
    live.write("work-vault/wiki/Lamp oil.md", &format!("{lamp}More."));
    let undo = ["profile", "moves", "undo", id, "--yes", "--json"];
    let first = live.json(&undo, &[])["data"].clone();
    let left = moves(&live)[0]["left"].clone();
    assert_eq!(left, json!({"how": "undo", "stays": first["stays"]}));
    let (_, listed, _) = live.run(&["profile", "moves"], "", &[]);
    assert!(
        listed.contains("still in work: ") && listed.contains("it changed in work since"),
        "{listed}"
    );
    live.write("work-vault/wiki/Lamp oil.md", &lamp);
    let undone = live.json(&undo, &[])["data"].clone();
    assert_eq!(undone["stays"], json!([]), "{undone:#}");
    assert_eq!(moves(&live)[0]["left"], Value::Null);
    let stayed = first["stays"].as_array().unwrap().len();
    assert_eq!(undone["removed"], stayed, "{first:#} {undone:#}");
    assert_eq!(profile(&live, "default", "vault"), before);
    let [own, vault] = profile(&live, "work", "work-vault");
    assert_eq!(vault, target[1]);
    let names = |all: &std::collections::BTreeMap<String, String>| -> Vec<String> {
        let own = all.keys().filter(|p| p.starts_with("sessions/"));
        own.cloned().collect()
    };
    assert_eq!(names(&own), names(&target[0]));
    for word in ["lantern-cove", "tide-mill", "scout", "trim"] {
        // The log keeps that they came and left.
        let mut files = own.iter().filter(|(path, _)| !path.starts_with("audit/"));
        let held = files.find(|(_, text)| text.contains(word));
        assert!(held.is_none(), "{word}: {held:?}");
    }
}

#[test]
fn only_a_person_moves_projects() {
    let live = four_projects();
    let session = [("MESA_SESSION_ID", "a1a1a1a1"), ("MESA_PROFILE", "default")];
    for args in [
        &[&MOVE[..], &["--dry-run"]].concat()[..],
        &["profile", "moves", "finish", "x", "--yes"],
    ] {
        let (code, message) = refused(&live, args, &session);
        assert!(
            code == "usage" && message.contains("a person's to do"),
            "{message}"
        );
    }
    let (code, _) = refused(
        &live,
        &["profile", "move", "nowhere", "--to", "work", "--dry-run"],
        &[],
    );
    assert_eq!(code, "not_found");
    let (code, _) = refused(
        &live,
        &["profile", "move", "my-app", "--to", "default", "--dry-run"],
        &[],
    );
    assert_eq!(code, "usage");
}

#[test]
fn the_text_counts_right_and_says_what_to_do_with_a_session_that_has_not_ended() {
    let live = four_projects();
    let (_, out, err) = live.run(&[&MOVE[..], &["--dry-run"]].concat(), "", &[]);
    assert!(out.contains("2 projects"), "{out}{err}");
    for bad in ["2 project,", "1 sessions", "  :", "still running"] {
        assert!(!out.contains(bad), "{bad:?} in {out}");
    }
    assert!(out.contains("End each one with mesa stop, also one whose terminal is gone"));
}
