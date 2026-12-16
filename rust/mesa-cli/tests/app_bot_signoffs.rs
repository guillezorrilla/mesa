//! The app cases of sign-off (ADR-0039): a lead's verdict on the pull requests of other bots.
#![cfg(debug_assertions)]

mod common;

use common::bots::{done, inside, once, refused, set, with_claude};
use common::{Live, case};
use serde_json::{Value, json};

#[test]
fn bots_signoff_record_help() {
    case(
        "bots-signoff-record-help",
        &["bots", "signoff", "record", "--help"],
        0,
    );
}

/// A gh that knows PR #12 and keeps each comment it is asked to post.
const GH: &str = r#"case "$1 $2" in
  '--version '|'auth status') exit 0 ;;
  'pr comment') printf '%s\n' "$@" >> "$HOME/comments"; echo 'https://github.com/acme/lantern-cove/pull/12#issuecomment-1'; exit 0 ;;
esac
case "$*" in
  *pulls/12/files*) cat "$HOME/moved" 2>/dev/null; exit 0 ;;
  *autoMergeRequest*) cat "$HOME/show.json"; exit 0 ;;
  *'pullRequests(states: OPEN'*) cat "$HOME/list.json"; exit 0 ;;
esac
echo 'fake gh: refused' >&2; exit 97
"#;
const URL: &str = "https://github.com/acme/lantern-cove/pull/12";

/// PR #12 on `branch` as GitHub has it, with the checks in `state` at commit `head`, changing `path`.
fn pr(live: &Live, branch: &str, state: &str, head: &str, path: &str) {
    let checks = json!({"state": state, "contexts": {"nodes": [{"__typename": "StatusContext",
        "context": "ci", "state": state, "targetUrl": "https://ci.example/1"}]}});
    let pr = json!({
        "number": 12, "title": "Tide alarms", "url": URL, "headRefName": branch, "headRefOid": head,
        "updatedAt": "2026-01-02T09:00:00Z", "state": "OPEN", "author": {"login": "rosa"},
        "reviewRequests": {"nodes": []}, "reviews": {"nodes": []}, "comments": {"nodes": []},
        "commits": {"nodes": []}, "reviewThreads": {"nodes": []}, "body": "Closes #3",
        "baseRefName": "main", "additions": 40, "deletions": 2, "autoMergeRequest": null,
        "files": {"nodes": [{"path": path, "additions": 40, "deletions": 2}]},
        "head": {"nodes": [{"commit": {"statusCheckRollup": checks}}]}, "pending": {"nodes": []},
    });
    let one = json!({"data": {"viewer": {"login": "me"}, "repository": {"pullRequest": pr}}});
    let all = json!({"data": {"viewer": {"login": "me"}, "repository": {"pullRequests": {"nodes": [pr]}}}});
    live.write("show.json", &one.to_string());
    live.write("list.json", &all.to_string());
}

/// `scout`, whose worker `work0001` wrote PR #12 on sonnet, and the lead `lead` it waits for.
fn led() -> Live {
    let live = with_claude();
    let project = live.home.join("code/lantern-cove");
    let remote = "https://github.com/acme/lantern-cove.git";
    live.git(&project, &["remote", "add", "origin", remote]);
    live.tool("gh", GH);
    let lead = [
        "create",
        "lead",
        "--template",
        "eng-lead",
        "--project",
        "lantern-cove",
    ];
    done(&live, &lead);
    set(&live, &["signoff", "Lead"]);
    live.session(
        "home0001",
        json!({"bot": "scout", "permissionMode": "trust"}),
    );
    let tree = live.home.join("trees/tide");
    live.session(
        "work0001",
        json!({"parent": "home0001", "model": "sonnet", "permissionMode": "trust", "startedAt": "2026-01-01T11:00:00.000Z",
            "worktree": {"path": tree, "branch": "feat/tide", "base": "main"}}),
    );
    pr(&live, "feat/tide", "SUCCESS", "a1", "src/tide.rs");
    live
}

fn report(live: &Live) -> (Option<i32>, String) {
    let args = ["report", "done", &format!("Tide alarms ring: {URL}")];
    let (status, out, err) = live.run(&args, "", &inside("work0001"));
    (status, format!("{out}{err}"))
}

fn ledger(live: &Live) -> Value {
    serde_json::from_str(&live.read(".mesa/default/reports.json")).unwrap()
}

fn lead_home(live: &Live) -> String {
    let home = done(live, &["show", "lead"])["home"].clone();
    home.as_str().unwrap().to_owned()
}

fn record(live: &Live, home: &str, verdict: &str) -> Value {
    let args = [
        "bots",
        "signoff",
        "record",
        "12",
        verdict,
        "--head",
        "a1",
        "--reason",
        "Meets the issue, says @rosa",
        "--json",
    ];
    live.json(&args, &inside(home))["data"].clone()
}

#[test]
fn a_bot_waits_for_a_lead_and_no_other() {
    let live = led();
    assert_eq!(done(&live, &["show", "scout"])["signoff"], "lead");
    for (bot, lead, why) in [
        ("lead", "lead", "its own work"),
        ("lead", "scout", "is no lead"),
        ("scout", "nobody", "no bot nobody"),
    ] {
        let args = ["bots", "set", bot, "signoff", lead];
        let (_, message) = refused(&live, &args, &[]);
        assert!(message.contains(why), "{message}");
    }
    let (_, message) = refused(&live, &["bots", "remove", "lead"], &[]);
    assert!(message.contains("scout"), "{message}");
    done(&live, &["set", "lead", "name", "chief"]);
    assert_eq!(done(&live, &["show", "scout"])["signoff"], "chief");
}

#[test]
fn a_done_report_waits_for_the_verdict_and_goes_with_it() {
    let live = led();
    let (status, said) = report(&live);
    assert_eq!(status, Some(0), "{said}");
    assert!(said.contains("lead signs off PR #12"), "{said}");
    // Nobody hears of it yet, and its turn's end is no news either.
    let kept = ledger(&live);
    assert_eq!(kept["pending"], json!([]));
    assert_eq!(kept["explicit"]["work0001"]["kind"], "blocked");
    let home = lead_home(&live);
    let asked = once(&live, &format!("typed-{home}"), "signoff check 12");
    assert!(asked.contains("scout's session work0001"), "{asked}");
    let waits = done(&live, &["signoffs"]);
    assert_eq!(
        (&waits[0]["state"], &waits[0]["lead"]),
        (&json!("waiting"), &json!("lead"))
    );

    let args = ["bots", "signoff", "check", "12", "--json"];
    let case = live.json(&args, &inside(&home))["data"].clone();
    assert_eq!(
        (&case["ready"], &case["forced"]),
        (&json!(true), &json!([]))
    );
    assert_eq!(
        case["author"],
        json!({"session": "work0001", "bot": "scout", "agent": "claude", "model": "sonnet"})
    );
    assert_eq!(case["reviewer"]["model"], "opus");
    assert!(
        case["do"]
            .as_str()
            .unwrap()
            .contains("mesa prs diff lantern-cove 12")
    );

    let said = record(&live, &home, "signed-off");
    assert_eq!(said["state"], "signed-off", "{said}");
    let kept = ledger(&live);
    let news = &kept["pending"][0];
    assert_eq!(
        (&news["kind"], &news["parent"]),
        (&json!("done"), &json!("home0001"))
    );
    let message = news["message"].as_str().unwrap();
    assert!(
        message.contains("Tide alarms ring") && message.contains("PR #12 signed off by lead"),
        "{message}"
    );
    let comment = live.read("comments");
    assert!(comment.contains("**Signed off**, says lead"), "{comment}");
    assert!(comment.contains("Reviewed by Claude Code (opus); written by Claude Code (sonnet)."));
    assert!(!comment.contains("@rosa"), "{comment}");
    let inbox = live.json(&["notifications", "--json"], &[])["data"].to_string();
    assert!(
        inbox.contains("PR #12 is signed off: Tide alarms"),
        "{inbox}"
    );

    // One verdict a commit: the rule that fires after it has nothing to do.
    let case = live.json(&args, &inside(&home))["data"].clone();
    assert!(
        case["do"].as_str().unwrap().contains("verdict already"),
        "{case}"
    );
    let again = [
        "bots", "signoff", "record", "12", "changes", "--reason", "x",
    ];
    assert_eq!(refused(&live, &again, &inside(&home)).0, "usage");
    assert_eq!(report(&live).0, Some(0));
    assert_eq!(live.read("comments"), comment);
}

#[test]
fn checks_come_before_the_review() {
    let live = led();
    for (state, why) in [
        ("FAILURE", "its checks fail: ci"),
        ("PENDING", "have not finished: ci"),
    ] {
        pr(&live, "feat/tide", state, "a1", "src/tide.rs");
        let (status, said) = report(&live);
        assert_ne!(status, Some(0));
        assert!(said.contains("not ready") && said.contains(why), "{said}");
    }
    assert_eq!(done(&live, &["signoffs"]), json!([]));
    assert_eq!(done(&live, &["show", "lead"])["home"], Value::Null);
    live.session(
        "lead0001",
        json!({"bot": "lead", "model": "opus", "permissionMode": "trust"}),
    );
    let args = ["bots", "signoff", "check", "12", "--json"];
    let case = live.json(&args, &inside("lead0001"))["data"].clone();
    assert_eq!(case["ready"], false);
    assert!(
        case["do"].as_str().unwrap().contains("review nothing"),
        "{case}"
    );
    let wrong = [
        "bots",
        "signoff",
        "record",
        "12",
        "signed-off",
        "--reason",
        "x",
    ];
    let (_, message) = refused(&live, &wrong, &inside("lead0001"));
    assert!(message.contains("not ready"), "{message}");
}

#[test]
fn some_changes_are_a_persons_whatever_the_review_says() {
    let live = led();
    let human = [
        "projects",
        "set",
        "lantern-cove",
        "signoff.human",
        "[billing]",
    ];
    live.json(&[&human[..], &["--json"]].concat(), &[]);
    assert_eq!(refused(&live, &human, &inside("work0001")).0, "usage");
    live.session(
        "lead0001",
        json!({"bot": "lead", "model": "opus", "permissionMode": "trust"}),
    );
    pr(&live, "feat/tide", "SUCCESS", "a1", "billing/rates.rs");
    let said = record(&live, "lead0001", "signed-off");
    assert_eq!(said["state"], "needs-you");
    assert!(
        said["forced"][0]
            .as_str()
            .unwrap()
            .contains("billing/rates.rs")
    );
    // A file moved out of a kept folder is a change to it too.
    pr(&live, "feat/tide", "SUCCESS", "a1", "src/rates.rs");
    live.write("moved", "billing/rates.rs\n");
    let check = ["bots", "signoff", "check", "12", "--json"];
    let case = live.json(&check, &inside("lead0001"))["data"].clone();
    assert!(case["forced"].to_string().contains("billing/rates.rs"));
    assert!(live.read("comments").contains("**Needs a person**"));
    let inbox = live.json(&["notifications", "--json"], &[])["data"].to_string();
    assert!(inbox.contains("PR #12 needs you"), "{inbox}");
}

#[test]
fn a_review_runs_on_another_model_than_the_author() {
    let live = led();
    live.session(
        "lead0001",
        json!({"bot": "lead", "model": "claude-sonnet-5-5", "permissionMode": "trust"}),
    );
    live.session(
        "read0001",
        json!({"parent": "lead0001", "model": "opus", "permissionMode": "trust"}),
    );
    let args = [
        "bots",
        "signoff",
        "record",
        "12",
        "signed-off",
        "--head",
        "a1",
        "--reason",
        "Good",
    ];
    let (_, message) = refused(&live, &args, &inside("lead0001"));
    assert!(message.contains("--by"), "{message}");
    let (_, message) = refused(
        &live,
        &[&args[..], &["--by", "work0001"]].concat(),
        &inside("lead0001"),
    );
    assert!(message.contains("no session of yours"), "{message}");
    let said = live.json(
        &[&args[..], &["--by", "read0001", "--json"]].concat(),
        &inside("lead0001"),
    );
    assert_eq!(said["data"]["reviewer"]["session"], "read0001");
    // Only a lead signs off, and it has no other power over a pull request.
    assert_eq!(refused(&live, &args, &inside("work0001")).0, "usage");
    for never in [
        &["prs", "merge", "lantern-cove", "12"][..],
        &["git", "push", "lantern-cove"],
    ] {
        let (_, message) = refused(&live, never, &inside("lead0001"));
        assert!(message.contains("never merges"), "{message}");
    }
}

#[test]
fn changes_that_reach_nobody_go_to_the_parent() {
    let live = led();
    report(&live);
    let home = lead_home(&live);
    // work0001 has no window, so nothing can be typed into it.
    let said = record(&live, &home, "changes");
    assert!(
        said["warning"].as_str().unwrap().contains("parent"),
        "{said}"
    );
    let news = ledger(&live)["pending"][0].clone();
    assert_eq!(news["kind"], "failed");
    let message = news["message"].as_str().unwrap();
    assert!(message.contains("asked for changes"), "{message}");
    // Reported again on the same commit, it has still to push them.
    let (status, said) = report(&live);
    assert_ne!(status, Some(0));
    assert!(said.contains("Push them"), "{said}");
}

#[test]
fn a_lead_that_cannot_be_asked_leaves_it_to_the_person() {
    let live = led();
    done(&live, &["pause", "lead"]);
    assert_eq!(report(&live).0, Some(0));
    let news = ledger(&live)["pending"][0].clone();
    assert!(
        news["message"].as_str().unwrap().contains("lead is paused"),
        "{news}"
    );
    assert_eq!(done(&live, &["signoffs"])[0]["state"], "needs-you");
}

#[test]
fn a_bot_without_its_lead_gets_its_reports_back() {
    let live = led();
    report(&live);
    set(&live, &["signoff", ""]);
    let news = ledger(&live)["pending"][0].clone();
    assert!(
        news["message"]
            .as_str()
            .unwrap()
            .contains("no longer has a lead"),
        "{news}"
    );
    // And the next one goes straight to its parent.
    assert!(report(&live).1.contains("reported done"));
}

#[test]
fn a_verdict_is_on_the_commit_that_was_reviewed() {
    let live = led();
    report(&live);
    let home = lead_home(&live);
    let check = ["bots", "signoff", "check", "12", "--json"];
    let case = live.json(&check, &inside(&home))["data"].clone();
    assert!(case["do"].as_str().unwrap().contains("--head a1"), "{case}");
    pr(&live, "feat/tide", "SUCCESS", "b2", "src/tide.rs");
    for head in [&["--head", "a1"][..], &[]] {
        let args = [
            "bots",
            "signoff",
            "record",
            "12",
            "signed-off",
            "--reason",
            "x",
        ];
        let (_, message) = refused(&live, &[&args[..], head].concat(), &inside(&home));
        assert!(message.contains("at commit b2 now"), "{message}");
    }
    assert_eq!(done(&live, &["signoffs"])[0]["state"], "waiting");
}

#[test]
fn a_report_on_a_merged_pull_request_goes_to_the_parent() {
    let live = led();
    let show = live.read("show.json").replace("OPEN", "MERGED");
    live.write("show.json", &show);
    let (status, said) = report(&live);
    assert_eq!(status, Some(0), "{said}");
    let news = ledger(&live)["pending"][0].clone();
    assert_eq!(news["kind"], "done");
    let message = news["message"].as_str().unwrap();
    assert!(message.contains("not signed off by lead: it is merged"));
}

#[test]
fn a_second_session_on_a_pull_request_loses_no_report() {
    let live = led();
    report(&live);
    let tree = live.home.join("trees/tide");
    live.session(
        "work0002",
        json!({"parent": "home0001", "model": "sonnet", "permissionMode": "trust",
            "worktree": {"path": tree, "branch": "feat/tide", "base": "main"}}),
    );
    let args = ["report", "done", "The alarms ring louder"];
    let (status, out, err) = live.run(&args, "", &inside("work0002"));
    assert_eq!(status, Some(0), "{out}{err}");
    let news = ledger(&live)["pending"].clone();
    assert_eq!(news.as_array().unwrap().len(), 1, "{news}");
    assert_eq!(news[0]["child"], "work0001");
    let waits = done(&live, &["signoffs"]);
    assert_eq!(
        (&waits[0]["state"], &waits[0]["author"]["session"]),
        (&json!("waiting"), &json!("work0002"))
    );
}

#[test]
fn a_renamed_bot_keeps_its_waiting_reports() {
    let live = led();
    report(&live);
    set(&live, &["name", "ranger"]);
    assert_eq!(done(&live, &["signoffs"])[0]["author"]["bot"], "ranger");
    done(&live, &["set", "ranger", "signoff", ""]);
    let news = ledger(&live)["pending"][0].clone();
    assert!(news["message"].to_string().contains("no longer has a lead"));
}

/// A lead's claude is told what it may never run.
#[test]
fn a_leads_claude_refuses_to_push_or_merge() {
    let live = led();
    report(&live);
    let argv = common::bots::argv(&live, &lead_home(&live));
    for rule in [
        "Bash(git push:*)",
        "Bash(gh pr merge:*)",
        "Bash(gh pr review:*)",
    ] {
        assert!(argv.contains(rule), "{argv}");
    }
}
