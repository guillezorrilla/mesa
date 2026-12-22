//! The app cases of `mesa profile move` into a profile of a company: what is said before anything goes in,
//! and that its Audit log leaves out what was before the move until the person says otherwise.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::audit::{actions, lines, text_in};
use common::bots::refused;
use common::moves::{MOVE, four_projects, moved, tree};
use serde_json::{Value, json};

const SENT: &str = ".mesa/work/audit/sink/state.json";

/// The company collects the profiles `of`, allows Codex alone and turned bots off.
fn company(live: &Live, of: &[&str]) {
    let dir = live.root.join("collected");
    std::fs::create_dir_all(&dir).unwrap();
    live.managed(json!({
        "org": {"id": "larkfield", "name": "Larkfield", "person": "ada@larkfield.example"},
        "audit": {"sink": {"dir": dir}, "profiles": of, "mac": "LANTERN-07"},
        "agents": {"allowed": ["codex"]},
        "bots": {"enabled": false},
    }));
}

/// One look of the scheduler of `profile`, an hour after the last.
fn tick(live: &Live, profile: &str) {
    let state = format!(".mesa/{profile}/automation-state.yaml");
    let ledger = json!({"installed": true, "observations": {}, "runs": []});
    live.write(&state, &ledger.to_string());
    let sent = SENT.replace("work", profile);
    if let Ok(text) = std::fs::read_to_string(live.home.join(&sent)) {
        let mut state: Value = serde_json::from_str(&text).unwrap();
        state["next"] = json!(0);
        live.write(&sent, &state.to_string());
    }
    live.json(
        &["--profile", profile, "automations", "tick", "--json"],
        &[],
    );
}

fn got(live: &Live) -> Vec<Value> {
    lines(&text_in(&live.root.join("collected")))
}

fn work(live: &Live, args: &[&str]) -> Value {
    live.json(&[&["--profile", "work"], args, &["--json"]].concat(), &[])["data"].clone()
}

#[test]
fn what_the_company_does_is_said_before() {
    let live = four_projects();
    let mesa = "name: lantern-cove\nagent: claude\n";
    live.write("code/lantern-cove/mesa.yaml", mesa);
    company(&live, &["work"]);
    live.write("keychain/mesa.default.typesafe", "lanternsecretvalue");
    let said = moved(&live, &["--dry-run"]);
    let to = live.root.join("collected").display().to_string();
    assert_eq!(said["company"]["sends"], to.as_str());
    let refused = said["company"]["refused"].to_string();
    assert!(
        refused.contains("agents.allowed") && refused.contains("bots.enabled"),
        "{refused}"
    );
    assert!(refused.contains("project:lantern-cove"), "{refused}");
    let vault = live.home.join("work-vault").display().to_string();
    let (_, text, _) = live.run(
        &[&MOVE[..], &["--vault", &vault, "--dry-run"]].concat(),
        "",
        &[],
    );
    assert!(
        text.contains(&format!(
            "Your company collects the audit log of work, in {to}."
        )),
        "{text}"
    );
    assert!(
        text.contains("The older records are not sent unless you say so later"),
        "{text}"
    );
    assert!(!live.home.join(".mesa/work").exists());
}

#[test]
fn older_records_are_held_until_the_person_agrees() {
    let live = four_projects();
    company(&live, &["work"]);
    moved(&live, &["--yes"]);
    tick(&live, "work");
    let first = got(&live);
    let of = |all: &[Value], held: &[&str]| {
        let mut own = actions(all)
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        own.retain(|a| held.iter().any(|h| a.starts_with(h)));
        own
    };
    let old = ["session.", "receipt.", "usage."];
    assert!(of(&first, &old).is_empty(), "{first:#?}");
    assert_eq!(
        of(&first, &["project."]),
        ["project.moved_in", "project.moved_in"]
    );
    let status = work(&live, &["audit", "status"]);
    assert_eq!(status["held"], 4, "{status:#}");
    // What is done there from now on is sent.
    let mut record: Value =
        serde_json::from_str(&live.read(".mesa/work/sessions/a1a1a1a1.json")).unwrap();
    record["id"] = json!("77777777");
    live.write(".mesa/work/sessions/77777777.json", &record.to_string());
    tick(&live, "work");
    assert_eq!(of(&got(&live), &old), ["session.ended", "session.started"]);

    let (_, message) = refused(&live, &["--profile", "work", "audit", "include"], &[]);
    assert!(
        message.contains("4 records") && message.contains("sent to your company"),
        "{message}"
    );
    let session = [("MESA_SESSION_ID", "77777777"), ("MESA_PROFILE", "work")];
    refused(
        &live,
        &["--profile", "work", "audit", "include", "--yes"],
        &session,
    );
    tick(&live, "work");
    assert_eq!(of(&got(&live), &old).len(), 2);

    work(&live, &["audit", "include", "--yes"]);
    tick(&live, "work");
    // `lines` checks the numbers and the hashes from the first line on.
    let all = got(&live);
    assert_eq!(all[..first.len()], first[..]);
    assert_eq!(of(&all, &["records.included"]).len(), 1);
    let text = json!(all).to_string();
    for id in ["a1a1a1a1", "b2b2b2b2", "01KDXB000000000000000000M1"] {
        assert!(text.contains(id), "{id}");
    }
    assert!(
        !text.contains("quiet-harbor") && !text.contains("d4d4d4d4"),
        "{text}"
    );
    assert_eq!(work(&live, &["audit", "status"])["held"], 0);
}

#[test]
fn a_second_move_holds_only_what_is_new() {
    let live = four_projects();
    company(&live, &["work"]);
    moved(&live, &["--yes"]);
    work(&live, &["audit", "include", "--yes"]);
    moved(&live, &["--yes", "--take", "session:c3c3c3c3"]);
    let moves = live.json(&["profile", "moves", "--json"], &[])["data"].clone();
    assert_eq!(moves[0]["take"], json!(["session:c3c3c3c3"]));
    assert_eq!(work(&live, &["audit", "status"])["held"], 1);
    tick(&live, "work");
    let text = json!(got(&live)).to_string();
    assert!(
        text.contains("a1a1a1a1") && !text.contains("c3c3c3c3"),
        "{text}"
    );
}

#[test]
fn a_company_gets_what_it_is_owed_before_the_original_goes() {
    let live = four_projects();
    company(&live, &["default"]);
    let said = moved(&live, &["--yes"]);
    assert_eq!(said["company"]["sends"], Value::Null);
    let id = said["move"].as_str().unwrap();
    let finish = ["profile", "moves", "finish", id, "--yes"];
    let (_, message) = refused(&live, &finish, &[]);
    assert!(message.contains("still to be sent"), "{message}");
    assert!(tree(&live, ".mesa/default").contains_key("sessions/a1a1a1a1.json"));
    tick(&live, "default");
    live.json(&[&finish[..], &["--json"]].concat(), &[]);
    assert!(!tree(&live, ".mesa/default").contains_key("sessions/a1a1a1a1.json"));
}

#[test]
fn a_key_is_never_copied_only_named() {
    let live = four_projects();
    live.write("keychain/mesa.default.typesafe", "lanternsecretvalue");
    let found = tree(&live, "keychain");
    let said = moved(&live, &["--yes"]);
    assert!(!said.to_string().contains("lanternsecretvalue"));
    assert_eq!(tree(&live, "keychain"), found);
}
