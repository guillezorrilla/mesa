//! The app cases of which sessions are behind a pull request on GitHub, in the list and in one in
//! full; app_pr_list.rs has the same on Bitbucket.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::prs::{HEAD, on_github};
use serde_json::{Value, json};

const HOME: &str = "ho000001";
const REVIEW: &str = "rev00001";

/// What `mesa prs` and `mesa prs show` both say is behind #12.
fn behind(live: &Live) -> Value {
    let listed = live.json(&["prs", "--json"], &[])["data"]["prs"][0]["sessions"].clone();
    let show = ["prs", "show", "lantern-cove", "12", "--json"];
    assert_eq!(live.json(&show, &[])["data"]["sessions"], listed);
    listed
}

fn review(round: u32) -> Value {
    json!({"pr": 12, "round": round, "mode": "drafts", "head": HEAD})
}

/// `on_github` with a finding on #12 that the bot scout left from its Home chat.
fn found_by_a_bot() -> Live {
    let live = on_github();
    live.session(HOME, json!({"bot": "scout", "agentName": "Tide watch"}));
    let c2 = json!({"id": "c2", "path": "src/tide.rs", "line": 9, "body": "Round once"});
    let thread = json!({"thread": {"comments": {"nodes": [c2]}}});
    let made = json!({"data": {"addPullRequestReviewThread": thread}});
    live.write("gh/inline.json", &made.to_string());
    let draft = ["prs", "draft", "lantern-cove", "12", "--text=Round once"];
    let at = ["--path=src/tide.rs", "--line=9", "--score=8", "--json"];
    live.json(&[&draft[..], &at].concat(), &[("MESA_SESSION_ID", HOME)]);
    live
}

#[test]
fn a_bot_that_left_findings_from_its_home_is_named_also_once_that_is_gone() {
    let live = found_by_a_bot();
    let home = json!({"id": HOME, "name": "Tide watch", "agent": "claude", "bot": "scout", "as": "findings"});
    assert_eq!(behind(&live), json!([home]));
    let (_, out, _) = live.run(&["prs"], "", &[]);
    assert!(out.contains("session scout (findings)"), "{out}");
    let (_, out, _) = live.run(&["prs", "show", "lantern-cove", "12"], "", &[]);
    assert!(out.contains("Session: scout (findings)"), "{out}");

    let record = format!(".mesa/default/sessions/{HOME}.json");
    std::fs::remove_file(live.home.join(record)).unwrap();
    let mut gone = home;
    gone["gone"] = json!(true);
    assert_eq!(behind(&live), json!([gone]));
}

/// The newest round first, before who only left findings, and a bot's worker by its bot.
#[test]
fn a_review_comes_first_and_a_bots_worker_has_its_bot() {
    let live = found_by_a_bot();
    live.session("rev00000", json!({"review": review(1), "endedAt": "2026-01-01T11:00:00.000Z",
        "lastState": {"state": "stopped", "confidence": 1, "at": "2026-01-01T11:00:00.000Z", "source": "mesa"}}));
    live.session(REVIEW, json!({"review": review(2), "parent": HOME}));
    let all = behind(&live);
    assert_eq!(
        all[0],
        json!({"id": REVIEW, "name": "Review #12", "agent": "claude", "bot": "scout", "as": "review"})
    );
    assert_eq!(
        all[1],
        json!({"id": "rev00000", "name": "Review #12", "agent": "claude", "as": "review", "ended": "stopped"})
    );
    assert_eq!(all[2]["id"], HOME);

    // What was kept says what is so now, and asks nobody.
    live.json(&["prs", "--done", "--json"], &[]);
    live.write("gh-asked", "");
    std::fs::remove_file(live.home.join(".mesa/default/sessions/rev00000.json")).unwrap();
    let kept = live.json(&["prs", "--kept", "--json"], &[])["data"]["prs"][0]["sessions"].clone();
    assert_eq!(kept.as_array().unwrap().len(), 2, "{kept}");
    let show = ["prs", "show", "lantern-cove", "12", "--kept", "--json"];
    assert_eq!(live.json(&show, &[])["data"]["sessions"], kept);
    assert_eq!(live.read("gh-asked"), "");
}

#[test]
fn one_of_mine_has_the_newest_session_on_its_branch() {
    let live = on_github();
    for name in ["gh/list.json", "gh/show.json"] {
        let mine = live
            .read(name)
            .replace(r#""login":"rosa""#, r#""login":"me""#);
        live.write(name, &mine);
    }
    assert_eq!(behind(&live), Value::Null);
    let tide = json!({"path": "/wt/tide", "branch": "feat/tide"});
    live.session("aaaa0001", json!({"name": "Tide alarms", "worktree": tide}));
    let later = json!({"name": "Fix the bell", "gitBranch": "feat/tide", "startedAt": "2026-01-02T10:00:00.000Z"});
    live.session("aaaa0002", later);
    live.session(
        "aaaa0003",
        json!({"project": "my-app", "gitBranch": "feat/tide"}),
    );
    let all = behind(&live);
    assert_eq!(all.as_array().unwrap().len(), 2, "{all}");
    assert_eq!(
        all[0],
        json!({"id": "aaaa0002", "name": "Fix the bell", "agent": "claude", "as": "branch"})
    );
    assert_eq!(all[1]["id"], "aaaa0001");
}
