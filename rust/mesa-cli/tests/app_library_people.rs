//! `mesa library` for who runs one: starting it, its people and their keys, against fakes of GitHub's
//! API, the Secure Enclave and ssh-keygen (tests/common/company.rs), and a git repository on this Mac.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::company::{Company, REPO, URL};
use common::touch::Touch;
use serde_json::{Value, json};

fn row(company: &Company, login: &str) -> Value {
    let all = company.mesa(&["library", "people"]);
    let all = all["people"].as_array().unwrap().clone();
    all.into_iter().find(|p| p["login"] == login).unwrap()
}

/// The code of `touch`'s key, as its person reads it on their own Mac.
fn code(company: &Company) -> String {
    let said = company.mesa(&["library", "key"]);
    said["code"].as_str().unwrap().to_owned()
}

fn sent(company: &Company, id: u64, touch: &Touch) {
    let comment = json!({"id": id, "body": format!("mesa-library-key {}", touch.text())});
    let path = format!("GET {REPO}/commits/{}/comments?per_page=100", company.start);
    company.answers(&path, &format!("{comment}\n"));
}

#[test]
fn an_admin_invites_and_someone_else_says_yes() {
    let company = Company::at_cys();
    let eve = Touch::new();
    company.at(5, "eve", &eve);
    let eves = code(&company);
    company.at(9, "cy", &company.cy);
    company.asked();
    let args = [
        "library", "invite", "eve", "--role", "approver", "--parts", "skills",
    ];
    let said = company.mesa(&args);
    assert_eq!(said["host"], json!({"set": true}));
    let asked = company.asked();
    assert!(
        asked.contains(&format!(
            "PUT {REPO}/collaborators/eve {{\"permission\":\"push\"}}"
        )),
        "{asked}"
    );
    let link = said["link"].as_str().unwrap();
    let read = company.mesa(&["--profile", "default", "library", "join", link]);
    assert_eq!(
        (&read["from"], &read["owner"]),
        (&json!("cy"), &json!("ada"))
    );
    let eve_row = row(&company, "eve");
    assert_eq!(
        (&eve_row["waits"], &eve_row["addedBy"]),
        (&json!(["cy"]), &json!(["cy"]))
    );
    assert_eq!(
        (&eve_row["role"], &eve_row["parts"]),
        (&json!("approver"), &json!(["skills"]))
    );
    assert_eq!(eve_row["may"]["confirm"], false);
    // Again, as when the first one ran out: no second change.
    company.mesa(&args);
    assert_eq!(company.mesa(&["library", "status"])["roles"], 1);
    company.refuses(&["library", "invite", "eve"]);

    // Her key, which only a code that she read out puts in.
    sent(&company, 5, &eve);
    let seen = ["--role", "approver", "--parts", "skills"];
    let accept = [&["library", "accept-key", "eve"][..], &seen].concat();
    let confirm = [
        &["library", "confirm", "eve"][..],
        &seen,
        &["--code", &eves],
    ]
    .concat();
    assert_eq!(row(&company, "eve")["sentKey"], eves.as_str());
    let why = company.refuses(&[&accept[..], &["--code", "7Q2M-K9TX-4HWB"]].concat());
    assert!(why.contains("in person or by phone"), "{why}");
    company.mesa(&[&accept[..], &["--code", &eves]].concat());
    assert_eq!(row(&company, "eve")["key"], eves.as_str());

    // Cy cannot confirm her, and Ada can, with the code.
    let why = company.refuses(&confirm);
    assert!(why.contains("cannot confirm it"), "{why}");
    company.at(7, "ada", &company.ada);
    assert_eq!(row(&company, "eve")["may"]["confirm"], true);
    company.refuses(&[
        "library", "confirm", "eve", "--role", "approver", "--parts", "skills",
    ]);
    // Cy raised her after Ada looked: Ada's yes was to less.
    company.at(9, "cy", &company.cy);
    company.mesa(&["library", "role", "eve", "admin"]);
    company.at(7, "ada", &company.ada);
    let why = company.refuses(&confirm);
    assert!(why.contains("eve has --role admin now"), "{why}");
    // Taking a part of it away is no yes; giving more is, to the key as well.
    company.mesa(&["library", "role", "eve", "approver", "--parts", "skills"]);
    let why = company.refuses(&["library", "role", "eve", "approver"]);
    assert!(why.contains("in person or by phone"), "{why}");
    company.mesa(&confirm);
    let why = company.refuses(&confirm);
    assert!(why.contains("waits for no yes"), "{why}");
    let eve_row = row(&company, "eve");
    assert_eq!(
        (&eve_row["waits"], &eve_row["addedBy"]),
        (&json!([]), &json!(["cy"]))
    );
    assert_eq!(company.takes(1)["refused"], json!([]));
}

#[test]
fn a_role_is_changed_by_who_may() {
    let company = Company::at_cys();
    company.asked();
    let said = company.mesa(&["library", "role", "bo", "admin"]);
    let why = "cy made bo an admin, who approves nothing until someone else confirms it";
    assert_eq!(said["told"], json!([why]));
    assert!(
        company
            .asked()
            .contains("collaborators/bo {\"permission\":\"admin\"}")
    );
    let why = company.refuses(&["library", "role", "bo", "member"]);
    assert!(why.contains("only the owner may"), "{why}");
    let why = company.refuses(&["library", "role", "cy", "member"]);
    assert!(why.contains("their own role"), "{why}");
    company.refuses(&["library", "role", "bo", "owner"]);
    company.refuses(&["library", "role", "bo", "member", "--parts", "skills"]);
    company.refuses(&["library", "role", "nobody", "member"]);

    company.at(7, "ada", &company.ada);
    company.mesa(&["library", "role", "bo", "member"]);
    company.at(8, "bo", &company.bo);
    let why = company.refuses(&["library", "invite", "bo", "--role", "admin"]);
    assert!(why.contains("already"), "{why}");
    let why = company.refuses(&["library", "invite", "cy", "--role", "admin"]);
    assert!(why.contains("only the owner or an admin may"), "{why}");
    let why = company.refuses(&["library", "remove", "cy"]);
    assert!(why.contains("only the owner may"), "{why}");
    let mine = row(&company, "cy");
    let no = json!({"confirm": false, "change": false, "remove": false, "offer": false, "acceptKey": false});
    assert_eq!(mine["may"], no);
    // No session does any of it.
    let window = [("MESA_SESSION_ID", "wo12rker")];
    for args in [
        &["library", "role", "bo", "admin"][..],
        &["library", "invite", "eve"],
        &["library", "confirm", "eve"],
        &["library", "remove", "bo"],
        &["library", "owner", "cy"],
        &["library", "accept-key", "bo"],
        &["library", "key", "--new"],
        &["library", "start", "x", "--name", "X"],
    ] {
        assert_eq!(company.live.run(args, "", &window).0, Some(2), "{args:?}");
    }
}

#[test]
fn someone_removed_is_kept_out_at_the_host_too() {
    let company = Company::at_cys();
    let invitation = json!({"id": 8, "login": "bo", "invitation": 31, "expired": false});
    company.answers(
        &format!("GET {REPO}/invitations?per_page=100"),
        &format!("{invitation}\n"),
    );
    company.asked();
    let said = company.mesa(&["library", "remove", "bo"]);
    assert_eq!(said["alsoClose"][0], "the GitHub account in lantern-cove");
    let asked = company.asked();
    assert!(
        asked.contains(&format!("DELETE {REPO}/invitations/31")),
        "{asked}"
    );
    assert!(
        asked.contains(&format!("DELETE {REPO}/collaborators/bo")),
        "{asked}"
    );
    assert_eq!(said["host"]["set"], false, "the invitation is still listed");
    company.refuses(&["library", "remove", "ada"]);
    company.refuses(&["library", "invite", "nobody-there"]);
    company.refuses(&["library", "invite", "../../orgs/x"]);
    company.refuses(&["library", "accept-key", "ada"]);

    // What the host does not do is said, with who can.
    company.answers("GET users/fay", "{\"id\": 4, \"login\": \"fay\"}");
    company.answers(
        &format!("PUT {REPO}/collaborators/fay"),
        "!gh: Must have admin rights (HTTP 403)",
    );
    let admin = json!({"id": 7, "login": "ada", "admin": true, "push": true});
    let reader = json!({"id": 2, "login": "ivo", "admin": false, "push": false});
    let stranger = json!({"id": 3, "login": "gil", "admin": false, "push": true});
    let cy = json!({"id": 9, "login": "cy", "admin": false, "push": true});
    company.answers(
        &format!("GET {REPO}/collaborators?per_page=100"),
        &format!("{admin}\n{stranger}\n{cy}\n{reader}\n"),
    );
    company.answers(&format!("GET {REPO}/invitations?per_page=100"), "");
    let said = company.mesa(&["library", "invite", "fay"]);
    assert_eq!(
        (&said["host"]["set"], &said["host"]["who"]),
        (&json!(false), &json!(["ada"]))
    );
    let all = company.mesa(&["library", "people"]);
    let kinds: Vec<Value> = all["differences"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| json!([d["login"], d["kind"]]))
        .collect();
    assert_eq!(
        kinds,
        [
            json!(["cy", "less"]),
            json!(["fay", "none"]),
            json!(["gil", "unknown"]),
            json!(["ivo", "readers"])
        ]
    );
}

/// The host knows an account by its id: a name may be another's by now, and a team may let it in still.
#[test]
fn the_host_is_asked_for_the_account_and_not_for_its_name() {
    let company = Company::at_cys();
    company.sits(8, "bo", &company.bo);
    company.sits(9, "cy", &company.cy);
    company.answers("GET user/8", r#"{"id": 8, "login": "bo-renamed"}"#);
    company.asked();
    let raised = company.mesa(&["library", "role", "bo", "approver"]);
    assert_eq!(raised["host"]["set"], true);
    assert!(company.asked().contains("collaborators/bo-renamed {"));
    let left = json!({"id": 8, "login": "bo-renamed", "admin": false, "push": true});
    let people = format!("GET {REPO}/collaborators?per_page=100");
    company.answers(&people, &format!("{left}\n"));
    let said = company.mesa(&["library", "remove", "bo"]);
    assert_eq!(said["host"]["set"], false);
    let why = said["host"]["why"].as_str().unwrap();
    assert!(
        why.contains("bo-renamed still has the right to write"),
        "{why}"
    );

    let own = r#"{"private": true, "owner": {"type": "User"}}"#;
    company.answers(&format!("GET {REPO}"), own);
    company.answers("GET users/fay", r#"{"id": 4, "login": "fay"}"#);
    company.answers("GET user/4", r#"{"id": 4, "login": "fay"}"#);
    let said = company.mesa(&["library", "invite", "fay", "--role", "admin"]);
    let why = said["host"]["why"].as_str().unwrap();
    assert!(why.contains("personal account"), "{why}");
}

#[test]
fn the_ownership_is_offered_and_answered() {
    let company = Company::at_cys();
    let owner = |more: &str| company.mesa(&["library", "owner", more]);
    company.refuses(&["library", "owner", "cy"]);
    company.refuses(&["library", "owner", "--accept"]);
    company.at(7, "ada", &company.ada);
    company.refuses(&["library", "owner", "bo"]);
    company.refuses(&["library", "owner", "cy", "--cancel"]);
    owner("cy");
    assert_eq!(row(&company, "cy")["offered"], true);
    owner("--cancel");
    owner("cy");
    company.at(9, "cy", &company.cy);
    owner("--decline");
    assert_eq!(row(&company, "cy")["offered"], false);
    company.at(7, "ada", &company.ada);
    owner("cy");
    company.at(9, "cy", &company.cy);
    owner("--accept");
    assert_eq!(row(&company, "cy")["role"], "owner");
    assert_eq!(row(&company, "ada")["role"], "admin");
}

#[test]
fn nothing_changes_without_the_key_and_a_touch() {
    let company = Company::at_cys();
    std::fs::write(company.fakes().join("no-touch"), "").unwrap();
    let why = company.refuses(&["library", "remove", "bo"]);
    assert!(why.contains("needs your touch"), "{why}");
    let other = Touch::new();
    company.at(9, "cy", &other);
    let why = company.refuses(&["library", "remove", "bo"]);
    assert!(why.contains("not the one the library has for you"), "{why}");
    // One that an agent put there, which asks for no finger or is another's.
    company.has_key(&company.cy);
    company.enclave("none");
    for args in [
        &["library", "remove", "bo"][..],
        &["library", "key"],
        &["library", "key", "--new"],
    ] {
        let why = company.refuses(args);
        assert!(
            why.contains("not one that this Mac asks your finger for"),
            "{why}"
        );
    }
    company.sits(9, "cy", &Touch::new());
    company.has_key(&company.cy);
    company.refuses(&["library", "key"]);
    let tags = company.git(&["ls-remote", "--tags", URL]);
    assert_eq!(tags, "");
    assert_eq!(company.takes(1)["roles"], 0);
}

#[test]
fn a_key_is_made_once_and_sent_to_the_admins() {
    let company = Company::new();
    company.join();
    let eve = Touch::new();
    company.sits(5, "eve", &eve);
    assert_eq!(company.mesa(&["library", "key"])["code"], Value::Null);
    company.asked();
    let made = company.mesa(&["library", "key", "--new"]);
    assert_eq!(made["sent"], true);
    let asked = company.asked();
    assert!(asked.contains("-k p-256-ne -t bio"), "{asked}");
    let comment = format!(
        "POST {REPO}/commits/{}/comments {{\"body\":\"mesa-library-key {}\"}}",
        company.start,
        eve.text()
    );
    assert!(asked.contains(&comment), "{asked}");
    let again = company.mesa(&["library", "key", "--new"]);
    assert_eq!(again["code"], made["code"]);
    assert!(!company.asked().contains("create-ctk-identity"));

    let other = Company::new();
    other.sits(5, "eve", &eve);
    std::fs::write(other.fakes().join("no-touch-id"), "").unwrap();
    let why = other.refuses(&["library", "key", "--new"]);
    assert!(why.contains("Touch ID"), "{why}");
}

/// An empty repository at a host that puts the rules in force, and this Mac as Ada's.
fn before_the_start() -> Company {
    let company = Company::empty();
    company.sits(7, "ada", &company.ada);
    company.answers("GET orgs/lantern-cove", r#"{"plan": {"name": "team"}}"#);
    company.answers(&format!("GET {REPO}"), r#"{"private": true}"#);
    company.answers(
        &format!("GET {REPO}/commits?per_page=1"),
        "!gh: Git Repository is empty. (HTTP 409)",
    );
    company.answers(&format!("GET {REPO}/rulesets"), "[]");
    company.answers(
        &format!("GET {REPO}/rulesets/1"),
        r#"{"enforcement": "active", "bypass_actors": []}"#,
    );
    company.answers(&format!("GET {REPO}/rules/branches/main"), RULES);
    company.asked();
    company
}

const RULES: &str = r#"[{"type": "deletion", "ruleset_id": 1}, {"type": "non_fast_forward", "ruleset_id": 1},
  {"type": "pull_request", "ruleset_id": 1, "parameters": {"required_approving_review_count": 1,
   "dismiss_stale_reviews_on_push": true, "require_last_push_approval": true}}]"#;
const START: [&str; 8] = [
    "library",
    "start",
    "--signed",
    "lantern-cove",
    "--name",
    "Lantern Cove",
    "--repository",
    "library",
];

#[test]
fn a_library_starts_where_the_host_asks_a_second_person() {
    let company = before_the_start();
    let said = company.mesa(&START);
    assert_eq!(
        (&said["started"], &said["owner"]),
        (&json!(true), &json!("ada"))
    );
    let asked = company.asked();
    let off = asked.find(r#""enforcement":"disabled""#).unwrap();
    let on = asked.find(&format!("PUT {REPO}/rulesets/1")).unwrap();
    assert!(
        off < on && asked.contains(r#""allowed_merge_methods":["rebase"]"#),
        "{asked}"
    );
    let all = company.mesa(&["library", "people"]);
    assert_eq!(
        (&all["me"], &all["key"]["accepted"]),
        (&json!("owner"), &json!(true))
    );
    let eve = json!({"id": 5, "login": "eve"}).to_string();
    company.answers("GET users/eve", &eve);
    let said = company.mesa(&["library", "invite", "eve", "--role", "admin"]);
    assert_eq!(said["told"], json!(["ada made eve an admin"]));
    company.refuses(&START);
}

#[test]
fn a_library_does_not_start_where_one_person_could_change_it() {
    let refused = |why: &str, pushed: bool, change: &dyn Fn(&Company)| {
        let company = before_the_start();
        change(&company);
        let said = company.refuses(&START);
        assert!(said.contains(why), "{why}: {said}");
        assert_eq!(
            company.mesa(&["library", "status"]),
            json!({"joined": false})
        );
        assert_eq!(
            !company.git(&["ls-remote", URL]).is_empty(),
            pushed,
            "{why}"
        );
    };
    refused("On the free plan", false, &|c| {
        c.answers("GET orgs/lantern-cove", r#"{"plan": {"name": "free"}}"#)
    });
    refused("Move it to a paid plan", false, &|c| {
        c.answers(
            &format!("POST {REPO}/rulesets"),
            "!gh: Upgrade to GitHub Pro or make this repository public (HTTP 403)",
        );
    });
    refused("Must have admin rights", false, &|c| {
        c.answers(
            &format!("POST {REPO}/rulesets"),
            "!gh: Must have admin rights (HTTP 403)",
        );
    });
    refused("not private", false, &|c| {
        c.answers(&format!("GET {REPO}"), r#"{"private": false}"#)
    });
    refused("has files already", false, &|c| {
        c.answers(&format!("GET {REPO}/commits?per_page=1"), "[{}]")
    });
    refused("lets someone past", true, &|c| {
        let bypass = r#"{"enforcement": "active", "bypass_actors": [{"actor_id": 1}]}"#;
        c.answers(&format!("GET {REPO}/rulesets/1"), bypass);
    });
    for weak in [
        RULES.replace(": 1,\n", ": 0,\n"),
        RULES.replace("approval\": true", "approval\": false"),
        "[]".into(),
    ] {
        refused("does not ask a second person", true, &|c| {
            c.answers(&format!("GET {REPO}/rules/branches/main"), &weak);
        });
    }
}

#[test]
fn an_account_its_company_manages_can_be_invited() {
    let company = Company::at_cys();
    let account = r#"{"id": 4, "login": "ada_lantern"}"#;
    company.answers("GET users/ada_lantern", account);
    company.answers("GET user/4", account);
    company.asked();
    let said = company.mesa(&["library", "invite", "ada_lantern"]);
    assert_eq!(said["host"], json!({"set": true}));
    let asked = company.asked();
    assert!(
        asked.contains(&format!("PUT {REPO}/collaborators/ada_lantern ")),
        "{asked}"
    );
    assert_eq!(row(&company, "ada_lantern")["role"], "member");
    company.asked();
    for odd in [
        "_",
        "_ada",
        "ada_",
        "ada__cove",
        "a_b_c",
        "ada_co-ve",
        "ada_x/..",
        "ada_x?y",
        "ada_x y",
    ] {
        company.refuses(&["library", "invite", odd]);
        let asked = company.asked();
        assert!(!asked.contains("GET users/"), "{odd}: {asked}");
    }
}

/// GitHub lists an invitation by email with no account.
#[test]
fn nobody_is_said_to_be_out_while_an_invitation_names_nobody() {
    let company = Company::at_cys();
    let nameless = json!({"id": null, "login": null, "invitation": 32, "expired": false});
    let path = format!("GET {REPO}/invitations?per_page=100");
    company.answers(&path, &format!("{nameless}\n"));
    let said = company.mesa(&["library", "remove", "bo"]);
    assert_eq!(said["host"]["set"], false);
    let why = said["host"]["why"].as_str().unwrap();
    assert!(why.contains("does not say whose"), "{why}");
}
