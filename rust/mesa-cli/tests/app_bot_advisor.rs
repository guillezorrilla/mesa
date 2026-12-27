//! The app cases of the pull request check (ADR-0039): an advisor's verdict on the pull requests of other bots.

use crate::common;

use common::bots::{advisor_log, done, home_of, inside, once, refused, set, with_claude};
use common::{Live, case};
use serde_json::{Value, json};

#[test]
fn advisor_record_help() {
    case("advisor-record-help", &["advisor", "record", "--help"], 0);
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
        "commits": {"nodes": []}, "reviewThreads": {"nodes": []},
        "threads": {"pageInfo": {"hasNextPage": false}, "nodes": []}, "conversation": {"nodes": []}, "summaries": {"nodes": []}, "body": "Closes #3",
        "baseRefName": "main", "additions": 40, "deletions": 2, "autoMergeRequest": null,
        "files": {"nodes": [{"path": path, "additions": 40, "deletions": 2}]},
        "head": {"nodes": [{"commit": {"statusCheckRollup": checks}}]}, "pending": {"nodes": []},
    });
    let one = json!({"data": {"viewer": {"login": "me"}, "repository": {"pullRequest": pr}}});
    let all = json!({"data": {"viewer": {"login": "me"}, "repository": {"pullRequests": {"nodes": [pr]}}}});
    live.write("show.json", &one.to_string());
    live.write("list.json", &all.to_string());
}

/// `scout`, whose worker `work0001` wrote PR #12 on sonnet, and the advisor `advisor` it waits for.
fn advised() -> Live {
    let live = with_claude();
    let project = live.home.join("code/lantern-cove");
    let remote = "https://github.com/acme/lantern-cove.git";
    live.git(&project, &["remote", "add", "origin", remote]);
    live.tool("gh", GH);
    let advisor = [
        "create",
        "advisor",
        "--purpose",
        "Review completed pull requests",
        "--model",
        "opus",
        "--project",
        "lantern-cove",
    ];
    done(&live, &advisor);
    done(
        &live,
        &["set", "advisor", "advisorLines", "400", "advises", "this"],
    );
    set(&live, &["advisor", "Advisor"]);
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

fn record(live: &Live, home: &str, verdict: &str) -> Value {
    let args = [
        "advisor",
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
fn a_bot_waits_for_an_advisor_and_no_other() {
    let live = advised();
    assert_eq!(done(&live, &["show", "scout"])["advisor"], "advisor");
    for (bot, advisor, why) in [
        ("advisor", "advisor", "an advisor has none"),
        ("scout", "scout", "is no advisor"),
        ("scout", "nobody", "no bot nobody"),
    ] {
        let args = ["bots", "set", bot, "advisor", advisor];
        let (_, message) = refused(&live, &args, &[]);
        assert!(message.contains(why), "{message}");
    }
    let (_, message) = refused(&live, &["bots", "remove", "advisor"], &[]);
    assert!(message.contains("scout"), "{message}");
    done(&live, &["set", "advisor", "name", "chief"]);
    assert_eq!(done(&live, &["show", "scout"])["advisor"], "chief");
}

#[test]
fn a_done_report_waits_for_the_verdict_and_goes_with_it() {
    let live = advised();
    let (status, said) = report(&live);
    assert_eq!(status, Some(0), "{said}");
    assert!(said.contains("advisor signs off PR #12"), "{said}");
    // Nobody hears of it yet, and its turn's end is no news either.
    let kept = ledger(&live);
    assert_eq!(kept["pending"], json!([]));
    assert_eq!(kept["explicit"]["work0001"]["kind"], "blocked");
    let home = home_of(&live, "advisor");
    let asked = once(&live, &format!("typed-{home}"), "advisor check 12");
    assert!(asked.contains("scout's session work0001"), "{asked}");
    let waits = advisor_log(&live);
    assert_eq!(
        (&waits[0]["state"], &waits[0]["advisor"]),
        (&json!("waiting"), &json!("advisor"))
    );

    let args = ["advisor", "check", "12", "--json"];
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
        message.contains("Tide alarms ring") && message.contains("PR #12 signed off by advisor"),
        "{message}"
    );
    let comment = live.read("comments");
    assert!(
        comment.contains("**Signed off**, says advisor"),
        "{comment}"
    );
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
    let again = ["advisor", "record", "12", "changes", "--reason", "x"];
    assert_eq!(refused(&live, &again, &inside(&home)).0, "usage");
    assert_eq!(report(&live).0, Some(0));
    assert_eq!(live.read("comments"), comment);
}

#[test]
fn checks_come_before_the_review() {
    let live = advised();
    for (state, why) in [
        ("FAILURE", "its checks fail: ci"),
        ("PENDING", "have not finished: ci"),
    ] {
        pr(&live, "feat/tide", state, "a1", "src/tide.rs");
        let (status, said) = report(&live);
        assert_ne!(status, Some(0));
        assert!(said.contains("not ready") && said.contains(why), "{said}");
    }
    assert_eq!(advisor_log(&live), json!([]));
    assert_eq!(done(&live, &["show", "advisor"])["home"], Value::Null);
    live.session(
        "advi0001",
        json!({"bot": "advisor", "model": "opus", "permissionMode": "trust"}),
    );
    let args = ["advisor", "check", "12", "--json"];
    let case = live.json(&args, &inside("advi0001"))["data"].clone();
    assert_eq!(case["ready"], false);
    assert!(
        case["do"].as_str().unwrap().contains("review nothing"),
        "{case}"
    );
    let wrong = ["advisor", "record", "12", "signed-off", "--reason", "x"];
    let (_, message) = refused(&live, &wrong, &inside("advi0001"));
    assert!(message.contains("not ready"), "{message}");
}

#[test]
fn some_changes_are_a_persons_whatever_the_review_says() {
    let live = advised();
    let human = [
        "projects",
        "set",
        "lantern-cove",
        "advisor.human",
        "[billing]",
    ];
    live.json(&[&human[..], &["--json"]].concat(), &[]);
    assert_eq!(refused(&live, &human, &inside("work0001")).0, "usage");
    live.session(
        "advi0001",
        json!({"bot": "advisor", "model": "opus", "permissionMode": "trust"}),
    );
    pr(&live, "feat/tide", "SUCCESS", "a1", "billing/rates.rs");
    let said = record(&live, "advi0001", "signed-off");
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
    let check = ["advisor", "check", "12", "--json"];
    let case = live.json(&check, &inside("advi0001"))["data"].clone();
    assert!(case["forced"].to_string().contains("billing/rates.rs"));
    assert!(live.read("comments").contains("**Needs a person**"));
    let inbox = live.json(&["notifications", "--json"], &[])["data"].to_string();
    assert!(inbox.contains("PR #12 needs you"), "{inbox}");
}

#[test]
fn a_review_runs_on_another_model_than_the_author() {
    let live = advised();
    live.session(
        "advi0001",
        json!({"bot": "advisor", "model": "claude-sonnet-5-5", "permissionMode": "trust"}),
    );
    live.session(
        "read0001",
        json!({"parent": "advi0001", "model": "opus", "permissionMode": "trust"}),
    );
    let args = [
        "advisor",
        "record",
        "12",
        "signed-off",
        "--head",
        "a1",
        "--reason",
        "Good",
    ];
    let (_, message) = refused(&live, &args, &inside("advi0001"));
    assert!(message.contains("--by"), "{message}");
    let (_, message) = refused(
        &live,
        &[&args[..], &["--by", "work0001"]].concat(),
        &inside("advi0001"),
    );
    assert!(message.contains("no session of yours"), "{message}");
    let said = live.json(
        &[&args[..], &["--by", "read0001", "--json"]].concat(),
        &inside("advi0001"),
    );
    assert_eq!(said["data"]["reviewer"]["session"], "read0001");
    // Only an advisor signs off, and it has no other power over a pull request.
    assert_eq!(refused(&live, &args, &inside("work0001")).0, "usage");
    for never in [
        &["prs", "merge", "lantern-cove", "12"][..],
        &["git", "push", "lantern-cove"],
    ] {
        let (_, message) = refused(&live, never, &inside("advi0001"));
        assert!(message.contains("never merges"), "{message}");
    }
}

#[test]
fn changes_that_reach_nobody_go_to_the_parent() {
    let live = advised();
    report(&live);
    let home = home_of(&live, "advisor");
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
fn an_advisor_that_cannot_be_asked_leaves_it_to_the_person() {
    let live = advised();
    done(&live, &["pause", "advisor"]);
    assert_eq!(report(&live).0, Some(0));
    let news = ledger(&live)["pending"][0].clone();
    assert!(
        news["message"]
            .as_str()
            .unwrap()
            .contains("advisor is paused"),
        "{news}"
    );
    assert_eq!(advisor_log(&live)[0]["state"], "needs-you");
}

#[test]
fn a_bot_without_its_advisor_gets_its_reports_back() {
    let live = advised();
    report(&live);
    set(&live, &["advisor", ""]);
    let news = ledger(&live)["pending"][0].clone();
    assert!(
        news["message"]
            .as_str()
            .unwrap()
            .contains("no longer has an advisor"),
        "{news}"
    );
    // And the next one goes straight to its parent.
    assert!(report(&live).1.contains("reported done"));
}

#[test]
fn a_verdict_is_on_the_commit_that_was_reviewed() {
    let live = advised();
    report(&live);
    let home = home_of(&live, "advisor");
    let check = ["advisor", "check", "12", "--json"];
    let case = live.json(&check, &inside(&home))["data"].clone();
    assert!(case["do"].as_str().unwrap().contains("--head a1"), "{case}");
    pr(&live, "feat/tide", "SUCCESS", "b2", "src/tide.rs");
    for head in [&["--head", "a1"][..], &[]] {
        let args = ["advisor", "record", "12", "signed-off", "--reason", "x"];
        let (_, message) = refused(&live, &[&args[..], head].concat(), &inside(&home));
        assert!(message.contains("at commit b2 now"), "{message}");
    }
    assert_eq!(advisor_log(&live)[0]["state"], "waiting");
}

#[test]
fn a_report_on_a_merged_pull_request_goes_to_the_parent() {
    let live = advised();
    let show = live.read("show.json").replace("OPEN", "MERGED");
    live.write("show.json", &show);
    let (status, said) = report(&live);
    assert_eq!(status, Some(0), "{said}");
    let news = ledger(&live)["pending"][0].clone();
    assert_eq!(news["kind"], "done");
    let message = news["message"].as_str().unwrap();
    assert!(message.contains("not signed off by advisor: it is merged"));
}

#[test]
fn a_second_session_on_a_pull_request_loses_no_report() {
    let live = advised();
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
    let waits = advisor_log(&live);
    assert_eq!(
        (&waits[0]["state"], &waits[0]["author"]["session"]),
        (&json!("waiting"), &json!("work0002"))
    );
}

#[test]
fn a_renamed_bot_keeps_its_waiting_reports() {
    let live = advised();
    report(&live);
    set(&live, &["name", "ranger"]);
    assert_eq!(advisor_log(&live)[0]["author"]["bot"], "ranger");
    done(&live, &["set", "ranger", "advisor", ""]);
    let news = ledger(&live)["pending"][0].clone();
    assert!(
        news["message"]
            .to_string()
            .contains("no longer has an advisor")
    );
}

/// An advisor's claude is told what it may never run.
#[test]
fn an_advisors_claude_refuses_to_push_or_merge() {
    let live = advised();
    report(&live);
    let argv = common::bots::argv(&live, &home_of(&live, "advisor"));
    for rule in [
        "Bash(git push:*)",
        "Bash(gh pr merge:*)",
        "Bash(gh pr review:*)",
    ] {
        assert!(argv.contains(rule), "{argv}");
    }
}

/// The criteria app case uses this family's fake forge and real advisor route.
pub(super) fn held_evidence_survives_a_follow_up() {
    held_evidence("signed-off");
    held_evidence("changes");
}

fn held_evidence(verdict: &str) {
    let live = advised();
    let project = live.home.join("code/lantern-cove");
    let tree = live.home.join("trees/tide");
    live.git(
        &project,
        &["worktree", "add", "-b", "feat/tide", tree.to_str().unwrap()],
    );
    let head = common::machine_moves::git(&tree, &["rev-parse", "HEAD"]);
    let mut worker = common::bots::record(&live, "work0001");
    if verdict == "changes" {
        worker["tmux"] =
            json!({"socket":"mesa-default","session":"mesa","window":live.window("cat")});
    }
    worker["task"] = json!("t-tide");
    live.session("work0001", worker.clone());
    let task = json!({"id":"t-tide","graph":"bay","spec":"Tide alarm","deps":[],
        "createdAt":"2026-01-01T11:00:00.000Z","state":"running","worker":"work0001",
        "criteria":[{"text":"Alarm rings","kind":"test","required":true,"status":"unchecked"}]});
    let file = ".mesa/default/tasks.json";
    live.write(file, &json!({"tasks":[task],"gates":[]}).to_string());
    live.write(".config/git/ignore", "alarm.txt\n");
    std::fs::write(tree.join("alarm.txt"), "Rang at noon").unwrap();
    let result = json!([{"criterion":1,"result":"passed","revision":head.trim(),"source":tree.join("alarm.txt"),"assertion":"Rang at noon"}]);
    let inside_worker = inside("work0001");
    let reported = live.json(
        &[
            "report",
            "done",
            URL,
            "--evidence",
            &result.to_string(),
            "--json",
        ],
        &inside_worker,
    );
    assert_eq!(
        ledger(&live)["explicit"]["work0001"]["heldTask"],
        "t-tide",
        "{reported}"
    );
    let show = |id: &str| live.json(&["tasks", "show", id, "--json"], &[])["data"].clone();
    let repeat = live.json(&["report", "done", URL, "--json"], &inside_worker);
    assert!(repeat["data"]["waits"].is_string(), "{repeat}");
    assert_eq!(show("t-tide")["state"], "running");
    assert_eq!(show("t-tide")["criteria"][0]["status"], "unchecked");
    let mut tasks: Value = serde_json::from_str(&live.read(file)).unwrap();
    tasks["tasks"].as_array_mut().unwrap().push(json!({"id":"t-after","graph":"bay","spec":"Follow up","deps":[],"follows":"t-tide","createdAt":"2026-01-01T11:01:00.000Z","state":"running","worker":"work0001"}));
    live.write(file, &tasks.to_string());
    worker["task"] = json!("t-after");
    live.session("work0001", worker);
    live.json(
        &["report", "failed", "Follow-up failed", "--json"],
        &inside_worker,
    );
    if verdict == "changes" {
        record(&live, &home_of(&live, "advisor"), verdict);
        assert!(ledger(&live)["explicit"].get("work0001").is_none());
        assert_eq!(show("t-after")["state"], "failed");
        assert_eq!(show("t-tide")["state"], "running");
        return;
    }
    assert_eq!(show("t-after")["state"], "failed");
    assert_eq!(show("t-tide")["state"], "running");
    // A new completion on the same PR cannot force the original check through.
    let follow = live.said(&["report", "done", URL, "--json"], "", &inside_worker);
    assert_eq!(follow["error"]["code"], "usage");
    assert_eq!(show("t-tide")["state"], "running");
    record(&live, &home_of(&live, "advisor"), "signed-off");
    let task = show("t-tide");
    assert_eq!(task["state"], "succeeded");
    assert_eq!(task["criteria"][0]["status"], "passed");
}
