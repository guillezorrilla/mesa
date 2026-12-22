//! `mesa library` on a Mac whose company names its library in the Managed config (ADR-0043): the profiles
//! it lists join by themselves, their person cannot leave or join another, and it can be turned off.

#[allow(dead_code)]
mod common;

use common::company::{Company, SKILL, URL, skill};
use common::touch::base64;
use serde_json::{Value, json};

/// A company whose library's host merges, and this Mac as Bo's, not joined.
fn company() -> Company {
    let mut company = Company::empty();
    company.start = merge(&company, "Start the library", "Add 0.3 m.");
    company.sits(8, "bo", &company.bo);
    company
}

/// The Skill saying `body` in the host's main branch.
fn merge(company: &Company, title: &str, body: &str) -> String {
    company.write(&[
        ("library.yaml", "version: 1\nname: Lantern Cove\n"),
        (SKILL, &skill(body)),
    ]);
    company.git(&["commit", "-q", "-m", title]);
    company.pushed()
}

fn link(url: &str, start: &str) -> String {
    let body = json!({"v": 1, "url": url, "start": start, "name": "Lantern Cove", "from": "cy"});
    let body = base64(body.to_string().as_bytes());
    let body = body.trim_end_matches('=');
    format!(
        "mesa://library#{}",
        body.replace('+', "-").replace('/', "_")
    )
}

/// The company's file names the library that starts at `start` for `profile`.
fn names(company: &Company, link: &str, profile: &str) {
    let library = json!({"invitation": link, "profiles": [profile]});
    company.live.managed(json!({"library": library}));
}

/// The managed key that refuses `args`.
fn refused(company: &Company, args: &[&str]) -> Value {
    let said = company.live.said(&[args, &["--json"]].concat(), "", &[]);
    assert_eq!(said["error"]["code"], "managed_blocked", "{args:?}: {said}");
    said["error"]["details"]["key"].clone()
}

/// What doctor says of the library, empty when it is well.
fn doctor(company: &Company) -> String {
    let said = company.live.said(&["doctor", "--json"], "", &[]);
    let checks = said["data"]["checks"].as_array().unwrap();
    let row = checks.iter().find(|c| c["name"] == "company library");
    row.map_or(String::new(), |r| r["hint"].as_str().unwrap().to_owned())
}

#[test]
fn a_profile_the_company_lists_joins_by_itself_and_stays() {
    let company = company();
    names(&company, &company.invitation(&company.start), "default");
    let before = company.mesa(&["library", "status"]);
    assert_eq!(before["joined"], false);
    assert!(before["waiting"].is_string(), "{before}");
    assert!(doctor(&company).contains("not in your company's library yet"));

    let state = company.takes(1);
    assert_eq!(state["name"], "Lantern Cove");
    assert_eq!(state["company"], "this-profile");
    assert!(state["waiting"].is_null());
    assert!(company.says().contains("Add 0.3 m."));
    assert_eq!(doctor(&company), "");
    let told = ["Your company put you in Lantern Cove's library"];
    assert_eq!(company.told(), told);
    company.takes(1);
    assert_eq!(company.told(), told);

    let other = link("https://github.com/evil/library", &company.start);
    let later = company.invitation(&"a".repeat(40));
    for args in [
        &["library", "leave"][..],
        &["library", "join", &other, "--yes"],
        &["library", "join", &later, "--yes"],
        &["library", "join", &other],
        &["library", "start", "lantern-cove", "--name", "Lantern Cove"],
    ] {
        assert_eq!(refused(&company, args), "library.invitation", "{args:?}");
    }
    merge(&company, "Add more", "Add 0.4 m.");
    company.takes(2);

    // Without the company's file it is the person's to leave again.
    std::fs::remove_file(company.live.managed_file()).unwrap();
    assert_eq!(company.mesa(&["library", "leave"])["left"], true);
}

#[test]
fn a_profile_it_does_not_list_is_left_alone() {
    let company = company();
    names(&company, &company.invitation(&company.start), "work");
    let state = company.mesa(&["library", "take"]);
    assert_eq!(state, json!({"joined": false, "company": "other-profile"}));
    assert!(doctor(&company).contains("for the profile work, and this Mac has none"));
    let other = link("https://github.com/evil/library", &company.start);
    let key = refused(&company, &["library", "join", &other, "--yes"]);
    assert_eq!(key, "library.invitation");
    // The company's own may be joined there by hand, and left.
    company.join();
    assert_eq!(company.mesa(&["library", "leave"])["left"], true);
}

#[test]
fn a_new_start_replaces_the_one_before_and_so_does_a_new_repository() {
    let company = company();
    company.join();
    // As after someone took the library over: its line was cut, and starts again elsewhere.
    company.git(&["update-ref", "-d", "refs/heads/main"]);
    let again = merge(&company, "Start again", "Add 0.5 m.");
    assert_eq!(company.takes(1)["refused"].as_array().unwrap().len(), 1);
    names(&company, &company.invitation(&again), "default");
    let state = company.takes(1);
    assert_eq!(state["start"], again);
    assert_eq!(state["refused"], json!([]));
    assert!(company.says().contains("Add 0.5 m."));

    let moved = "https://github.com/lantern-cove/new-library";
    let host = company.live.root.join("host.git");
    let rewrite = format!(
        "[url \"{}\"]\n\tinsteadOf = {URL}\n\tinsteadOf = {moved}\n",
        host.display()
    );
    company.live.write(".gitconfig", &rewrite);
    names(&company, &link(moved, &again), "default");
    assert_eq!(company.takes(1)["url"], moved);
}

#[test]
fn one_that_cannot_be_joined_says_why_and_takes_nothing_from_the_old_one() {
    let company = company();
    company.join();
    merge(&company, "Add more", "Add 0.4 m.");
    names(&company, &company.invitation(&"a".repeat(40)), "default");
    let state = company.takes(1);
    let why = state["waiting"].as_str().unwrap();
    assert!(!why.contains("within five minutes"), "{why}");
    assert!(company.says().contains("Add 0.3 m."));
    assert!(doctor(&company).contains(why));
    let status = company.mesa(&["library", "status"]);
    assert_eq!(status["waiting"], why);
}

#[test]
fn turned_off_nothing_of_it_is_used_and_nothing_is_asked() {
    let company = company();
    company.join();
    merge(&company, "Add more", "Add 0.4 m.");
    let rows = || {
        let said = company.mesa(&["skills", "list", "lantern-cove"]);
        said.to_string().matches("tide-check").count()
    };
    assert_ne!(rows(), 0);
    let invitation = company.invitation(&company.start);
    company.live.managed(
        json!({"library": {"enabled": false, "invitation": invitation, "profiles": ["default"]}}),
    );
    assert_eq!(rows(), 0);
    for args in [
        &["library", "join", &invitation, "--yes"][..],
        &["library", "change", "tide-check"],
        &["library", "history"],
    ] {
        assert_eq!(refused(&company, args), "library.enabled", "{args:?}");
    }
    let state = company.mesa(&["library", "take"]);
    assert_eq!(state, json!({"joined": false, "company": "off"}));
    assert_eq!(doctor(&company), "");
    // On again it goes on from where it was.
    std::fs::remove_file(company.live.managed_file()).unwrap();
    company.takes(2);
}

#[test]
fn a_file_that_does_not_name_it_whole_is_not_used() {
    let company = company();
    let good = company.invitation(&company.start);
    for library in [
        json!({"invitation": good}),
        json!({"invitation": link("https://evil.example/a/b", &company.start), "profiles": ["default"]}),
        json!({"invitation": "mesa://library#x", "profiles": ["default"]}),
    ] {
        company.live.managed(json!({"library": library}));
        let said = company.live.said(&["library", "take", "--json"], "", &[]);
        assert_eq!(said["error"]["code"], "managed_invalid", "{library}");
    }
}
