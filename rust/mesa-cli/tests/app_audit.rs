//! The app cases of `mesa audit export` and the lines it writes (docs/audit-log.md).
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::audit::{actions, holds_nothing_private, lines, profile, receipt, records, text_in};
use serde_json::{Value, json};

fn export(live: &Live, profile: &str) -> Value {
    let to = live.root.join("out");
    let args = [
        "--profile",
        profile,
        "audit",
        "export",
        "--to",
        to.to_str().unwrap(),
        "--json",
    ];
    live.json(&args, &[])["data"].clone()
}

fn exported(live: &Live) -> String {
    text_in(&live.root.join("out"))
}

#[test]
fn an_export_says_what_happened_and_nothing_anyone_wrote() {
    let live = Live::new();
    profile(&live, "work");
    records(&live, "work", 'w');
    records(&live, "default", 'p');
    let first = export(&live, "work");
    let text = exported(&live);
    holds_nothing_private(&text);
    let all = lines(&text);
    assert_eq!(first["written"], all.len());
    assert_eq!(
        actions(&all),
        [
            "log.started",
            "receipt.decision",
            "receipt.guardrail",
            "session.ended",
            "session.started",
            "usage.read"
        ]
    );
    // The vault is one for both profiles; the export is one profile's.
    assert!(all.iter().all(|l| l["profile"] == "work"), "{text}");
    assert!(!text.contains("pb12cd34"), "{text}");
    let of = |action: &str| all.iter().find(|l| l["action"] == action).unwrap();
    let decision = of("receipt.decision");
    assert_eq!(
        decision["data"]["command"],
        "mesa vault save decision --title *** --rationale ***"
    );
    assert_eq!(
        decision["data"]["decisions"][0]["probabilities"],
        json!({"option-1": 0.8, "option-2": 0.2})
    );
    assert_eq!(decision["data"]["decisions"][0]["confidence"], 0.8);
    let blocked = of("receipt.guardrail");
    assert_eq!(blocked["reason"], "guardrail_blocked");
    assert_eq!(
        blocked["data"]["dangerousFlags"],
        json!(["--dangerously-skip-permissions"])
    );
    assert_eq!(blocked["data"]["decisions"][0]["answer"], "block");
    let ended = of("session.ended");
    assert_eq!(ended["at"], "2026-01-01T11:00:00.000Z");
    for (key, value) in [
        ("model", "claude-opus-5-6"),
        ("permissionMode", "edits"),
        ("branch", "feat/***"),
    ] {
        assert_eq!(ended["data"][key], value);
    }
    let read = of("usage.read");
    assert_eq!(read["data"]["tokens"]["input"], 7);
    assert!(read["data"]["estimatedCostUsd"].as_f64().unwrap() > 0.0);
    // With no managed config nobody is named, and the Mac has a random name.
    assert!(
        all.iter()
            .all(|l| l.get("org").is_none() && l.get("person").is_none())
    );
    assert!(all[0]["mac"].as_str().unwrap().starts_with("mac-"));
}

#[test]
fn a_second_export_writes_only_what_is_new() {
    let live = Live::new();
    records(&live, "default", 'p');
    let first = export(&live, "default");
    let again = export(&live, "default");
    assert_eq!(again, json!({"written": 0, "cursor": first["cursor"]}));
    receipt(
        &live,
        "01KDXB00000000000000000009",
        "default",
        "kind: share\ncommand: mesa share\n",
    );
    assert_eq!(export(&live, "default")["written"], 1);
    // A Receipt that is changed after it was written gives a line of its own.
    receipt(
        &live,
        "01KDXB00000000000000000009",
        "default",
        "kind: share\ncommand: mesa share x\n",
    );
    assert_eq!(export(&live, "default")["written"], 1);
    lines(&exported(&live));
}

#[test]
fn an_export_that_was_cut_off_repeats_no_line_and_loses_none() {
    let live = Live::new();
    records(&live, "default", 'p');
    let whole = export(&live, "default");
    let text = exported(&live);
    let out = live.root.join("out");
    let file = std::fs::read_dir(&out)
        .unwrap()
        .flatten()
        .next()
        .unwrap()
        .path();
    let kept = std::fs::read_dir(live.home.join(".mesa/default/audit")).unwrap();
    let kept = kept
        .flatten()
        .find(|e| e.file_name().to_string_lossy().starts_with("export-"))
        .unwrap()
        .path();
    let state = std::fs::read_to_string(kept.join("state.json")).unwrap();
    let mut state: Value = serde_json::from_str(&state).unwrap();
    let hash = state["hash"].take();
    let day = file.file_name().unwrap().to_string_lossy()[6..16].to_owned();
    // The run made its batch, wrote a part of it and stopped: nothing says it was written.
    let batch = json!({"log": state["log"], "first": 1, "last": state["seq"], "hash": hash,
        "ids": lines(&text).iter().map(|l| l["id"].clone()).collect::<Vec<_>>(),
        "day": day, "offset": 0, "text": text});
    state["seq"] = json!(0);
    state["hash"] = json!("");
    for part in [0, 40, text.len() / 2, text.len() - 1, text.len()] {
        std::fs::write(&file, &text[..part]).unwrap();
        std::fs::write(kept.join("batch.json"), batch.to_string()).unwrap();
        std::fs::write(kept.join("state.json"), state.to_string()).unwrap();
        std::fs::write(kept.join("written"), "").unwrap();
        assert_eq!(
            export(&live, "default")["cursor"],
            whole["cursor"],
            "cut at {part}"
        );
        assert_eq!(exported(&live), text, "cut at {part}");
    }
}

#[test]
fn an_emptied_folder_or_a_lost_place_starts_a_log_that_says_so() {
    let live = Live::new();
    records(&live, "default", 'p');
    let first = export(&live, "default");
    let before = lines(&exported(&live));
    std::fs::remove_dir_all(live.root.join("out")).unwrap();
    assert_eq!(export(&live, "default")["written"], first["written"]);
    let after = lines(&exported(&live));
    assert_eq!(after[0]["reason"], "files_gone");
    assert_eq!(after[0]["data"]["before"]["log"], before[0]["log"]);
    assert_eq!(after[0]["data"]["before"]["seq"], before.len());
    let kept = std::fs::read_dir(live.home.join(".mesa/default/audit")).unwrap();
    for entry in kept.flatten() {
        let _ = std::fs::remove_file(entry.path().join("written"));
    }
    export(&live, "default");
    let last = lines(&exported(&live));
    let started: Vec<&Value> = last
        .iter()
        .filter(|l| l["action"] == "log.started")
        .collect();
    assert_eq!(started.last().unwrap()["reason"], "record_lost");
}

#[test]
fn a_spoiled_record_is_said_and_hides_no_other() {
    let live = Live::new();
    records(&live, "default", 'p');
    receipt(
        &live,
        "01KDXB00000000000000000009",
        "default",
        "kind: no such kind\ncommand: mesa share\n",
    );
    live.write(".mesa/default/sessions/zz12cd34.json", "{");
    export(&live, "default");
    let all = lines(&exported(&live));
    let spoiled: Vec<&Value> = all
        .iter()
        .filter(|l| l["action"] == "log.unreadable")
        .collect();
    assert_eq!(spoiled.len(), 2, "{all:?}");
    assert!(actions(&all).contains(&"receipt.decision"));
    assert!(actions(&all).contains(&"session.started"));
}

#[test]
fn new_records_are_stamped_and_an_edited_stamp_blames_nobody_else() {
    let live = Live::new();
    live.managed(json!({"org": {"id": "larkfield", "name": "Larkfield", "person": "ada@larkfield.example"}, "audit": {"mac": "LANTERN-07"}}));
    live.json(
        &[
            "vault",
            "save",
            "note",
            "--title",
            "Tides",
            "--text",
            "High at noon",
            "--json",
        ],
        &[],
    );
    let kept =
        live.json(&["receipts", "--json", "--limit", "1"], &[])["data"][0]["receipt"].clone();
    assert_eq!(
        (&kept["org"], &kept["person"]),
        (&json!("larkfield"), &json!("ada@larkfield.example"))
    );
    receipt(
        &live,
        "01KDXB00000000000000000009",
        "default",
        "kind: share\nperson: ivo@larkfield.example\ncommand: mesa share\n",
    );
    export(&live, "default");
    let all = lines(&exported(&live));
    assert!(
        all.iter()
            .all(|l| l["person"] == "ada@larkfield.example" && l["mac"] == "LANTERN-07")
    );
    let edited = all.iter().find(|l| l["action"] == "receipt.share").unwrap();
    assert_eq!(edited["data"]["person"], "ivo@larkfield.example");
    // A variable nobody filled in names no person.
    live.managed(json!({"org": {"id": "larkfield", "person": "$EMAIL"}}));
    live.json(
        &[
            "vault",
            "save",
            "note",
            "--title",
            "Ebb",
            "--text",
            "Low at six",
            "--json",
        ],
        &[],
    );
    let kept =
        live.json(&["receipts", "--json", "--limit", "1"], &[])["data"][0]["receipt"].clone();
    assert_eq!(kept["org"], "larkfield");
    assert!(kept.get("person").is_none(), "{kept}");
}
