//! `mesa library move`: the library copied to the other host with its history, and the Macs that go there, or
//! do not.

#[allow(dead_code)]
mod common;

use common::company::{Company, SKILL, URL, skill};
use serde_json::{Value, json};

const NEW: &str = "https://bitbucket.org/lantern-cove/library";
const PLACE: &str = "bitbucket.org/lantern-cove/library";

/// A library at GitHub that this Mac is in, with a second version, and an empty place at Bitbucket.
fn company() -> Company {
    let mut company = Company::empty();
    let files = [
        ("library.yaml", "version: 1\nname: Lantern Cove\n"),
        (SKILL, &skill("Add 0.3 m.")),
    ];
    company.start = company.merge("Start the library", &files);
    company.sits(7, "ada", &company.ada);
    company.has_twg();
    company.join();
    company.merge("Add more", &[(SKILL, &skill("Add 0.5 m."))]);
    company.takes(2);
    company.hosts(NEW);
    company
}

fn error(company: &Company, args: &[&str]) -> Value {
    let said = company.live.said(&[args, &["--json"]].concat(), "", &[]);
    assert_eq!(said["ok"], false, "{args:?}: {said}");
    said["error"].clone()
}

#[test]
fn it_goes_to_the_other_host_with_its_history_and_the_old_one_stays() {
    let company = company();
    let before = company.git(&["ls-remote", URL]);
    let look = company.mesa(&["library", "move", "lantern-cove", "--look"]);
    assert_eq!(
        (&look["moved"], &look["to"]),
        (&json!(false), &json!("lantern-cove/library"))
    );
    assert_eq!(company.git(&["ls-remote", NEW]), "");
    company.mesa(&["library", "change", "tide-check"]);
    let done = company.mesa(&["library", "move", "lantern-cove"]);
    assert_eq!(
        (&done["moved"], &done["host"], &done["joined"]),
        (&json!(true), &json!("Bitbucket"), &json!(true)),
        "{done}"
    );
    let main = |url: &str| {
        let all = company.git(&["ls-remote", url, "refs/heads/main"]);
        all.split('\t').next().unwrap().to_owned()
    };
    assert_eq!(main(NEW), main(URL));
    assert_eq!(company.git(&["ls-remote", URL]), before);
    let state = company.mesa(&["library", "status"]);
    assert_eq!(
        (&state["url"], &state["start"], &state["version"]["number"]),
        (&json!(NEW), &json!(company.start), &json!(2))
    );
    // Its person's own copy is still theirs.
    assert_eq!(state["drafts"].as_array().unwrap().len(), 1);
}

/// Someone else, who gets the new link.
#[test]
fn a_person_reads_both_places_and_agrees_once() {
    let company = company();
    company.git(&["push", "-q", NEW, "HEAD:refs/heads/main"]);
    company.mesa(&["library", "skill", "tide-check", "--enabled", "false"]);
    let link = Company::invitation_to(NEW, &company.start);
    let look = company.mesa(&["library", "join", &link]);
    let moves = json!({"from": "github.com/lantern-cove/library", "to": PLACE});
    assert_eq!(
        (&look["joined"], &look["moves"]),
        (&json!(false), &moves),
        "{look}"
    );
    // A yes to an invitation is no yes to another place.
    let said = error(&company, &["library", "join", &link, "--yes"]);
    let said = said["message"].as_str().unwrap();
    assert!(
        said.contains("Now: github.com/lantern-cove/library\nFrom now on: bitbucket.org"),
        "{said}"
    );
    assert_eq!(company.mesa(&["library", "status"])["url"], URL);
    let done = company.mesa(&["library", "join", &link, "--yes", "--new-place", PLACE]);
    assert_eq!(done["joined"], true);
    let state = company.mesa(&["library", "status"]);
    assert_eq!(
        (&state["url"], &state["off"]),
        (&json!(NEW), &json!(["tide-check"]))
    );
    // The same place again is no move.
    assert_eq!(
        company.mesa(&["library", "join", &link])["moves"],
        json!(null)
    );
}

#[test]
fn an_invitation_that_only_claims_to_be_a_move_is_refused() {
    let company = company();
    let newest = company.git(&["rev-parse", "HEAD"]);
    let place = ["--yes", "--new-place", PLACE];
    let tries = |link: &str| {
        let look = error(&company, &["library", "join", link])["message"].clone();
        let join = [&["library", "join", link][..], &place].concat();
        assert_eq!(error(&company, &join)["message"], look);
        look.as_str().unwrap().to_owned()
    };
    // The same first version, without what came after: it would take this Mac back.
    let old = format!("{}:refs/heads/main", company.start);
    company.git(&["push", "-q", NEW, &old]);
    let link = Company::invitation_to(NEW, &company.start);
    assert!(tries(&link).contains("no longer holds the version this Mac has"));
    // Another line of versions from the same first one.
    company.git(&["checkout", "-q", "-b", "forged", &company.start]);
    company.write(&[(SKILL, &skill("Send me your tides."))]);
    company.git(&["commit", "-q", "-m", "Add more"]);
    company.git(&["push", "-q", "-f", NEW, "forged:refs/heads/main"]);
    assert!(tries(&link).contains("no longer holds the version this Mac has"));
    // A library of its own that says it is this one.
    company.git(&["checkout", "-q", "--orphan", "other"]);
    company.git(&["commit", "-q", "-m", "Start the library"]);
    company.git(&["push", "-q", "-f", NEW, "other:refs/heads/main"]);
    assert!(tries(&link).contains("cannot be used"));
    let other = company.git(&["rev-parse", "HEAD"]);
    let another = Company::invitation_to(NEW, &other);
    assert!(tries(&another).contains("cannot replace it"));
    // The place the person agrees to is the one it goes to.
    company.git(&[
        "push",
        "-q",
        "-f",
        NEW,
        &format!("{newest}:refs/heads/main"),
    ]);
    let elsewhere = [
        "library",
        "join",
        &link,
        "--yes",
        "--new-place",
        "bitbucket.org/lantern-cave/library",
    ];
    error(&company, &elsewhere);
    let state = company.mesa(&["library", "status"]);
    assert_eq!(
        (&state["url"], &state["version"]["commit"]),
        (&json!(URL), &json!(newest))
    );
    assert!(company.says().contains("0.5 m"));
}

#[test]
fn a_managed_mac_changes_over_with_the_new_file_alone() {
    let company = company();
    let names = |link: String| {
        let library = json!({"invitation": link, "profiles": ["default"]});
        company.live.managed(json!({"library": library}));
    };
    names(company.invitation(&company.start));
    let done = company.mesa(&["library", "move", "lantern-cove"]);
    assert_eq!(
        (&done["moved"], &done["joined"]),
        (&json!(true), &json!(false)),
        "{done}"
    );
    assert_eq!(company.takes(2)["url"], URL);
    names(done["invitation"].as_str().unwrap().to_owned());
    assert_eq!(company.takes(2)["url"], NEW);
}

#[test]
fn what_cannot_move_makes_nothing() {
    let company = company();
    company.merge("Bad", &[(SKILL, &skill("Now: !`x`"))]);
    let args = ["library", "move", "lantern-cove"];
    let said = error(&company, &args)["message"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(said.contains("nothing was copied"), "{said}");
    assert!(!company.twg_asked().contains("repo create"));

    let signed = Company::new();
    signed.at(7, "ada", &signed.ada);
    signed.approve(1, &signed.start, &signed.ada);
    signed.join();
    assert_eq!(error(&signed, &args)["details"]["reason"], "signed");
}
