//! The app cases of `mesa machines moves use` (ADR-0051): what was on here is on there, and at no moment in
//! both.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::machine_moves::{go, two, why};
use common::machines::Two;
use common::{Live, message, systemd};
use serde_json::{Value, json};

const USE: [&str; 6] = ["machines", "moves", "use", "tide", "--yes", "--json"];

/// The names of the bots and Automations that are on.
fn on(live: &Live) -> Vec<String> {
    let rows = |args: &[&str]| live.json(args, &[])["data"].as_array().unwrap().clone();
    let bots = rows(&["bots", "list", "--json"]);
    let bots = bots.iter().filter(|b| b["paused"].is_null());
    let rules = rows(&["automations", "list", "--json"]);
    let rules = rules.iter().filter(|r| r["enabled"] == true);
    let name = |v: &Value| v["name"].as_str().unwrap().to_owned();
    let mut all: Vec<String> = bots.map(name).chain(rules.map(name)).collect();
    all.sort();
    all
}

fn copied() -> Two {
    let two = two();
    two.mac.json(&["bots", "pause", "mate", "--json"], &[]);
    go(&two, &[]);
    assert_eq!(on(&two.mac), ["harbor-check", "nightly", "scout"]);
    assert_eq!(on(&two.there), Vec::<String>::new());
    two
}

#[test]
fn what_was_on_here_is_on_there_and_paused_here() {
    let two = copied();
    let data = two.mac.json(&USE, &[])["data"].clone();
    assert_eq!(data["bots"], json!(["scout"]));
    assert_eq!(on(&two.there), ["harbor-check", "nightly", "scout"]);
    assert_eq!(on(&two.mac), Vec::<String>::new());
    let row = two.mac.json(&["machines", "moves", "--json"], &[])["data"][0].clone();
    assert_eq!(row["used"], data["failed"] == json!([]));
    // What ended since can go later, and what is on there stays on.
    go(&two, &[]);
    assert_eq!(on(&two.there), ["harbor-check", "nightly", "scout"]);
    // What a person turned off there stays off, also when they go over again.
    two.there.json(&["bots", "pause", "scout", "--json"], &[]);
    two.there
        .json(&["automations", "disable", "nightly", "--json"], &[]);
    go(&two, &[]);
    let data = two.mac.json(&USE, &[])["data"].clone();
    assert_eq!(data["bots"], json!([]));
    assert_eq!(on(&two.there), ["harbor-check"]);
}

#[test]
fn undo_after_the_machine_was_used_leaves_nothing_on_there() {
    let two = copied();
    two.mac.json(&USE, &[]);
    // Mesa there looks at every session, and a person turns one Automation off.
    two.there.json(&["sessions", "--all", "--json"], &[]);
    let undo = ["machines", "moves", "undo", "tide", "--yes", "--json"];
    let off = ["automations", "disable", "nightly", "--json"];
    two.there.json(&off, &[]);
    let data = two.mac.json(&undo, &[])["data"].clone();
    assert_eq!(on(&two.there), Vec::<String>::new());
    let stays = data["stays"].as_array().unwrap().iter();
    let stays: Vec<&str> = stays.map(|s| s["key"].as_str().unwrap()).collect();
    assert_eq!(stays, ["automation:nightly", "project:lantern-cove"]);
}

#[test]
fn undo_leaves_off_there_what_a_person_changed() {
    let two = copied();
    two.mac.json(&USE, &[]);
    for file in [".mesa/default/automations.yaml", ".mesa/default/bots.yaml"] {
        let own = two.there.read(file);
        let own = own.replace("cron: 0 9", "cron: 0 7");
        two.there
            .write(file, &own.replace("avatar: frog-blue", "avatar: frog-pink"));
    }
    assert_eq!(on(&two.there), ["harbor-check", "nightly", "scout"]);
    let undo = ["machines", "moves", "undo", "tide", "--yes", "--json"];
    let data = two.mac.json(&undo, &[])["data"].clone();
    assert!(
        data["stays"].to_string().contains("automation:nightly"),
        "{data}"
    );
    assert_eq!(on(&two.there), Vec::<String>::new());
}

#[test]
fn undo_ends_when_a_person_removed_a_bot_there() {
    let two = copied();
    two.mac.json(&USE, &[]);
    let gone = ["bots", "remove", "scout", "--stop", "--json"];
    two.there.json(&gone, &[]);
    let gone = ["automations", "remove", "nightly", "--json"];
    two.there.json(&gone, &[]);
    let undo = ["machines", "moves", "undo", "tide", "--yes", "--json"];
    two.mac.json(&undo, &[]);
    assert_eq!(on(&two.there), Vec::<String>::new());
    // And the next copy is not in its way.
    go(&two, &[]);
}

#[test]
fn undo_goes_on_when_a_bot_was_removed_there() {
    let two = two();
    // Removing the bot there turns this off, so it stays, and with it the name of the bot it needs.
    let rule = "{name: boats, when: cron, cron: '0 8 * * *', run: ask, bot: scout, prompt: Count the boats}";
    two.mac.json(&["automations", "add", rule, "--json"], &[]);
    go(&two, &[]);
    two.mac.json(&USE, &[]);
    two.there.json(&["bots", "remove", "scout", "--json"], &[]);
    let undo = ["machines", "moves", "undo", "tide", "--yes", "--json"];
    let data = two.mac.json(&undo, &[])["data"].clone();
    assert!(
        data["stays"]
            .to_string()
            .contains("automation boats changed"),
        "{data}"
    );
    assert_eq!(on(&two.there), Vec::<String>::new());
}

#[test]
fn what_a_person_stopped_there_is_not_started_again() {
    let two = copied();
    two.mac.json(&USE, &[]);
    two.there.json(&["bots", "pause", "scout", "--json"], &[]);
    go(&two, &[]);
    let data = two.mac.json(&USE, &[])["data"].clone();
    assert_eq!(data["bots"], json!([]));
    assert_eq!(on(&two.there), ["harbor-check", "nightly"]);
}

#[test]
fn undo_removes_what_was_started_there_before_the_connection_dropped() {
    let two = copied();
    for lines in 0..30 {
        two.mode(&format!("lost{lines}"));
        assert_eq!(two.mac.said(&USE, "", &[])["ok"], false);
        if !on(&two.there).is_empty() {
            break;
        }
    }
    let _ = std::fs::remove_file(two.mac.home.join("ssh.mode"));
    assert!(!on(&two.there).is_empty());
    two.mac.json(&USE, &[]);
    let undo = ["machines", "moves", "undo", "tide", "--yes", "--json"];
    let stays = two.mac.json(&undo, &[])["data"]["stays"].to_string();
    assert!(
        !stays.contains("bot:") && !stays.contains("automation:"),
        "{stays}"
    );
}

#[test]
fn undo_keeps_what_a_person_changed_before_going_over_was_done() {
    let two = copied();
    for lines in 0..30 {
        two.mode(&format!("lost{lines}"));
        assert_eq!(two.mac.said(&USE, "", &[])["ok"], false);
        if on(&two.there).iter().any(|name| name == "scout") {
            break;
        }
    }
    let _ = std::fs::remove_file(two.mac.home.join("ssh.mode"));
    let bots = two.there.read(".mesa/default/bots.yaml");
    let bots = bots.replace("avatar: frog-blue", "avatar: frog-pink");
    two.there.write(".mesa/default/bots.yaml", &bots);
    two.mac.json(&USE, &[]);
    let undo = ["machines", "moves", "undo", "tide", "--yes", "--json"];
    let stays = two.mac.json(&undo, &[])["data"]["stays"].to_string();
    assert!(stays.contains("bot:scout"), "{stays}");
    assert_eq!(on(&two.there), Vec::<String>::new());
}

#[test]
fn nothing_is_on_in_both_when_the_connection_drops() {
    let two = copied();
    two.mode("refuse");
    assert_eq!(two.mac.said(&USE, "", &[])["ok"], false);
    assert_eq!(
        on(&two.mac).len(),
        3,
        "a machine that is away stops nothing here"
    );
    let mut cuts = 0;
    for lines in 0..30 {
        two.mode(&format!("{}{lines}", ["cut", "lost"][lines % 2]));
        let said = two.mac.said(&USE, "", &[]);
        let (here, there) = (on(&two.mac), on(&two.there));
        assert!(here.is_empty() || there.is_empty(), "{here:?} {there:?}");
        if said["ok"] == true {
            break;
        }
        cuts += 1;
    }
    let _ = std::fs::remove_file(two.mac.home.join("ssh.mode"));
    assert!(cuts > 4, "{cuts}");
    two.mac.json(&USE, &[]);
    assert_eq!(on(&two.there).len(), 3);
}

#[test]
fn nothing_starts_there_when_the_mac_cannot_pause() {
    let two = copied();
    // The bots file cannot be written.
    let own = two.mac.home.join(".mesa/default");
    let text = two.mac.read(".mesa/default/automations.yaml");
    std::fs::remove_file(own.join("automations.yaml")).unwrap();
    std::fs::create_dir(own.join("automations.yaml")).unwrap();
    let said = two.mac.said(&USE, "", &[]);
    assert_eq!(said["ok"], false, "{said}");
    assert_eq!(on(&two.there), Vec::<String>::new());
    std::fs::remove_dir(own.join("automations.yaml")).unwrap();
    two.mac.write(".mesa/default/automations.yaml", &text);
}

#[test]
fn a_copy_that_is_not_whole_is_not_gone_over_to() {
    let two = two();
    assert_eq!(two.mac.said(&USE, "", &[])["error"]["code"], "not_found");
    two.mode("cut14");
    let cut = two
        .mac
        .said(&["machines", "move", "tide", "--yes", "--json"], "", &[]);
    assert_eq!(cut["ok"], false, "{cut}");
    let _ = std::fs::remove_file(two.mac.home.join("ssh.mode"));
    let said = two.mac.said(&USE, "", &[]);
    assert!(message(&said).contains("was cut off"), "{said}");
}

const UNDO: [&str; 6] = ["machines", "moves", "undo", "tide", "--yes", "--json"];

/// The machine is another one now, which Mesa was set up on: nothing of the copy is there.
fn made_again(two: &Two) {
    for gone in [".mesa/default", "vault", "code", ".claude"] {
        std::fs::remove_dir_all(two.there.home.join(gone)).unwrap();
    }
    let vault = two.there.home.join("vault");
    let new = ["init", "--vault", vault.to_str().unwrap(), "--json"];
    two.there.json(&new, &[]);
}

#[test]
fn nothing_starts_by_itself_on_another_machine_of_the_name() {
    // The one before may still run them: Mesa cannot see it.
    let two = copied();
    two.mac.json(&USE, &[]);
    made_again(&two);
    let data = go(&two, &[]);
    for key in ["bot:scout", "automation:nightly", "automation:harbor-check"] {
        assert!(
            why(&data, "careful", key).contains("turn it off there"),
            "{data}"
        );
    }
    two.mac.json(&USE, &[]);
    assert_eq!(on(&two.there), Vec::<String>::new());
    // What a person turns on here goes over.
    two.mac.json(&["bots", "resume", "scout", "--json"], &[]);
    two.mac.json(&USE, &[]);
    assert_eq!(on(&two.there), ["scout"]);
    assert_eq!(on(&two.mac), Vec::<String>::new());
}

#[test]
fn going_back_to_the_first_machine_starts_nothing_a_person_turned_off_there() {
    let two = copied();
    two.mac.json(&USE, &[]);
    two.there.json(&["bots", "pause", "scout", "--json"], &[]);
    let kept = [".mesa/default", "vault", "code", ".claude"];
    let (home, first) = (&two.there.home, two.there.home.join("first"));
    std::fs::create_dir_all(first.join(".mesa")).unwrap();
    for name in kept {
        std::fs::rename(home.join(name), first.join(name)).unwrap();
    }
    let vault = home.join("vault");
    let new = ["init", "--vault", vault.to_str().unwrap(), "--json"];
    two.there.json(&new, &[]);
    go(&two, &[]);
    two.mac.json(&["bots", "resume", "scout", "--json"], &[]);
    // The second one starts it, and the connection drops before the Mac knows.
    for lines in 0..30 {
        two.mode(&format!("lost{lines}"));
        assert_eq!(two.mac.said(&USE, "", &[])["ok"], false);
        if on(&two.there) == ["scout"] {
            break;
        }
    }
    let _ = std::fs::remove_file(two.mac.home.join("ssh.mode"));
    assert_eq!(on(&two.there), ["scout"]);
    for name in kept {
        let _ = std::fs::remove_dir_all(home.join(name));
        std::fs::rename(first.join(name), home.join(name)).unwrap();
    }
    let said = two.mac.said(&USE, "", &[]);
    assert!(message(&said).contains("is another machine"), "{said}");
    assert_eq!(on(&two.there), ["harbor-check", "nightly"]);
}

#[test]
fn one_a_person_removed_there_is_not_tried_again() {
    let two = copied();
    systemd::answers(&two.there);
    two.there
        .json(&["automations", "remove", "nightly", "--json"], &[]);
    let data = two.mac.json(&USE, &[])["data"].clone();
    assert_eq!(data["failed"][0]["name"], "nightly", "{data}");
    two.there.json(&["automations", "uninstall", "--json"], &[]);
    let data = two.mac.json(&USE, &[])["data"].clone();
    assert_eq!(data["failed"], json!([]));
    assert!(systemd::units(&two.there, "units").is_empty());
}

#[test]
fn undo_names_what_another_machine_of_the_name_may_still_run() {
    let two = copied();
    two.mac.json(&USE, &[]);
    made_again(&two);
    let data = two.mac.json(&UNDO, &[])["data"].clone();
    assert!(
        why(&data, "stays", "bot:scout").contains("turn it off there"),
        "{data}"
    );
    // It has ended all the same.
    assert_eq!(two.mac.said(&UNDO, "", &[])["error"]["code"], "not_found");
}

#[test]
fn a_machine_that_was_made_again_is_not_gone_over_to() {
    let two = copied();
    made_again(&two);
    let said = two.mac.said(&USE, "", &[]);
    assert!(message(&said).contains("mesa machines move tide"), "{said}");
    assert_eq!(on(&two.mac).len(), 3, "nothing was paused here");
}

#[test]
fn what_runs_the_automations_is_not_put_back_after_a_person_took_it_away() {
    let two = copied();
    systemd::answers(&two.there);
    let runs = || systemd::units(&two.there, "units");
    let first = two.mac.json(&USE, &[])["data"].clone();
    assert_eq!(first["failed"], json!([]));
    assert!(!runs().is_empty());
    two.there.json(&["automations", "uninstall", "--json"], &[]);
    assert!(runs().is_empty());
    go(&two, &[]);
    two.mac.json(&USE, &[]);
    assert!(runs().is_empty());
}

#[test]
fn undo_leaves_off_what_the_machine_had_as_it_is_here() {
    let two = copied();
    let undo = ["machines", "moves", "undo", "tide", "--yes", "--json"];
    let rules = ".mesa/default/automations.yaml";
    let had = two.there.read(rules);
    two.mac.json(&undo, &[]);
    two.there.write(rules, &had);
    go(&two, &[]);
    two.mac.json(&USE, &[]);
    assert!(on(&two.there).contains(&"nightly".to_owned()));
    two.mac.json(&undo, &[]);
    assert_eq!(on(&two.there), Vec::<String>::new());
}
