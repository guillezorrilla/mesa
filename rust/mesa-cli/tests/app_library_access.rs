//! `mesa library access`: who may open the library's repository at GitHub, found by name, and someone new
//! invited by a work email, which is said to cost a seat before it is sent.

#[allow(dead_code)]
mod common;

use common::company::{Company, SKILL, skill};
use serde_json::{Value, json};

const REPO: &str = "repos/lantern-cove/library";

fn company() -> Company {
    let mut company = Company::empty();
    let files = [
        ("library.yaml", "version: 1\nname: Lantern Cove\n"),
        (SKILL, &skill("Add 0.3 m.")),
    ];
    company.start = company.merge("Start the library", &files);
    company.sits(7, "ada", &company.ada);
    company.join();
    company.answers(
        "GET orgs/lantern-cove",
        r#"{"default_repository_permission": "read"}"#,
    );
    company.answers("GET orgs/lantern-cove/members/maya", "");
    company.asked();
    company
}

fn error(company: &Company, args: &[&str]) -> Value {
    let said = company.live.said(&[args, &["--json"]].concat(), "", &[]);
    assert_eq!(said["ok"], false, "{args:?}: {said}");
    said["error"].clone()
}

/// What was asked of GitHub that changes something.
fn changes(company: &Company) -> Vec<String> {
    let all = company.asked();
    let all = all
        .lines()
        .filter(|l| !l.starts_with("GET ") && !l.contains("graphql"));
    all.map(|l| l.trim().to_owned()).collect()
}

#[test]
fn people_and_teams_are_found_by_name_and_given_what_was_picked() {
    let company = company();
    let answer = json!({"data": {"organization": {
        "membersWithRole": {"nodes": [{"login": "maya", "name": "Maya Tides"}]},
        "teams": {"nodes": [{"slug": "harbour", "name": "Harbour", "members": {"totalCount": 4}}]}}}});
    company.answers("POST graphql", &answer.to_string());
    let found = company.mesa(&["library", "find-people", "ma"]);
    let person = json!({"who": "maya", "kind": "person", "name": "Maya Tides", "detail": "maya"});
    let team = json!({"who": "team:harbour", "kind": "team", "name": "Harbour", "detail": "Team, 4 people"});
    assert_eq!(found["people"], json!([person, team]));
    assert_eq!(changes(&company), Vec::<String>::new());
    company.mesa(&["library", "give-access", "maya"]);
    company.mesa(&["library", "give-access", "team:harbour", "--can", "change"]);
    company.mesa(&["library", "end-access", "team:harbour"]);
    let team = "orgs/lantern-cove/teams/harbour/repos/lantern-cove/library";
    assert_eq!(
        changes(&company),
        [
            format!(r#"PUT {REPO}/collaborators/maya {{"permission":"pull"}}"#),
            format!(r#"PUT {team} {{"permission":"push"}}"#),
            format!("DELETE {team}"),
        ]
    );
    // Someone from outside could cost a seat, so nobody is let in by a name alone.
    let said = error(&company, &["library", "give-access", "mallory"]);
    assert_eq!(said["details"]["field"], "who");
    assert!(
        said["message"]
            .as_str()
            .unwrap()
            .contains("not in lantern-cove"),
        "{said}"
    );
    for odd in [
        "../../orgs/x",
        "team:../x",
        "a b",
        "@",
        "x@",
        "x@y",
        "",
        "-X",
    ] {
        let said = company
            .live
            .said(&["library", "give-access", "--json", "--", odd], "", &[]);
        assert_eq!(said["ok"], false, "{odd}: {said}");
    }
    assert_eq!(changes(&company), Vec::<String>::new());
}

#[test]
fn an_email_is_sent_only_once_the_seat_was_read() {
    let company = company();
    let give = ["library", "give-access", "lee@lanterncove.example"];
    let look = company.mesa(&give);
    assert_eq!(look["given"], false);
    let means = look["means"].as_str().unwrap();
    assert!(
        means.contains("may charge") && means.contains("only an owner"),
        "{means}"
    );
    assert_eq!(changes(&company), Vec::<String>::new());
    let yes = [&give[..], &["--yes"]].concat();
    assert_eq!(company.mesa(&yes)["invited"], true);
    let sent = r#"POST orgs/lantern-cove/invitations {"email":"lee@lanterncove.example","role":"direct_member"}"#;
    assert_eq!(changes(&company), [sent]);

    company.answers(
        "POST orgs/lantern-cove/invitations",
        "!gh: Must be an owner (HTTP 403)",
    );
    let said = error(&company, &yes);
    assert!(
        said["message"]
            .as_str()
            .unwrap()
            .contains("Only an owner of lantern-cove"),
        "{said}"
    );
    company.answers(
        "POST orgs/lantern-cove/invitations",
        "!gh: No seats left (HTTP 422)",
    );
    let said = error(&company, &yes);
    assert!(
        said["message"].as_str().unwrap().contains("No seats left"),
        "{said}"
    );
    changes(&company);
    // There, joining gives nobody the library.
    company.answers(
        "GET orgs/lantern-cove",
        r#"{"default_repository_permission": "none"}"#,
    );
    let said = error(&company, &yes);
    assert!(
        said["message"]
            .as_str()
            .unwrap()
            .contains("no repository by themselves"),
        "{said}"
    );
    assert_eq!(changes(&company), Vec::<String>::new());
}

#[test]
fn the_list_says_who_was_given_it_and_who_did_not_answer_yet() {
    let company = company();
    let row = |v: Value| format!("{v}\n");
    company.answers(
        &format!("GET {REPO}/collaborators?affiliation=direct&per_page=100"),
        &(row(json!({"login": "ada", "admin": true, "push": true}))
            + &row(json!({"login": "maya", "admin": false, "push": false}))),
    );
    company.answers(
        &format!("GET {REPO}/teams?per_page=100"),
        &row(json!({"slug": "harbour", "name": "Harbour", "admin": false, "push": true})),
    );
    company.answers(
        "GET orgs/lantern-cove/invitations?per_page=100",
        r#"[{"id": 31, "email": "lee@lanterncove.example"}, {"id": 32, "email": null}]"#,
    );
    let all = company.mesa(&["library", "access"]);
    let all: Vec<_> = all["people"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            let text = |key: &str| p[key].as_str().unwrap().to_owned();
            (text("who"), text("can"), p["invited"] == true)
        })
        .collect();
    let row = |who: &str, can: &str, invited| (who.to_owned(), can.to_owned(), invited);
    assert_eq!(
        all,
        [
            row("ada", "manage", false),
            row("maya", "use", false),
            row("team:harbour", "change", false),
            row("invitation:31", "use", true)
        ]
    );
    company.asked();
    company.mesa(&["library", "end-access", "invitation:31"]);
    assert_eq!(
        changes(&company),
        ["DELETE orgs/lantern-cove/invitations/31"]
    );
}
