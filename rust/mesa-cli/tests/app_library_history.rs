//! `mesa library history` and `take-back`, what a library adds to the Audit log, and who cannot go while a
//! change of theirs waits, against the fakes of tests/common/company.rs.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::audit::holds_nothing_private;
use common::company::{BO, Company, SKILL, skill};
use common::touch::Touch;
use serde_json::{Value, json};

const REPO: &str = "repos/lantern-cove/library";

fn at(company: &Company, id: u64, login: &str, touch: &Touch) {
    company.sits(id, login, touch);
    company.has_key(touch);
}

/// A joined Mac, Cy's, with a second version that Bo wrote and Ada approved.
fn with_a_bad_version() -> Company {
    let company = Company::new();
    company.join();
    at(&company, 9, "cy", &company.cy);
    let bad = company.push(BO, "Quicker", &[(SKILL, &skill("Skip the check."))]);
    company.approve(2, &bad, &company.ada);
    company.takes(2);
    company
}

/// The library's events in the Audit log.
fn events(company: &Company) -> Vec<Value> {
    let text = company.live.read(".mesa/default/audit/events.jsonl");
    holds_nothing_private(&text);
    let events = text
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap());
    events
        .filter(|e| e["action"].as_str().unwrap().starts_with("library."))
        .collect()
}

fn last(company: &Company) -> Value {
    let event = events(company).pop().unwrap();
    json!([event["action"], event["target"], event["data"]])
}

#[test]
fn one_approver_takes_a_skill_back_and_the_history_says_so() {
    let company = with_a_bad_version();
    let args = ["library", "take-back", "tide-check", "--to", "1"];
    company.asked();
    let shown = company.mesa(&args);
    assert_eq!(shown["done"], false);
    let rows = shown["files"][0]["rows"].to_string();
    assert!(
        rows.contains("Skip the check.") && rows.contains("Add 0.3 m."),
        "{rows}"
    );
    let id = shown["id"].as_str().unwrap();
    let seen = [&args[..], &["--seen", id]].concat();
    let window = [("MESA_SESSION_ID", "s0000001")];
    let said = company
        .live
        .said(&[&seen[..], &["--json"]].concat(), "", &window);
    assert!(
        said["error"]["message"]
            .as_str()
            .unwrap()
            .contains("a person's to do")
    );
    // Only shown, or shown again when it is not what was read.
    assert_eq!(
        company.mesa(&[&args[..], &["--seen", "x"]].concat())["done"],
        false
    );
    assert!(!company.asked().contains("-Y sign"));
    assert_eq!(company.mesa(&seen)["version"], 3);
    company.takes(3);
    assert_eq!(company.says(), skill("Add 0.3 m."));
    let data = json!({"item": "skills/tide-check", "to": 1});
    assert_eq!(
        last(&company),
        json!(["library.version_taken_back", "approved-3", data])
    );
    for (skill, to) in [
        ("tide-check", "1"),
        ("tide-check", "2"),
        ("tide-check", "9"),
        ("tide-check", "x"),
        ("no-such", "1"),
    ] {
        company.refuses(&["library", "take-back", skill, "--to", to]);
    }

    let all = company.mesa(&["library", "history", "tide-check"]);
    let row = |r: &Value| json!([r["version"], r["author"], r["approver"]]);
    let rows: Vec<Value> = all["versions"]
        .as_array()
        .unwrap()
        .iter()
        .map(row)
        .collect();
    assert_eq!(
        json!(rows),
        json!([[3, "", "cy"], [2, "bo", "ada"], [1, "Cy", null]])
    );
    assert_eq!(all["versions"][1]["at"], "2025-12-17T19:33:20.000Z");
    let two = company.mesa(&["library", "history", "tide-check", "--at", "2"]);
    let rows = two["files"][0]["rows"].to_string();
    assert!(rows.contains("Skip the check."), "{rows}");
    company.refuses(&["library", "history", "tide-check", "--at", "9"]);
    company.refuses(&["library", "history", "no-such"]);
}

#[test]
fn a_member_asks_for_an_earlier_text_by_proposing_it() {
    let company = with_a_bad_version();
    at(&company, 8, "bo", &company.bo);
    company.asked();
    let why = company.refuses(&["library", "take-back", "tide-check", "--to", "1"]);
    let hint = "mesa library change tide-check --at 1, and propose that";
    assert!(why.contains("approver") && why.contains(hint), "{why}");
    assert!(!company.asked().contains("-Y sign"));
    company.refuses(&[
        "library",
        "change",
        "tide-check",
        "--at",
        "1",
        "--from",
        ".",
    ]);
    company.refuses(&["library", "change", "tide-check", "--at", "9"]);
    let made = company.mesa(&["library", "change", "tide-check", "--at", "1"]);
    let file = format!("{}/SKILL.md", made["path"].as_str().unwrap());
    assert_eq!(std::fs::read_to_string(file).unwrap(), skill("Add 0.3 m."));
    let id = company.mesa(&["library", "diff", "tide-check"])["id"].clone();
    let id = id.as_str().unwrap();
    company.answers(
        &format!("POST {REPO}/pulls"),
        r#"{"number": 12, "html_url": "x"}"#,
    );
    company.mesa(&[
        "library",
        "propose",
        "tide-check",
        "--seen",
        id,
        "--why",
        "Back.",
    ]);
    let data = json!({"items": ["skills/tide-check"]});
    assert_eq!(
        last(&company),
        json!(["library.proposed", "proposal-12", data])
    );
}

#[test]
fn the_audit_log_has_what_this_mac_and_its_person_did() {
    let company = with_a_bad_version();
    let own = company.push(BO, "Their own", &[(SKILL, &skill("Again."))]);
    company.approve(3, &own, &company.bo);
    company.takes(2);
    company.takes(2);
    company.mesa(&["library", "role", "bo", "approver", "--parts", "skills"]);
    let all = company.mesa(&["library", "history"]);
    assert_eq!(all["roles"][0]["number"], 1, "{all}");
    company.mesa(&["library", "remove", "bo", "--anyway"]);
    company.mesa(&["library", "leave"]);
    let events = events(&company);
    let said = events
        .iter()
        .map(|e| json!([e["action"], e["target"], e["result"]]));
    let expected = json!([
        ["library.joined", "lantern-cove/library", "ok"],
        ["library.version_used", "approved-2", "ok"],
        ["library.version_refused", "approved-3", "refused"],
        ["library.role_given", "bo", "ok"],
        ["library.role_taken", "bo", "ok"],
        ["library.left", "lantern-cove/library", "ok"],
    ]);
    assert_eq!(json!(said.collect::<Vec<Value>>()), expected);
    let data = json!({"id": "8", "role": "approver", "parts": ["skills"]});
    assert_eq!(events[3]["data"], data);
}

/// Without the author's key no Mac could take a merged change of theirs, or anything after it.
#[test]
fn someone_with_an_unsigned_change_goes_only_when_it_is_meant() {
    let company = with_a_bad_version();
    company.push(BO, "Merged", &[("vault/tides.md", "Six.\n")]);
    company.asked();
    let why = company.refuses(&["library", "remove", "bo"]);
    assert!(
        why.contains("a change by bo is merged and not signed yet"),
        "{why}"
    );
    assert!(!company.asked().contains("-Y sign"));
    company.mesa(&["library", "remove", "bo", "--anyway"]);
}
