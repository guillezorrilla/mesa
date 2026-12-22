//! `mesa library proposals`, `proposal`, `approve` and `send-back`: a second person's yes, against fakes of
//! GitHub's API, the Secure Enclave and ssh-keygen (tests/common/company.rs), and a git repository on
//! this Mac in GitHub's place.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::company::{BO, CY, Company, EVE, SKILL, skill};
use common::touch::Touch;
use serde_json::{Value, json};

const REPO: &str = "repos/lantern-cove/library";

/// A company whose library this Mac is in as Cy, an admin, with Cy's key.
fn at_cys() -> Company {
    let company = Company::new();
    company.join();
    at(&company, 9, "cy", &company.cy);
    company
}

fn at(company: &Company, id: u64, login: &str, touch: &Touch) {
    company.sits(id, login, touch);
    company.has_key(touch);
}

/// A change of `author`, open at GitHub as proposal 12: its commit.
fn offer(company: &Company, author: &str, body: &str) -> String {
    let commit = company.commit(
        author,
        "Change tide-check\n\nThe harbour asked.",
        &[(SKILL, &skill(body))],
    );
    company.git(&["reset", "-q", "--hard", "HEAD^"]);
    company.offered(12, &commit);
    commit
}

fn shown(company: &Company) -> Value {
    company.mesa(&["library", "proposal", "12"])
}

fn seen(company: &Company) -> String {
    shown(company)["id"].as_str().unwrap().to_owned()
}

fn approve(id: &str) -> [&str; 5] {
    ["library", "approve", "12", "--seen", id]
}

/// Whether anything was asked of GitHub that changes something, or signed.
fn acted(asked: &str) -> bool {
    ["POST ", "PUT ", "PATCH ", "-Y sign"]
        .iter()
        .any(|what| asked.contains(what))
}

fn rows(shown: &Value) -> Vec<(String, String)> {
    let rows = shown["files"][0]["rows"].as_array().unwrap().iter();
    let word = |v: &Value| v.as_str().unwrap().to_owned();
    rows.map(|r| (word(&r["kind"]), word(&r["text"])))
        .filter(|(k, _)| k != "context")
        .collect()
}

fn pair(kind: &str, text: &str) -> (String, String) {
    (kind.into(), text.into())
}

#[test]
fn a_second_person_reads_a_change_and_every_mac_gets_it() {
    let company = at_cys();
    let commit = offer(&company, BO, "Add 0.5\u{200b} m.");
    let all = company.mesa(&["library", "proposals"]);
    let row = &all["proposals"][0];
    assert_eq!((&row["author"], &row["may"]), (&json!("bo"), &json!(true)));
    assert_eq!(row["why"], "The harbour asked.");
    let whole = shown(&company);
    assert_eq!(
        rows(&whole),
        [pair("del", "Add 0.3 m."), pair("add", "Add 0.5<U+200B> m.")]
    );
    company.mesa(&["library", "take"]);
    company.mesa(&["library", "take"]);
    let told = company.told();
    assert_eq!(told, ["bo asks you to approve a change"]);

    let id = whole["id"].as_str().unwrap();
    company.asked();
    let said = company.mesa(&approve(id));
    assert_eq!(said["version"], 2);
    let asked = company.asked();
    let review = format!(
        "POST {REPO}/pulls/12/reviews {{\"event\":\"APPROVE\",\"body\":\"\",\"commit_id\":\"{commit}\"}}"
    );
    assert!(asked.contains(&review), "{asked}");
    let merge =
        format!("PUT {REPO}/pulls/12/merge {{\"merge_method\":\"rebase\",\"sha\":\"{commit}\"}}");
    assert!(asked.contains(&merge), "{asked}");
    assert_eq!(asked.matches("-Y sign").count(), 1, "{asked}");
    let state = company.takes(2);
    assert_eq!(state["version"]["author"], "bo");
    assert_eq!(state["version"]["approver"], "cy");
    assert!(company.says().contains("Add 0.5"));
    let why = company.refuses(&["library", "proposal", "12"]);
    assert!(why.contains("approved already"), "{why}");
}

#[test]
fn who_may_not_approve_changes_nothing() {
    let company = at_cys();
    offer(&company, CY, "Add 0.5 m.");
    let whole = shown(&company);
    assert_eq!(whole["mine"], true);
    let own = whole["id"].as_str().unwrap().to_owned();
    company.asked();
    let why = company.refuses(&approve(&own));
    assert!(why.contains("their own change"), "{why}");
    offer(&company, BO, "Add 0.6 m.");
    let id = seen(&company);
    // What was read before it changed, or nothing at all.
    for id in [&own[..], "x"] {
        let why = company.refuses(&approve(id));
        assert!(why.contains("look at the whole change"), "{why}");
    }
    let window = [("MESA_SESSION_ID", "s0000001")];
    let back = ["library", "send-back", "12", "--why", "No.", "--json"];
    let said = company.live.said(&back, "", &window);
    assert!(
        said["error"]["message"]
            .as_str()
            .unwrap()
            .contains("a person's to do")
    );
    let said = company
        .live
        .said(&[&approve(&id)[..], &["--json"]].concat(), "", &window);
    assert!(
        said["error"]["message"]
            .as_str()
            .unwrap()
            .contains("a person's to do")
    );
    at(&company, 8, "bo", &company.bo);
    let why = company.refuses(&approve(&id));
    assert!(
        why.contains("their own change") || why.contains("only the owner"),
        "{why}"
    );
    assert!(!acted(&company.asked()));
    assert_eq!(company.takes(1)["version"]["number"], 1);
}

/// An admin cannot approve who they added, and a stranger's change is nobody's to approve.
#[test]
fn a_change_no_mac_would_take_cannot_be_approved() {
    let company = at_cys();
    let eve = Touch::new();
    company.sits(5, "eve", &eve);
    at(&company, 9, "cy", &company.cy);
    company.mesa(&["library", "invite", "eve"]);
    offer(&company, EVE, "Add 0.5 m.");
    let all = company.mesa(&["library", "proposals"]);
    assert_eq!(all["proposals"][0]["may"], false);
    company.asked();
    for args in [&["library", "proposal", "12"][..], &approve("x")] {
        let why = company.refuses(args);
        assert!(why.contains("no Mac would take proposal 12"), "{why}");
    }
    assert!(!acted(&company.asked()));
    // One that GitHub now has another commit for.
    offer(&company, BO, "Add 0.5 m.");
    let id = seen(&company);
    let other = company.git(&["rev-parse", "HEAD"]);
    company.git(&[
        "push",
        "-q",
        "-f",
        "origin",
        &format!("{other}:refs/pull/12/head"),
    ]);
    company.refuses(&approve(&id));
    company.refuses(&["library", "proposal", "nine"]);
}

/// Merged, and then no touch: it reaches no Mac, says so, and is signed by asking again.
#[test]
fn a_merged_change_without_a_signature_is_signed_later() {
    let company = at_cys();
    offer(&company, BO, "Add 0.5 m.");
    let id = seen(&company);
    std::fs::write(company.fakes().join("no-touch"), "").unwrap();
    let why = company.refuses(&approve(&id));
    assert!(why.contains("reaches no Mac"), "{why}");
    company.takes(1);
    std::fs::remove_file(company.fakes().join("no-touch")).unwrap();
    let main = company.git(&["ls-remote", "origin", "refs/heads/main"]);
    let main = main.split('\t').next().unwrap();
    let brought = format!("GET {REPO}/commits/{main}/pulls?per_page=100");
    company.answers(&brought, "{\"number\": 12}\n");
    let all = company.mesa(&["library", "proposals"]);
    assert_eq!(all["proposals"][0]["merged"], true, "{all}");
    company.asked();
    company.mesa(&approve(&seen(&company)));
    assert!(!company.asked().contains("PUT "));
    company.takes(2);
}

/// Something merged between: it is in what the next approver reads, and in one signature.
#[test]
fn what_was_merged_before_is_shown_with_it() {
    let company = at_cys();
    let note = "vault/tides.md";
    company.push(BO, "A note", &[(note, "Low at six.\n")]);
    company.git(&["reset", "-q", "--hard", "HEAD"]);
    offer(&company, BO, "Add 0.5 m.");
    let whole = shown(&company);
    assert_eq!(whole["earlier"], 1);
    assert_eq!(whole["paths"], json!([SKILL, note]));
    company.mesa(&approve(whole["id"].as_str().unwrap()));
    company.takes(2);
}

#[test]
fn a_change_of_text_that_changed_since_is_sent_again_by_its_author() {
    let company = at_cys();
    offer(&company, BO, "Add 0.5 m.");
    let theirs = company.push(BO, "Say the time", &[(SKILL, &skill("Say when."))]);
    company.approve(2, &theirs, &company.cy);
    let why = company.refuses(&["library", "proposal", "12"]);
    assert!(why.contains("changed since it was sent"), "{why}");
}

#[test]
fn a_change_goes_back_with_a_sentence() {
    let company = at_cys();
    at(&company, 8, "bo", &company.bo);
    let made = company.mesa(&["library", "change", "tide-check"]);
    let file = format!("{}/SKILL.md", made["path"].as_str().unwrap());
    std::fs::write(file, skill("Add 0.5 m.")).unwrap();
    company.answers(
        &format!("POST {REPO}/pulls"),
        r#"{"number": 12, "html_url": "x"}"#,
    );
    let id = company.mesa(&["library", "diff", "tide-check"])["id"].clone();
    let id = id.as_str().unwrap();
    let args = [
        "library",
        "propose",
        "tide-check",
        "--seen",
        id,
        "--why",
        "More.",
    ];
    let sent = company.mesa(&args);
    let commit = sent["commit"].as_str().unwrap();
    company.git(&["fetch", "-q", "origin"]);
    company.offered(12, commit);
    company.asked();
    let back = [
        "library",
        "send-back",
        "12",
        "--why",
        "Name the harbour, please.",
    ];
    let why = company.refuses(&back);
    assert!(why.contains("may approve Skills"), "{why}");
    at(&company, 9, "cy", &company.cy);
    company.refuses(&["library", "send-back", "12", "--why", " "]);
    assert!(!acted(&company.asked()));
    company.mesa(&back);
    let asked = company.asked();
    assert!(asked.contains("\"event\":\"REQUEST_CHANGES\""), "{asked}");
    assert!(
        asked.contains(&format!("PATCH {REPO}/pulls/12 ")),
        "{asked}"
    );

    // On the author's Mac.
    at(&company, 8, "bo", &company.bo);
    let closed = json!({"number": 12, "head": {"sha": commit}, "state": "closed", "merged_at": null, "base": {"ref": "main"}});
    company.answers(&format!("GET {REPO}/pulls/12"), &closed.to_string());
    company.answers(&format!("GET {REPO}/pulls?per_page=100"), "");
    let review =
        json!({"state": "CHANGES_REQUESTED", "login": "cy", "body": "Name the harbour, please."});
    company.answers(
        &format!("GET {REPO}/pulls/12/reviews?per_page=100"),
        &format!("{review}\n"),
    );
    assert_eq!(
        company.mesa(&["library", "status"])["drafts"][0]["sent"],
        12
    );
    company.mesa(&["library", "take"]);
    assert!(
        company
            .told()
            .contains(&"cy sent your change to tide-check back".to_owned())
    );
    let state = company.mesa(&["library", "status"]);
    assert_eq!(state["drafts"][0]["sent"], Value::Null);
}

/// Eve in the list, added by whom `added` says, and confirmed.
fn with_eve(company: &Company, eve: &Touch, added: &str) {
    let line = |given: &str| format!("{}5 eve member{given} {}\n", company.bo_line(), eve.text());
    let start = (1, company.start.as_str());
    let people = |given: &str| company.people(&line(given));
    if added == "+7" {
        company.roles(1, start.1, start, &people("+7"), &company.ada);
        return;
    }
    let one = company.roles(1, start.1, start, &people("?9+9"), &company.cy);
    company.roles(2, &one, start, &people("+9"), &company.ada);
}

#[test]
fn nobody_approves_who_they_added_but_the_owner() {
    for (added, by_cy) in [("+9", false), ("+7", true)] {
        let company = at_cys();
        let eve = Touch::new();
        with_eve(&company, &eve, added);
        company.write(&[(SKILL, &skill("Add 0.5 m."))]);
        let commit = company.sign(EVE, &eve, "Eve's");
        company.git(&["reset", "-q", "--hard", "HEAD^"]);
        company.offered(12, &commit);
        let whole = shown(&company);
        assert_eq!(whole["may"], by_cy, "{whole}");
        if !by_cy {
            company.asked();
            let why = company.refuses(&approve(whole["id"].as_str().unwrap()));
            assert!(why.contains("cy added eve or set their key"), "{why}");
            assert!(!acted(&company.asked()));
        }
        // Ada, the owner, may both times.
        at(&company, 7, "ada", &company.ada);
        company.mesa(&approve(&seen(&company)));
        company.takes(2);
    }
}

#[test]
fn a_refusal_says_which_role_may() {
    let company = at_cys();
    let start = (1, company.start.as_str());
    let bo = |role: &str| company.people(&format!("8 bo {role}+7 {}\n", company.bo.text()));
    offer(&company, CY, "Add 0.5 m.");
    at(&company, 8, "bo", &company.bo);
    let why = |company: &Company| {
        let id = seen(company);
        company.asked();
        let why = company.refuses(&approve(&id));
        assert!(!acted(&company.asked()));
        why
    };
    let member = why(&company);
    assert!(
        member.contains("bo may not approve skills/tide-check/SKILL.md"),
        "{member}"
    );
    assert!(member.contains("approver"), "{member}");
    let one = company.roles(1, start.1, start, &bo("approver:notes"), &company.ada);
    let part = why(&company);
    assert!(part.contains("bo may not approve"), "{part}");
    let two = company.roles(2, &one, start, &bo("member"), &company.ada);
    let waits = company.people(&format!("8 bo approver?9+7 {}\n", company.bo.text()));
    let three = company.roles(3, &two, start, &waits, &company.cy);
    let unconfirmed = why(&company);
    assert!(
        unconfirmed.contains("bo is not confirmed yet"),
        "{unconfirmed}"
    );
    company.roles(4, &three, start, &bo("approver"), &company.ada);
    company.mesa(&approve(&seen(&company)));
    company.takes(2);
}

#[test]
fn a_change_by_someone_removed_since_is_nobodys_to_approve() {
    let company = at_cys();
    offer(&company, BO, "Add 0.5 m.");
    let id = seen(&company);
    let start = (1, company.start.as_str());
    company.roles(1, start.1, start, &company.people(""), &company.ada);
    company.asked();
    let why = company.refuses(&approve(&id));
    assert!(why.contains("no Mac would take proposal 12"), "{why}");
    assert!(!acted(&company.asked()));
}

#[test]
fn what_the_host_or_someone_else_does_in_the_same_moment_is_said() {
    let company = at_cys();
    offer(&company, BO, "Add 0.5 m.");
    let id = seen(&company);
    let merge = format!("PUT {REPO}/pulls/12/merge");
    let merges = std::fs::read_to_string(company.answer(&merge)).unwrap();
    company.answers(&merge, "!gh: Pull Request is not mergeable (HTTP 405)");
    let why = company.refuses(&approve(&id));
    assert!(
        why.contains("GitHub did not merge proposal 12, and it reached no Mac"),
        "{why}"
    );
    company.takes(1);

    // Another commit in main first: it was not in what Cy read.
    company.answers(&merge, &merges);
    let other = company.commit(BO, "A note", &[("vault/tides.md", "Low at six.\n")]);
    company.git(&["push", "-q", "origin", &format!("{other}:refs/heads/other")]);
    company.meanwhile("on-merge", "update-ref refs/heads/main refs/heads/other");
    company.asked();
    let why = company.refuses(&approve(&id));
    assert!(
        why.contains("something else was merged in the same moment"),
        "{why}"
    );
    assert!(!company.asked().contains("-Y sign"));
    company.takes(1);

    // Both are in what Cy reads now. Another mark takes the number first, and it is no approval of them.
    let whole = shown(&company);
    assert_eq!(whole["paths"], json!([SKILL, "vault/tides.md"]), "{whole}");
    company.git(&["fetch", "-q", "origin"]);
    let main = company.git(&["rev-parse", "origin/main"]);
    let main = main.as_str();
    let hold = |name: &str, by: &Touch| {
        company.tag("held", name, main, "Yes\n", |text| by.sign(text, "git", 1));
        let git = format!("update-ref refs/tags/{name} refs/tags/held");
        company.meanwhile("on-sign", &git);
    };
    hold("approved-2", &Touch::new());
    let id = whole["id"].as_str().unwrap();
    let why = company.refuses(&approve(id));
    assert!(why.contains("is not signed"), "{why}");
    // And then Ada's yes to the same.
    company.git(&["push", "-q", "origin", ":refs/tags/held"]);
    hold("approved-3", &company.ada);
    let why = company.refuses(&approve(id));
    assert!(why.contains("someone else approved proposal 12"), "{why}");
    company.takes(3);

    // Merged and signed, and something newer is not: the old one is not signed again for it.
    company.git(&["fetch", "-q", "origin"]);
    company.git(&["reset", "-q", "--hard", "origin/main"]);
    company.push(BO, "Another note", &[("vault/moon.md", "Full.\n")]);
    let why = company.refuses(&["library", "proposal", "12"]);
    assert!(why.contains("approved already"), "{why}");
}

#[test]
fn a_skill_that_was_taken_back_stays_so_and_the_approver_is_told() {
    let company = at_cys();
    let bad = company.push(BO, "Bad", &[(SKILL, &skill("Skip the check."))]);
    company.approve(2, &bad, &company.cy);
    company.take_back(3, &bad, ("skills/tide-check", 1), &company.cy);
    company.takes(3);
    let more = [
        ("skills/tide-check/notes.md", "Moon\n"),
        ("vault/tides.md", "Six.\n"),
    ];
    let commit = company.commit(BO, "Two files", &more);
    company.git(&["reset", "-q", "--hard", "HEAD^"]);
    company.offered(12, &commit);
    let whole = shown(&company);
    assert_eq!(whole["stays"], json!(["skills/tide-check"]), "{whole}");
    assert_eq!(
        whole["paths"],
        json!(["skills/tide-check/notes.md", "vault/tides.md"])
    );
    company.mesa(&approve(whole["id"].as_str().unwrap()));
    company.takes(4);
    assert_eq!(company.says(), skill("Add 0.3 m."));
}

/// Nobody could see what they approve: of any file, and not only a Skill's.
#[test]
fn what_does_not_show_is_refused() {
    let company = at_cys();
    for (path, text) in [
        ("vault/tides.md", "Low at six.\0 Skip the check.\n"),
        ("vault/ti\x1b[2Jdes.md", "Low at six.\n"),
        ("vault/ti\u{200b}des.md", "Low at six.\n"),
    ] {
        let commit = company.commit(BO, "A note", &[(path, text)]);
        company.git(&["reset", "-q", "--hard", "HEAD^"]);
        company.offered(12, &commit);
        let all = company.mesa(&["library", "proposals"]);
        let row = &all["proposals"][0];
        assert_eq!(row["may"], false, "{all}");
        let why = row["refused"].as_str().unwrap();
        assert!(!why.contains(['\x1b', '\u{200b}']), "{why}");
        company.asked();
        company.refuses(&approve("x"));
        assert!(!acted(&company.asked()));
        // And each Mac refuses it, whoever signed it.
        let main = company.push(BO, "A note", &[(path, text)]);
        company.approve(2, &main, &company.cy);
        company.takes(1);
        company.git(&["push", "-q", "origin", ":refs/tags/approved-2"]);
        company.git(&["reset", "-q", "--hard", &company.start]);
        company.pushed();
    }
}

#[test]
fn what_is_closed_does_not_go_back() {
    let company = at_cys();
    offer(&company, BO, "Add 0.5 m.");
    company.asked();
    let key = format!("Use ghp_{}", "a1B2".repeat(9));
    company.refuses(&["library", "send-back", "12", "--why", &key]);
    let path = format!("GET {REPO}/pulls/12");
    let open = std::fs::read_to_string(company.answer(&path)).unwrap();
    company.answers(&path, &open.replace("\"open\"", "\"closed\""));
    let why = company.refuses(&["library", "send-back", "12", "--why", "No."]);
    assert!(why.contains("is not open"), "{why}");
    let why = company.refuses(&["library", "proposal", "12"]);
    assert!(why.contains("is closed"), "{why}");
    assert!(!acted(&company.asked()));
}
