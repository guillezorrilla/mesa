//! The app cases of what an advisor advises by itself (its Advises): its project from the start,
//! the projects it names, or all, after a session's and a project's own advisor.
#![cfg(debug_assertions)]

// Only common::Live: the recorded cases' half of the harness goes unused here.
#[allow(dead_code)]
mod common;

use common::Live;
use common::bots::{argv, done, once, record, refused, with_claude};
use serde_json::{Value, json};

/// What `mesa bots list` says `name` advises by itself.
fn advising(live: &Live, name: &str) -> Value {
    let listed = done(live, &["list"]);
    let bots = listed.as_array().unwrap();
    bots.iter().find(|bot| bot["name"] == name).unwrap()["advising"].clone()
}

/// A session on `project` opened by the person: its id.
fn open(live: &Live, project: &str) -> String {
    let opened = live.json(
        &["open", project, "--goal", "Round the heights", "--json"],
        &[],
    );
    let opened = &opened["data"];
    let id = opened["id"].as_str().or(opened["session"]["id"].as_str());
    let id = id.unwrap_or_else(|| panic!("{opened}")).to_owned();
    argv(live, &id);
    once(live, &format!("typed-{id}"), "");
    id
}

#[test]
fn an_advisor_advises_its_project_from_the_start_and_more_when_set() {
    let live = with_claude();
    let remote = "https://github.com/acme/lantern-cove.git";
    live.git(
        &live.home.join("code/lantern-cove"),
        &["remote", "add", "origin", remote],
    );
    live.tool(
        "gh",
        "case \"$1 $2\" in '--version '|'auth status') exit 0 ;; esac; exit 97",
    );
    let made = [
        "bots",
        "create",
        "sage",
        "--template",
        "advisor",
        "--project",
        "lantern-cove",
        "--json",
    ];
    let made = live.json(&made, &[]);
    assert_eq!(made["data"]["advises"], json!(["this"]), "{made}");
    let advised = open(&live, "lantern-cove");
    assert_eq!(record(&live, &advised)["advisor"]["from"], "advises");
    assert_eq!(
        record(&live, &advised)["advisor"]["checks"],
        json!(["plan", "pull-request"])
    );
    assert!(
        record(&live, &open(&live, "my-app"))
            .get("advisor")
            .is_none()
    );

    done(&live, &["set", "sage", "advises", "all"]);
    assert_eq!(
        record(&live, &open(&live, "my-app"))["advisor"]["from"],
        "advises"
    );
    assert_eq!(advising(&live, "sage"), json!(["lantern-cove", "my-app"]));

    // Another advisor made for the project leaves it with the one it has, and says so.
    let second = [
        "bots",
        "create",
        "owl",
        "--template",
        "advisor",
        "--project",
        "lantern-cove",
        "--json",
    ];
    let second = live.json(&second, &[]);
    assert!(second["data"].get("advises").is_none(), "{second}");
    done(&live, &["set", "owl", "advises", "lantern-cove"]);
    assert_eq!(advising(&live, "sage"), json!(["my-app"]));
    assert_eq!(advising(&live, "owl"), json!(["lantern-cove"]));

    // A project's own advisor wins.
    live.json(
        &[
            "projects",
            "set",
            "lantern-cove",
            "advisor.name",
            "sage",
            "--json",
        ],
        &[],
    );
    assert_eq!(
        record(&live, &open(&live, "lantern-cove"))["advisor"]["from"],
        "project"
    );

    let (_, said) = refused(&live, &["bots", "set", "scout", "advises", "all"], &[]);
    assert!(said.contains("no advisor"), "{said}");
    let (_, said) = refused(&live, &["bots", "set", "sage", "advises", "nowhere"], &[]);
    assert!(said.contains("nowhere"), "{said}");
    done(&live, &["set", "sage", "advises", ""]);
    assert!(done(&live, &["show", "sage"]).get("advises").is_none());
}
