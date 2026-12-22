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
    let told = "Your company moved you from Lantern Cove's library to Lantern Cove's";
    assert_eq!(company.told()[..2], [told, told]);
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
    // Proposing looks at the host first, and does not bring it in either.
    company.mesa(&["library", "change", "tide-check"]);
    let mine = ".mesa/default/library-drafts";
    let start = company.start.get(..12).unwrap();
    company.live.write(
        &format!("{mine}/{start}/tide-check/mine/SKILL.md"),
        &skill("Add 0.6 m."),
    );
    let args = [
        "library",
        "propose",
        "tide-check",
        "--why=More",
        "--seen=x",
        "--json",
    ];
    let said = company.live.said(&args, "", &[]);
    assert_eq!(said["error"]["code"], "no_access", "{said}");
    assert!(company.says().contains("Add 0.3 m."));
    // It is not the company's, so it may be left.
    assert_eq!(company.mesa(&["library", "leave"])["left"], true);
}

#[test]
fn a_first_join_that_fails_says_why() {
    let company = company();
    names(&company, &company.invitation(&"a".repeat(40)), "default");
    let state = company.mesa(&["library", "take"]);
    assert_eq!(state["joined"], false);
    let why = state["waiting"].as_str().unwrap();
    assert!(!why.contains("within five minutes"), "{why}");
    assert!(doctor(&company).contains(why));
    names(&company, &company.invitation(&company.start), "default");
    assert!(company.takes(1)["waiting"].is_null());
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
    // Nor by an agent that Mesa did not start.
    let links = company.live.home.join(".mesa/default/library/skills");
    assert!(!links.exists());
    // On again it is there without a new version, and goes on from where it was.
    company.git(&[
        "push",
        "-q",
        "-f",
        "origin",
        &format!("{}:main", company.start),
    ]);
    std::fs::remove_file(company.live.managed_file()).unwrap();
    company.takes(1);
    assert!(company.says().contains("Add 0.3 m."));
    company.git(&["push", "-q", "-f", "origin", "main"]);
    company.takes(2);
}

#[test]
fn the_switch_turns_off_every_command_of_it_but_looking_and_leaving() {
    let table: Value = serde_json::from_str(include_str!("../../mesa-core/commands.json")).unwrap();
    let company = company();
    company.live.managed(json!({"library": {"enabled": false}}));
    for command in table["commands"].as_array().unwrap() {
        let name = command["name"].as_str().unwrap();
        let answers = ["library", "library status", "library take", "library leave"];
        if !name.starts_with("library") || answers.contains(&name) {
            continue;
        }
        let mut args: Vec<String> = name.split(' ').map(str::to_owned).collect();
        let given = command["args"].as_array().map_or(0, Vec::len);
        args.extend(std::iter::repeat_n("x".to_owned(), given));
        for (flag, about) in command["flags"].as_object().into_iter().flatten() {
            if about["required"] == true {
                args.push(format!("--{flag}=x"));
            }
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        assert_eq!(refused(&company, &args), "library.enabled", "{name}");
    }
}

#[test]
fn a_session_that_starts_takes_the_skills_away_once_it_is_turned_off() {
    let company = company();
    company.live.tool("claude", common::bots::CLAUDE);
    company.join();
    let links = company.live.home.join(".mesa/default/library/skills");
    assert!(links.exists());
    company.live.managed(json!({"library": {"enabled": false}}));
    company.mesa(&["open", "lantern-cove"]);
    let since = std::time::Instant::now();
    while links.exists() {
        assert!(
            since.elapsed().as_secs() < 20,
            "the start took nothing away"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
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
