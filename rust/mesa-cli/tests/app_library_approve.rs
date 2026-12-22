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
