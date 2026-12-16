//! The app cases of a bot written to a file and made from one (ADR-0039).
#![cfg(debug_assertions)]

mod common;

use common::bots::{done, inside, refused, scout, set};
use common::{Live, case};
use serde_json::{Value, json};

const FILE: &str = "scout.bot.json";

#[test]
fn bots_import_help() {
    case("bots-import-help", &["bots", "import", "--help"], 0);
}

fn path(live: &Live, file: &str) -> String {
    live.home.join(file).to_str().unwrap().to_owned()
}

/// `scout` with all a bot can have, and a secret in its memory.
fn rich() -> Live {
    let live = Live::new();
    scout(&live);
    set(
        &live,
        &["model", "opus", "skills", "mesa", "permissionMode", "trust"],
    );
    done(&live, &["goals", "add", "scout", "Keep the tables right"]);
    let measure = ["--measure", "wrong heights", "--target", "0"];
    let milestone = ["milestones", "add", "scout", "g1", "None wrong"];
    done(&live, &[&milestone[..], &measure].concat());
    done(
        &live,
        &["reading", "scout", "m1", "41", "--note", "PLANTED"],
    );
    done(&live, &["remember", "scout", "The gate code is PLANTED"]);
    done(
        &live,
        &["checkins", "scout", "--daily", "on", "--weekly", "friday"],
    );
    let rule = r#"{name: tides, when: pr, pr: opened, run: ask, bot: scout, prompt: "Read PLACE/tides.md and HOME/.mesa/default/x"}"#;
    let projects = live.json(&["projects", "--json"], &[])["data"].clone();
    let projects = projects.as_array().unwrap();
    let cove = projects.iter().find(|p| p["name"] == "lantern-cove");
    let rule = rule.replace("PLACE", cove.unwrap()["path"].as_str().unwrap());
    let rule = rule.replace("HOME", live.home.to_str().unwrap());
    live.json(&["automations", "add", &rule, "--json"], &[]);
    live
}

fn export(live: &Live, name: &str, file: &str) -> Value {
    let out = path(live, file);
    let args = ["export", name, "--out", &out, "--yes"];
    done(
        live,
        &[&args[..], &["--lessons", "Heights are in metres"]].concat(),
    );
    serde_json::from_str(&live.read(file)).unwrap()
}

#[test]
fn a_file_has_what_the_bot_is_and_nothing_it_has_seen() {
    let live = rich();
    let out = path(&live, FILE);
    let args = ["bots", "export", "scout", "--out", &out];
    let (_, message) = refused(&live, &args, &[]);
    assert!(message.contains("--yes"), "{message}");
    let (_, said, _) = live.run(&[&args[..], &["--check"]].concat(), "", &[]);
    for part in ["Keep the tables right", "tides", "Not in it: its memory"] {
        assert!(said.contains(part), "{said}");
    }
    assert!(!live.home.join(FILE).exists());
    live.session("home0001", json!({"bot": "scout"}));
    assert_eq!(refused(&live, &args, &inside("home0001")).0, "usage");

    let file = export(&live, "scout", FILE);
    let text = file.to_string();
    for never in [
        "PLANTED",
        "41",
        "readings",
        "permissionMode",
        "trust",
        "guardrail",
        "\"project\"",
        live.home.to_str().unwrap(),
    ] {
        assert!(!text.contains(never), "{never}: {text}");
    }
    assert_eq!(
        file["rules"][0]["prompt"],
        "Read lantern-cove/tides.md and ~/.mesa/<profile>/x"
    );
    assert_eq!(
        file["checkIns"],
        json!({"daily": "0 9 * * *", "weekly": "0 9 * * 5"})
    );
    let (_, message) = refused(&live, &[&args[..], &["--yes"]].concat(), &[]);
    assert!(message.contains("is there already"), "{message}");
}

#[test]
fn an_import_is_the_same_bot_with_everything_off() {
    let file = export(&rich(), "scout", FILE);
    let live = Live::new();
    live.write(FILE, &file.to_string());
    let given = path(&live, FILE);
    let args = ["import", &given, "--project", "lantern-cove"];
    assert_eq!(
        done(&live, &[&args[..], &["--check"]].concat())["made"],
        false
    );
    assert_eq!(done(&live, &["list"]), json!([]));
    let made = done(&live, &[&args[..], &["--yes"]].concat());
    assert_eq!(made["skipped"], json!([]));

    let shown = done(&live, &["show", "scout"]);
    assert_eq!(shown["permissionMode"], "ask");
    assert!(shown.get("setup").is_none());
    assert_eq!(shown["goals"][0]["milestones"][0]["readings"], json!([]));
    let memory = shown["memory"].as_array().unwrap();
    assert!(
        memory.len() == 1
            && memory[0]
                .as_str()
                .unwrap()
                .ends_with(": Heights are in metres")
    );
    let rules = shown["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 3);
    for rule in rules {
        assert_eq!(
            (&rule["enabled"], &rule["guardrail"]),
            (&json!(false), &json!("ask"))
        );
    }
    assert_eq!(export(&live, "scout", "again.json"), file);

    let (_, message) = refused(&live, &["bots", "import", &given, "--yes"], &[]);
    assert!(message.contains("--name"), "{message}");
    let renamed = done(&live, &["import", &given, "--name", "gull", "--yes"]);
    assert_eq!(renamed["name"], "gull");
    // General has no pull requests to watch.
    assert_eq!(renamed["skipped"].as_array().unwrap().len(), 1);
    assert_eq!(renamed["rules"][0]["name"], "gull daily");
}

#[test]
fn an_import_skips_what_this_mesa_does_not_know() {
    let live = Live::new();
    let file = json!({"kind": "mesa-bot", "version": 1, "name": "gull", "agent": "parrot",
        "skills": ["mesa", "no-such"], "checkIns": {"hourly": "0 * * * *"},
        "rules": [{"name": "moon", "when": "moonrise", "prompt": "Howl"}]});
    live.write(FILE, &file.to_string());
    let given = path(&live, FILE);
    let made = done(&live, &["import", &given, "--yes"]);
    let skipped = made["skipped"].to_string();
    for what in ["parrot", "no-such", "hourly", "moon"] {
        assert!(skipped.contains(what), "{skipped}");
    }
    assert_eq!(
        (&made["agent"], &made["skills"]),
        (&json!("claude"), &json!(["mesa"]))
    );
    live.write(
        FILE,
        &file.to_string().replace("\"version\":1", "\"version\":2"),
    );
    let (_, message) = refused(&live, &["bots", "import", &given, "--yes"], &[]);
    assert!(message.contains("newer Mesa"), "{message}");
}
