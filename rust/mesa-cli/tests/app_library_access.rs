//! `mesa library access`: who may open the library's repository at GitHub, found by name, and someone new
//! invited by a work email, which is said to cost a seat before it is sent.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::company::{Company, REPO};
use serde_json::{Value, json};

fn company() -> Company {
    let company = Company::merged();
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
    let said = company.error(&["library", "give-access", "mallory"]);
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
    let said = company.refuses(&yes);
    assert!(said.contains("Only an owner of lantern-cove"), "{said}");
    company.answers(
        "POST orgs/lantern-cove/invitations",
        "!gh: No seats left (HTTP 422)",
    );
    let said = company.refuses(&yes);
    assert!(said.contains("No seats left"), "{said}");
    changes(&company);
    // There, joining gives nobody the library.
    company.answers(
        "GET orgs/lantern-cove",
        r#"{"default_repository_permission": "none"}"#,
    );
    let said = company.refuses(&yes);
    assert!(said.contains("no repository by themselves"), "{said}");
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

/// The rows of the open invitations at the host, `after` once `ended` was asked for.
fn invitations(company: &Company, before: &str, ended: &str, after: &str) {
    let log = company.fakes().join("log");
    let script = format!(
        "#!/bin/sh\nif grep -q '{ended}' '{}'; then {after}; else echo '{before}'; fi\n",
        log.display()
    );
    company.answers(&format!("GET {REPO}/invitations?per_page=100"), &script);
}

#[test]
fn an_open_invitation_ends_with_the_access_however_the_name_is_typed() {
    let company = company();
    let maya = r#"{"id": 31, "login": "Maya", "expired": false}"#;
    let uninvite = format!("DELETE {REPO}/invitations/31");
    invitations(&company, maya, &uninvite, "true");
    let said = company.mesa(&["library", "end-access", "mAYA"]);
    assert_eq!(said["ended"], true);
    let ended = [uninvite, format!("DELETE {REPO}/collaborators/mAYA")];
    assert_eq!(changes(&company), ended);
}

#[test]
fn an_invitation_that_ended_is_in_the_log_also_when_github_refuses_the_rest() {
    let company = company();
    let maya = r#"{"id": 31, "login": "maya", "expired": false}"#;
    let uninvite = format!("DELETE {REPO}/invitations/31");
    invitations(&company, maya, &uninvite, "true");
    let off = format!("DELETE {REPO}/collaborators/maya");
    company.answers(&off, "!gh: Must have admin rights (HTTP 403)");
    let said = company.refuses(&["library", "end-access", "maya"]);
    assert!(said.contains("invitation ended, but"), "{said}");
    assert_eq!(changes(&company), [uninvite, off]);
    let ended = || {
        let log = company.live.read(".mesa/default/audit/events.jsonl");
        let lines = log.lines().filter(|l| l.contains("library.access_ended"));
        lines.map(str::to_owned).collect::<Vec<_>>()
    };
    let line: Value = serde_json::from_str(&ended()[0]).unwrap();
    assert_eq!(line["data"], json!({"only": "invitation", "sure": false}));
    // With no invitation nothing ended, and nothing is said to.
    company.answers(&format!("GET {REPO}/invitations?per_page=100"), "");
    company.refuses(&["library", "end-access", "maya"]);
    assert_eq!(ended().len(), 1);
}

#[test]
fn nobody_is_said_to_be_off_while_an_invitation_may_be_open() {
    let company = company();
    let refuses = |before: &str, after: &str| {
        invitations(&company, before, "DELETE", after);
        company.asked();
        company.refuses(&["library", "end-access", "maya"])
    };
    let maya = r#"{"id": 31, "login": "maya", "expired": false}"#;
    let said = refuses(maya, &format!("echo '{maya}'"));
    assert!(said.contains("invitation is still open"), "{said}");
    let log = company.live.read(".mesa/default/audit/events.jsonl");
    assert!(log.contains(r#""sure":false"#), "{log}");
    // One by email, whose account GitHub does not say.
    let nameless = r#"{"id": 32, "login": null, "expired": false}"#;
    let said = refuses(nameless, &format!("echo '{nameless}'"));
    assert!(said.contains("does not say whose"), "{said}");
    let said = refuses(maya, "echo 'gh: Bad gateway (HTTP 502)' >&2; exit 1");
    assert!(said.contains("could not read"), "{said}");
    // One that ran out lets nobody in.
    let old = r#"{"id": 33, "login": null, "expired": true}"#;
    invitations(&company, old, "DELETE", &format!("echo '{old}'"));
    company.mesa(&["library", "end-access", "maya"]);
}

/// The library in a person's own account, with GitHub's answers of 2026-12-22.
fn personal() -> Company {
    let company = company();
    company.answers(&format!("GET {REPO}"), r#"{"owner": {"type": "User"}}"#);
    let maya = format!("{REPO}/collaborators/maya");
    let read = r#"case "$*" in *pull*) echo 'gh: Cannot assign maya permission of read (Validation Failed) (HTTP 422)' >&2; exit 1 ;; esac"#;
    company.answers(&format!("PUT {maya}"), &format!("#!/bin/sh\n{read}\n"));
    company
}

#[test]
fn on_a_personal_account_the_right_to_change_is_asked_for_before_it_is_given() {
    let company = personal();
    let look = company.mesa(&["library", "give-access", "maya"]);
    assert_eq!(
        (&look["given"], &look["can"]),
        (&json!(false), &json!("change"))
    );
    let means = look["means"].as_str().unwrap();
    assert!(means.contains("the right to change"), "{means}");
    // A yes is not the right to change.
    let look = company.mesa(&["library", "give-access", "maya", "--yes"]);
    assert_eq!(look["given"], false);
    assert_eq!(changes(&company), Vec::<String>::new());

    let row = |may: &str| format!("{}\n", json!({"login": "Maya", "may": may}));
    let open = format!("GET {REPO}/invitations?per_page=100");
    let direct = format!("GET {REPO}/collaborators?affiliation=direct&per_page=100");
    company.answers(&direct, "");
    company.answers(&open, &row("write"));
    let give = ["library", "give-access", "maya", "--can", "change"];
    let (_, said, _) = company.live.run(&give, "", &[]);
    let words = "maya was invited. They can use and change the library once they accept";
    assert!(said.contains(words) && !said.contains('!'), "{said}");
    let put = format!(r#"PUT {REPO}/collaborators/maya {{"permission":"push"}}"#);
    assert_eq!(changes(&company), [put]);

    let (_, said, _) = company.live.run(&["library", "end-access", "bo"], "", &[]);
    assert!(said.contains("bo was taken off the list."), "{said}");
    assert!(!said.contains("organization"), "{said}");
}

#[test]
fn what_github_gave_is_said_when_it_is_not_what_was_asked() {
    let company = company();
    let direct = format!("GET {REPO}/collaborators?affiliation=direct&per_page=100");
    company.answers(&format!("GET {REPO}/invitations?per_page=100"), "");
    let row = json!({"login": "maya", "admin": false, "push": true}).to_string();
    company.answers(&direct, &format!("{row}\n"));
    company.answers(&format!("GET {REPO}/teams?per_page=100"), "");
    let given = company.mesa(&["library", "give-access", "maya"]);
    assert_eq!(given["can"], "change");
    let warning = given["warning"].as_str().unwrap();
    assert!(warning.contains("they can use and change"), "{warning}");
    company.answers(&direct, "!gh: Bad gateway (HTTP 502)");
    let (_, said, _) = company
        .live
        .run(&["library", "give-access", "maya"], "", &[]);
    assert!(
        said.contains("could not read") && !said.contains("maya can use"),
        "{said}"
    );
    let given = company.mesa(&["library", "give-access", "maya"]);
    assert_eq!(given["invited"], Value::Null);
}

#[test]
fn what_the_organization_gives_everyone_is_said_too() {
    let company = company();
    company.answers(
        "GET orgs/lantern-cove",
        r#"{"default_repository_permission": "write"}"#,
    );
    let look = company.mesa(&["library", "give-access", "lee@lanterncove.example"]);
    assert_eq!(look["can"], "change");
    let means = look["means"].as_str().unwrap();
    assert!(
        means.contains("can use and change the library, so they can too"),
        "{means}"
    );

    let direct = format!("GET {REPO}/collaborators?affiliation=direct&per_page=100");
    company.answers(&direct, "");
    let old = json!({"login": "bo", "may": "admin", "expired": true});
    company.answers(
        &format!("GET {REPO}/invitations?per_page=100"),
        &format!("{old}\n"),
    );
    let team = json!({"slug": "harbour", "name": "Harbour", "admin": false, "push": false});
    company.answers(
        &format!("GET {REPO}/teams?per_page=100"),
        &format!("{team}\n"),
    );
    let given = company.mesa(&["library", "give-access", "team:harbour"]);
    assert_eq!(given["can"], "change");
    assert!(given["warning"].is_string());
    let bo = &company.mesa(&["library", "access"])["people"][0];
    assert_eq!(
        (&bo["can"], &bo["expired"]),
        (&json!("manage"), &json!(true))
    );
}
