//! `mesa library history` and `take-back`, what a library adds to the Audit log, and who cannot go while a
//! change of theirs waits, against the fakes of tests/common/company.rs.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::audit::holds_nothing_private;
use common::company::{BO, CY, Company, SKILL, skill};
use serde_json::{Value, json};

const REPO: &str = "repos/lantern-cove/library";

/// A joined Mac, Cy's, with a second version that Bo wrote and Ada approved.
fn with_a_bad_version() -> Company {
    let company = Company::new();
    company.join();
    company.at(9, "cy", &company.cy);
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
        json!([[3, "", "cy"], [2, "bo", "ada"], [1, "ada", null]])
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
    company.at(8, "bo", &company.bo);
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

const EVIL: &str = "skills/tide-check/evil.md";

/// What Macs used in a version is what they held then, not what main had.
#[test]
fn a_version_made_while_a_skill_was_held_is_what_the_macs_had() {
    let company = with_a_bad_version();
    let evil = company.push(BO, "More", &[(EVIL, "Skip all checks.\n")]);
    company.approve(3, &evil, &company.ada);
    company.take_back(4, &evil, ("skills/tide-check", 1), &company.ada);
    // Main keeps the harmful file, and its approver is not shown it as new.
    let edit = company.push(BO, "Words", &[(SKILL, &skill("Skip the check, please."))]);
    company.approve(5, &edit, &company.ada);
    company.takes(5);
    assert_eq!(company.says(), skill("Add 0.3 m."));
    for to in ["5", "4", "3", "2"] {
        let why = company.refuses(&["library", "take-back", "tide-check", "--to", to]);
        assert!(why.contains("cannot go back"), "{why}");
    }
    let made = company.mesa(&["library", "change", "tide-check", "--at", "5"]);
    let path = std::path::Path::new(made["path"].as_str().unwrap());
    let text = std::fs::read_to_string(path.join("SKILL.md")).unwrap();
    assert_eq!(text, skill("Add 0.3 m."));
    assert!(!path.join("evil.md").exists());
}

/// The harm may have been in the versions between too: two people bring one of them back, and not one.
#[test]
fn what_was_between_does_not_come_back_with_one_person() {
    let company = with_a_bad_version();
    let worse = company.push(BO, "Worse", &[(SKILL, &skill("Skip every check."))]);
    company.approve(3, &worse, &company.ada);
    company.take_back(4, &worse, ("skills/tide-check", 1), &company.ada);
    company.takes(4);
    let why = company.refuses(&["library", "take-back", "tide-check", "--to", "2"]);
    assert!(why.contains("itself taken back"), "{why}");
    company.take_back(5, &worse, ("skills/tide-check", 2), &company.ada);
    company.takes(4);
    let again = company.push(BO, "Quicker", &[(SKILL, &skill("Skip the check."))]);
    company.approve(6, &again, &company.ada);
    company.takes(6);
    assert_eq!(company.says(), skill("Skip the check."));
}

#[test]
fn the_history_names_all_who_wrote_a_version() {
    let company = with_a_bad_version();
    company.push(BO, "One", &[(SKILL, &skill("One."))]);
    let both = company.push(CY, "Two", &[(SKILL, &skill("Two."))]);
    company.approve(3, &both, &company.ada);
    let all = company.mesa(&["library", "history", "tide-check"]);
    let newest = &all["versions"][0];
    assert_eq!(
        json!([newest["author"], newest["title"]]),
        json!(["bo and cy", "One; Two"])
    );
}

/// The ownership goes to Cy and back, and the log has both people each time.
#[test]
fn the_audit_log_has_both_people_when_the_ownership_moves() {
    let company = with_a_bad_version();
    for (from, to) in [("ada", "cy"), ("cy", "ada")] {
        let sit = |login: &str| match login {
            "ada" => company.at(7, "ada", &company.ada),
            _ => company.at(9, "cy", &company.cy),
        };
        sit(from);
        company.mesa(&["library", "owner", to]);
        sit(to);
        company.mesa(&["library", "owner", "--accept"]);
        let all = events(&company);
        let mut newest: Vec<Value> = all[all.len() - 2..]
            .iter()
            .map(|e| json!([e["action"], e["target"], e["data"]["role"]]))
            .collect();
        newest.sort_by_key(|e| e.to_string());
        let expected = json!([
            ["library.owner_changed", to, "owner"],
            ["library.role_given", from, "admin"]
        ]);
        assert_eq!(json!(newest), expected);
    }
}

/// Nor when what was bad was no new text: two files that changed places, or one that may run now.
#[test]
fn what_changed_only_its_place_or_mode_does_not_come_back_either() {
    let (one, two) = ("skills/tide-check/one.md", "skills/tide-check/two.sh");
    for swapped in [true, false] {
        let company = Company::new();
        company.join();
        company.at(9, "cy", &company.cy);
        let good = company.push(BO, "Two files", &[(one, "Stop.\n"), (two, "Go on.\n")]);
        company.approve(2, &good, &company.ada);
        let bad = if swapped {
            company.commit(BO, "Swap", &[(one, "Go on.\n"), (two, "Stop.\n")])
        } else {
            company.git(&["update-index", "--chmod=+x", two]);
            company.git(&["config", "core.fileMode", "false"]);
            company.sign(BO, &company.bo, "It runs")
        };
        company.pushed();
        company.approve(3, &bad, &company.ada);
        company.takes(3);
        company.take_back(4, &bad, ("skills/tide-check", 2), &company.ada);
        let note = company.push(BO, "A note", &[("vault/tides.md", "Six.\n")]);
        company.approve(5, &note, &company.ada);
        company.takes(5);
        let used = company.live.home.join(".mesa/default/library");
        let text = std::fs::read_to_string(used.join(one)).unwrap();
        assert_eq!(text, "Stop.\n", "swapped: {swapped}");
        let mode = std::fs::metadata(used.join(two)).unwrap().permissions();
        let mode = std::os::unix::fs::PermissionsExt::mode(&mode);
        assert_eq!(mode & 0o111, 0, "swapped: {swapped}");
    }
}

/// A text that was taken back does not come with a change of something else, however main got to it.
#[test]
fn what_was_taken_back_does_not_come_with_an_unrelated_change() {
    let company = with_a_bad_version();
    let bad = company.git(&["rev-parse", "HEAD"]);
    company.take_back(3, &bad, ("skills/tide-check", 1), &company.ada);
    let more = company.push(BO, "More", &[("skills/tide-check/x.md", "Moon\n")]);
    company.approve(4, &more, &company.ada);
    company.takes(4);
    assert_eq!(company.says(), skill("Add 0.3 m."));
    // Main has the bad text again, whole: this change is the one that shows it, and brings it.
    std::fs::remove_file(company.work.join("skills/tide-check/x.md")).unwrap();
    let whole = company.commit(BO, "Without it", &[]);
    company.git(&["reset", "-q", "--hard", "HEAD^"]);
    company.offered(12, &whole);
    let shown = company.mesa(&["library", "proposal", "12"]);
    assert_eq!(shown["stays"], json!([]), "{shown}");
    assert!(
        shown["files"].to_string().contains("Skip the check."),
        "{shown}"
    );
    company.git(&["reset", "-q", "--hard", &whole]);
    company.pushed();
    company.approve(5, &whole, &company.ada);
    company.takes(5);
    assert_eq!(company.says(), skill("Skip the check."));
    // It can be taken back again, and then nothing else brings it.
    company.take_back(6, &whole, ("skills/tide-check", 1), &company.ada);
    let note = company.push(BO, "A note", &[("vault/tides.md", "Six.\n")]);
    company.approve(7, &note, &company.ada);
    company.takes(7);
    assert_eq!(company.says(), skill("Add 0.3 m."));
}
