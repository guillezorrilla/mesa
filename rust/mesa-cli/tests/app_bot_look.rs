//! The app cases of `mesa bots look` (ADR-0039): what waits for the person read by Mesa, next steps
//! picked by an agent with no tools, and none of it done by itself.

use crate::common;

use common::bots::{
    HEADLESS, SONNET, answers, done, inside, mesa, record, refused, row, scheduled, scout, set,
    tick, used,
};
use common::trackers::Trackers;
use common::{Live, case};
use serde_json::{Value, json};

#[test]
fn bots_look_help() {
    case("bots-look-help", &["bots", "look", "--help"], 0);
}

/// A gh that only lists, and keeps what it was asked.
const GH: &str = r#"echo "$*" >> "$HOME/gh-asked"
case "$1 $2" in
  '--version '|'auth status') exit 0 ;;
esac
case "$*" in *'pullRequests(states: OPEN'*) cat "$HOME/list.json"; exit 0 ;; esac
echo 'fake gh: refused' >&2; exit 97
"#;
const LOOK: &str = ".mesa/default/bot-look-around.yaml";

/// The pull request `n` that asks `who` for a review.
fn pr(n: u64, who: &str) -> Value {
    json!({"number": n, "title": format!("Tide change {n}"), "headRefName": "b", "state": "OPEN",
        "url": format!("https://github.com/acme/lantern-cove/pull/{n}"),
        "updatedAt": "2026-01-01T00:00:00Z", "author": {"login": "rosa"},
        "reviewRequests": {"nodes": [{"requestedReviewer": {"login": who}}]},
        "reviews": {"nodes": []}, "comments": {"nodes": []}, "commits": {"nodes": []},
        "reviewThreads": {"nodes": []}})
}

fn prs(live: &Live, all: &[Value]) {
    let all = json!({"data": {"viewer": {"login": "me"}, "repository": {"pullRequests": {"nodes": all}}}});
    live.write("list.json", &all.to_string());
}

/// `scout` on lantern-cove, where an item is planned, a session finished unread and a review is asked
/// of me; and what is somebody else's.
fn cove() -> Live {
    let live = Live::new();
    live.tool("claude", HEADLESS);
    live.tool("gh", GH);
    let project = live.home.join("code/lantern-cove");
    let remote = "https://github.com/acme/lantern-cove.git";
    live.git(&project, &["remote", "add", "origin", remote]);
    scout(&live);
    let item = [
        "items",
        "add",
        "scout",
        "Check the gauge",
        "--done",
        "It reads",
    ];
    done(&live, &item);
    let ended = common::now();
    let over = |more: Value| {
        let mut fields = json!({"endedAt": ended, "unread": true});
        for (key, value) in more.as_object().unwrap() {
            fields[key] = value.clone();
        }
        fields
    };
    live.session("boat0001", over(json!({"name": "Count the boats"})));
    live.session("boat0002", over(json!({"parent": "boat0001"})));
    live.session("home0001", over(json!({"bot": "scout"})));
    prs(&live, &[pr(7, "me"), pr(8, "someone")]);
    live
}

fn step(about: u64, title: &str) -> Value {
    json!({"about": about, "title": title, "why": "It waits for you", "ask": format!("Help me: {title}")})
}

fn titles(look: &Value) -> Vec<&str> {
    let all = look["suggestions"].as_array().unwrap().iter();
    all.map(|each| each["title"].as_str().unwrap()).collect()
}

#[test]
fn a_look_suggests_from_what_waits_and_its_agent_has_no_tool() {
    let live = cove();
    let steps = [
        step(1, "Check the gauge"),
        step(2, "Read it"),
        step(3, "Review 7"),
        step(4, "None"),
    ];
    answers(&live, &json!({"steps": steps}));
    set(&live, &["permissionMode", "trust"]);
    let files = || {
        let boat = record(&live, "boat0001");
        let note = live.read("vault/bots/scout.md");
        (note, boat["unread"].clone(), boat["lastState"].clone())
    };
    let before = files();
    let look = done(&live, &["look", "now", "scout"]);
    assert_eq!(look["last"]["outcome"], "found", "{look}");
    assert_eq!(titles(&look), ["Review 7", "Read it", "Check the gauge"]);
    let links = ["url", "session"]
        .map(|key| look["suggestions"][usize::from(key == "session")][key].clone());
    assert_eq!(
        links,
        ["https://github.com/acme/lantern-cove/pull/7", "boat0001"]
    );

    // Whatever the bot's mode, the run has no tool and no rule that allows one.
    let argv = live.read("argv");
    assert!(
        argv.contains("--tools\n\n--permission-mode\ndefault"),
        "{argv}"
    );
    assert!(!argv.contains("--allowedTools"), "{argv}");
    let asked = live.read("asked");
    assert!(asked.contains("```what-waits\n{\"n\":1"), "{asked}");
    assert!(asked.contains("Watch the tide tables."), "{asked}");
    for other in ["Tide change 8", "boat0002", "home0001"] {
        assert!(!asked.contains(other), "{asked}");
    }
    // Nothing was changed, and GitHub was only read.
    assert_eq!(files(), before);
    assert!(!live.read("gh-asked").contains("mutation"));
    let run = live.read("ran").trim().to_owned();
    assert_eq!(record(&live, &run)["bot"], "scout");
    assert_eq!(done(&live, &["show", "scout"])["home"], Value::Null);
}

#[test]
fn nothing_is_suggested_twice_and_what_no_longer_waits_goes() {
    let live = cove();
    answers(
        &live,
        &json!({"steps": [step(3, "Review 7"), step(2, "Read it")]}),
    );
    let look = done(&live, &["look", "now", "scout"]);
    let id = |n: usize| look["suggestions"][n]["id"].as_str().unwrap().to_owned();
    let (read, review) = (id(0), id(1));
    let started = done(&live, &["look", "start", "scout", &read]);
    assert_eq!(started["ask"], "Help me: Read it");
    done(&live, &["look", "dismiss", "scout", &review]);
    assert_eq!(
        refused(&live, &["bots", "look", "start", "scout", &review], &[]).0,
        "not_found"
    );

    // Only the item is left to suggest, and with it settled nothing runs.
    answers(&live, &json!({"steps": [step(1, "Check the gauge")]}));
    let look = done(&live, &["look", "now", "scout"]);
    assert_eq!(titles(&look), ["Check the gauge"]);
    let asked = live.read("asked");
    assert!(
        !asked.contains("Tide change 7") && !asked.contains("Count the boats"),
        "{asked}"
    );
    let look = done(&live, &["look", "now", "scout"]);
    assert_eq!(look["last"]["outcome"], "nothing");
    assert_eq!(live.read("ran").lines().count(), 2);

    // Closed, it waits no more.
    done(&live, &["items", "close", "1"]);
    assert_eq!(titles(&done(&live, &["look", "now", "scout"])), [""; 0]);
}

#[test]
fn a_look_waits_while_five_suggestions_do_and_says_what_it_could_not_read() {
    let live = cove();
    let many: Vec<Value> = (10..18).map(|n| pr(n, "me")).collect();
    prs(&live, &many);
    let steps: Vec<Value> = (1..9).map(|n| step(n, &format!("Step {n}"))).collect();
    answers(&live, &json!({"steps": steps}));
    assert_eq!(titles(&done(&live, &["look", "now", "scout"])).len(), 5);
    live.write("list.json", "not json");
    let look = done(&live, &["look", "now", "scout"]);
    assert_eq!(look["last"]["reason"], "full");
    let unread = look["last"]["unread"][0].as_str().unwrap();
    assert!(unread.starts_with("pull requests: "), "{unread}");
    // What could not be read is not taken for gone.
    assert_eq!(titles(&look).len(), 5);
    assert_eq!(live.read("ran").lines().count(), 1);
}

#[test]
fn what_waits_again_is_suggested_again_and_what_was_not_read_is_kept() {
    let live = cove();
    answers(&live, &json!({"steps": [step(3, "Review 7")]}));
    done(&live, &["look", "now", "scout"]);
    // Signed out, nothing is known of the pull request.
    live.tool("gh", "exit 1");
    answers(&live, &json!({"steps": []}));
    let look = done(&live, &["look", "now", "scout"]);
    assert_eq!(titles(&look), ["Review 7"], "{look}");
    let unread = look["last"]["unread"][0].as_str().unwrap();
    assert!(
        unread.starts_with("pull requests: lantern-cove"),
        "{unread}"
    );
    live.tool("gh", GH);
    prs(&live, &[]);
    assert_eq!(titles(&done(&live, &["look", "now", "scout"])), [""; 0]);
    prs(&live, &[pr(7, "me")]);
    answers(&live, &json!({"steps": [step(3, "Review 7 again")]}));
    let look = done(&live, &["look", "now", "scout"]);
    assert_eq!(titles(&look), ["Review 7 again"], "{look}");
}

#[test]
fn more_than_one_look_shows_are_reached_once_the_first_are_settled() {
    let live = cove();
    let many: Vec<Value> = (10..40).map(|n| pr(n, "me")).collect();
    prs(&live, &many);
    answers(&live, &json!({"steps": [step(3, "The first")]}));
    let look = done(&live, &["look", "now", "scout"]);
    let shown = || live.read("asked").matches("Tide change").count();
    let first = live.read("asked");
    assert_eq!(shown(), 25);
    let id = look["suggestions"][0]["id"].as_str().unwrap();
    done(&live, &["look", "dismiss", "scout", id]);
    done(&live, &["look", "now", "scout"]);
    assert_eq!(shown(), 25);
    assert_ne!(live.read("asked"), first);
}

#[test]
fn a_look_that_cannot_start_says_so_and_holds_up_no_other_bot() {
    let live = cove();
    let create = [
        "create",
        "kelp",
        "--project",
        "lantern-cove",
        "--purpose",
        "Boats",
    ];
    done(&live, &create);
    for bot in ["scout", "kelp"] {
        done(&live, &["look", "schedule", bot, "4h", "--weekdays", "off"]);
    }
    scheduled(&live);
    let log = live.read(LOOK);
    let old = log
        .lines()
        .map(|line| match line.trim_start().starts_with("since:") {
            true => "  since: 2026-01-01T10:00:00.000Z",
            false => line,
        });
    live.write(LOOK, &old.collect::<Vec<_>>().join("\n"));
    live.write("vault/bots/scout.md", "---\nname: [\n---\n");
    answers(&live, &json!({"steps": [step(1, "Count the boats")]}));
    tick(&live);
    tick(&live);
    assert_eq!(live.read("ran").lines().count(), 1);
    let kelp = done(&live, &["look", "kelp"]);
    assert_eq!(kelp["last"]["outcome"], "found", "{kelp}");
    assert!(
        live.read(LOOK).contains("outcome: failed"),
        "{}",
        live.read(LOOK)
    );
}

#[test]
fn a_bot_with_several_projects_looks_at_each_of_them_alone() {
    let live = cove();
    let ended = common::now();
    for (id, project) in [("wren0001", "my-app"), ("wren0002", "lark-nest")] {
        let fields = json!({"name": format!("In {project}"), "project": project,
            "endedAt": ended, "unread": true});
        live.session(id, fields);
    }
    set(&live, &["otherProjects", "my-app", "onlyProjects", "true"]);
    answers(&live, &json!({"steps": []}));
    done(&live, &["look", "now", "scout"]);
    let asked = live.read("asked");
    assert!(
        asked.contains("In my-app") && asked.contains("Tide change 7"),
        "{asked}"
    );
    assert!(!asked.contains("In lark-nest"), "{asked}");
}

#[test]
fn what_an_app_that_is_off_holds_is_kept_from_a_look() {
    let live = cove();
    let remote = json!({"mcpServers": {"github": {"command": "true"}}});
    live.write(".claude.json", &remote.to_string());
    answers(&live, &json!({"steps": [step(3, "Review 7")]}));
    done(&live, &["look", "now", "scout"]);
    assert!(live.read("asked").contains("Tide change 7"));
    done(&live, &["apps", "scout", "--off", "github"]);
    prs(&live, &[pr(7, "me"), pr(9, "me")]);
    answers(&live, &json!({"steps": []}));
    let look = done(&live, &["look", "now", "scout"]);
    let asked = live.read("asked");
    assert!(
        asked.contains("Count the boats") && !asked.contains("Tide change"),
        "{asked}"
    );
    // What it had suggested of it goes too.
    assert_eq!(titles(&look), [""; 0]);
}

#[test]
fn a_bot_with_no_project_reads_the_persons_tickets_too() {
    let live = Live::new();
    live.tool("claude", HEADLESS);
    done(
        &live,
        &["create", "kelp", "--purpose", "Look after my week"],
    );
    let trackers = Trackers::start(&live, None);
    answers(&live, &json!({"steps": [step(1, "Start HBR-1")]}));
    let look = trackers.json(&live, &["bots", "look", "now", "kelp"]);
    assert_eq!(titles(&look), ["Start HBR-1"], "{look}");
    assert_eq!(
        look["suggestions"][0]["url"],
        "https://tide.example.com/browse/HBR-1"
    );
    // With its app off none of its tickets is given.
    let apps = json!({"mcpServers": {"atlassian": {"command": "true"}}});
    live.write(".claude.json", &apps.to_string());
    done(
        &live,
        &["create", "fern", "--purpose", "Look after my week"],
    );
    done(&live, &["apps", "fern", "--off", "atlassian"]);
    answers(&live, &json!({"steps": []}));
    std::fs::remove_file(live.home.join("asked")).unwrap();
    trackers.json(&live, &["bots", "look", "now", "fern"]);
    let asked = live.read("asked");
    assert!(
        asked.contains("\"ticket\"") && !asked.contains("HBR-"),
        "{asked}"
    );
    // With its tracker disconnected it may still wait.
    trackers.disconnect(&live, "atlassian");
    answers(&live, &json!({"steps": []}));
    let look = trackers.json(&live, &["bots", "look", "now", "kelp"]);
    assert_eq!(titles(&look), ["Start HBR-1"], "{look}");
}

#[test]
fn looking_around_is_off_until_it_is_turned_on_and_runs_when_due() {
    let live = cove();
    answers(&live, &json!({"steps": [step(3, "Review 7")]}));
    scheduled(&live);
    tick(&live);
    assert!(!live.home.join("ran").exists());
    let look = done(&live, &["look", "scout"]);
    assert_eq!(
        (&look["every"], &look["weekdays"], &look["next"]),
        (&json!("off"), &json!(true), &Value::Null)
    );

    let args = [
        "look",
        "schedule",
        "scout",
        "4h",
        "--weekdays",
        "off",
        "--focus",
        "reviews first",
    ];
    let look = done(&live, &args);
    assert!(
        look["next"].is_string() && look["weeklyCost"].is_null(),
        "{look}"
    );
    tick(&live);
    assert!(
        !live.home.join("ran").exists(),
        "its first time has not come"
    );
    due(&live);
    tick(&live);
    tick(&live);
    assert_eq!(live.read("ran").lines().count(), 1);
    assert!(live.read("asked").contains("look for: reviews first"));

    // 4 looks a day, each as the last one.
    let run = live.read("ran").trim().to_owned();
    // `now` has whole seconds, and the usage of a run comes after its start.
    std::thread::sleep(std::time::Duration::from_secs(1));
    used(&live, &[row(&run, &common::now(), SONNET)]);
    let week = done(&live, &["look", "scout"])["weeklyCost"].clone();
    assert_eq!(week["wakes"], 28, "{week}");
    assert!(week["estimatedCostUsd"].as_f64() > Some(0.0), "{week}");

    done(&live, &["look", "schedule", "scout", "off"]);
    due(&live);
    tick(&live);
    assert_eq!(live.read("ran").lines().count(), 1);
}

/// The last turn of every look long ago.
fn due(live: &Live) {
    let log = live.read(LOOK);
    let at = log
        .lines()
        .find(|l| l.trim_start().starts_with("since:"))
        .unwrap();
    live.write(LOOK, &log.replace(at, "  since: 2026-01-01T10:00:00.000Z"));
}

#[test]
fn a_paused_bot_and_one_past_its_budget_do_not_look() {
    let live = cove();
    let reason = || done(&live, &["look", "now", "scout"])["last"]["reason"].clone();
    done(&live, &["pause", "scout"]);
    assert_eq!(reason(), "paused");
    done(&live, &["resume", "scout"]);
    set(&live, &["budgetUsdPerWeek", "1"]);
    used(&live, &[row("home0001", &common::now(), SONNET)]);
    assert_eq!(reason(), "budget");
    assert!(!live.home.join("ran").exists());
}

#[test]
fn a_bot_cannot_have_itself_look_around() {
    let live = cove();
    live.session("home0002", json!({"bot": "scout"}));
    let own = inside("home0002");
    mesa(&live, &["bots", "look", "scout"], &own);
    for args in [
        &["bots", "look", "now", "scout"][..],
        &["bots", "look", "schedule", "scout", "4h"],
        &["bots", "look", "dismiss", "scout", "s1"],
    ] {
        assert!(refused(&live, args, &own).1.contains("is the person's"));
    }
    assert_eq!(
        refused(&live, &["bots", "look", "schedule", "scout", "1h"], &[]).0,
        "usage"
    );
}
