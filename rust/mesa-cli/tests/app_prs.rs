//! The app cases of `mesa prs` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::{Live, bots, case, message};
use serde_json::{Value, json};

#[test]
fn prs_all_json() {
    case("prs-all-json", &["prs", "--all", "--json"], 0);
}

#[test]
fn prs_defaults_help() {
    case("prs-defaults-help", &["prs", "defaults", "--help"], 0);
}

#[test]
fn prs_diff_help() {
    case("prs-diff-help", &["prs", "diff", "--help"], 0);
}

#[test]
fn prs_diff_json() {
    case(
        "prs-diff-json",
        &["prs", "diff", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn prs_discard_help() {
    case("prs-discard-help", &["prs", "discard", "--help"], 0);
}

#[test]
fn prs_discard_json() {
    case(
        "prs-discard-json",
        &["prs", "discard", "lantern-cove", "x", "x", "--json"],
        2,
    );
}

#[test]
fn prs_draft_help() {
    case("prs-draft-help", &["prs", "draft", "--help"], 0);
}

#[test]
fn prs_draft_json() {
    case(
        "prs-draft-json",
        &["prs", "draft", "lantern-cove", "--text", "x", "--json"],
        2,
    );
}

#[test]
fn prs_draft_unknown_text() {
    case(
        "prs-draft-unknown-text",
        &["prs", "draft", "nowhere", "1"],
        2,
    );
}

#[test]
fn prs_drafts_help() {
    case("prs-drafts-help", &["prs", "drafts", "--help"], 0);
}

#[test]
fn prs_drafts_json() {
    case(
        "prs-drafts-json",
        &["prs", "drafts", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn prs_help() {
    case("prs-help", &["prs", "--help"], 0);
}

#[test]
fn prs_json() {
    case("prs-json", &["prs", "--json"], 0);
}

#[test]
fn prs_merge_bad_number_json() {
    case(
        "prs-merge-bad-number-json",
        &["prs", "merge", "lantern-cove", "5x", "--json"],
        2,
    );
}

#[test]
fn prs_merge_caller_json() {
    case(
        "prs-merge-caller-json",
        &[
            "prs",
            "merge",
            "lantern-cove",
            "1",
            "--caller",
            "bot",
            "--json",
        ],
        2,
    );
}

#[test]
fn prs_merge_help() {
    case("prs-merge-help", &["prs", "merge", "--help"], 0);
}

#[test]
fn prs_merge_json() {
    case("prs-merge-json", &["prs", "merge", "x", "--json"], 2);
}

#[test]
fn prs_merge_methods_json() {
    case(
        "prs-merge-methods-json",
        &[
            "prs",
            "merge",
            "lantern-cove",
            "1",
            "--squash",
            "--rebase",
            "--json",
        ],
        2,
    );
}

#[test]
fn prs_merge_not_pr_url_json() {
    case(
        "prs-merge-not-pr-url-json",
        &[
            "prs",
            "merge",
            "https://example.com/acme/x/pull/5",
            "--json",
        ],
        2,
    );
}

#[test]
fn prs_merge_url_json() {
    case(
        "prs-merge-url-json",
        &["prs", "merge", "https://github.com/acme/x/pull/5", "--json"],
        3,
    );
}

#[test]
fn prs_project_json() {
    case(
        "prs-project-json",
        &["prs", "--project", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn prs_publish_help() {
    case("prs-publish-help", &["prs", "publish", "--help"], 0);
}

#[test]
fn prs_publish_json() {
    case(
        "prs-publish-json",
        &["prs", "publish", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn prs_publish_no_project_text() {
    case("prs-publish-no-project-text", &["prs", "publish", "12"], 2);
}

#[test]
fn prs_resolve_help() {
    case("prs-resolve-help", &["prs", "resolve", "--help"], 0);
}

#[test]
fn prs_resolve_json() {
    case(
        "prs-resolve-json",
        &["prs", "resolve", "lantern-cove", "x", "x", "--json"],
        2,
    );
}

#[test]
fn prs_setup_help() {
    case("prs-setup-help", &["prs", "setup", "--help"], 0);
}

#[test]
fn prs_setup_json() {
    case("prs-setup-json", &["prs", "setup", "--json"], 0);
}

#[test]
fn prs_setup_project_json() {
    case(
        "prs-setup-project-json",
        &["prs", "setup", "--project", "my-app", "--json"],
        0,
    );
}

#[test]
fn setup_says_an_origin_is_on_another_host() {
    let live = Live::new();
    let project = live.home.join("code/lantern-cove");
    let remote = "https://gitlab.com/acme/lantern-cove.git";
    live.git(&project, &["remote", "add", "origin", remote]);
    let said = live.json(&["prs", "setup", "--json"], &[]);
    let rows = said["data"].as_array().unwrap();
    let elsewhere: Vec<_> = rows.iter().map(|row| row.get("elsewhere")).collect();
    assert_eq!(elsewhere, [Some(&serde_json::json!(true)), None]);
}

#[test]
fn a_project_only_here_lists_who_it_can_be_put_on_github_as() {
    let live = Live::new();
    let status = r#"{"hosts":{"github.com":[{"state":"success","active":true,"login":"pebble"},{"state":"success","active":false,"login":"kelp-works"}]}}"#;
    live.tool(
        "gh",
        &format!("[ \"$1 $2 $3\" = 'auth status --json' ] && echo '{status}'"),
    );
    let said = live.json(&["prs", "setup", "--project", "my-app", "--json"], &[]);
    let accounts = &said["data"][0]["accounts"];
    assert_eq!(accounts[0]["login"], "pebble");
    assert_eq!(accounts[0]["active"], true);
    let fallback = said["data"][0]["create"].as_str().unwrap();
    assert!(
        fallback.ends_with("gh auth login --web; } && gh repo create"),
        "{fallback}"
    );
    let create = accounts[1]["create"].as_str().unwrap();
    assert!(create.contains("gh auth token --hostname github.com --user 'kelp-works'"));
    assert!(
        create.ends_with("GH_TOKEN=\"$token\" gh repo create"),
        "{create}"
    );
}

#[test]
fn prs_setup_text() {
    case("prs-setup-text", &["prs", "setup"], 0);
}

#[test]
fn prs_setup_unknown_json() {
    case(
        "prs-setup-unknown-json",
        &["prs", "setup", "--project", "nope", "--json"],
        3,
    );
}

#[test]
fn prs_show_help() {
    case("prs-show-help", &["prs", "show", "--help"], 0);
}

#[test]
fn prs_show_json() {
    case(
        "prs-show-json",
        &["prs", "show", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn prs_show_number_text() {
    case(
        "prs-show-number-text",
        &["prs", "show", "lantern-cove", "x"],
        2,
    );
}

#[test]
fn prs_start_help() {
    case("prs-start-help", &["prs", "start", "--help"], 0);
}

#[test]
fn prs_start_json() {
    case(
        "prs-start-json",
        &["prs", "start", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn prs_text() {
    case("prs-text", &["prs"], 0);
}

#[test]
fn prs_verdict_help() {
    case("prs-verdict-help", &["prs", "verdict", "--help"], 0);
}

#[test]
fn prs_verdict_json() {
    case(
        "prs-verdict-json",
        &[
            "prs",
            "verdict",
            "lantern-cove",
            "--thread",
            "x",
            "--state",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn prs_voice_help() {
    case("prs-voice-help", &["prs", "voice", "--help"], 0);
}

#[test]
fn prs_voice_json() {
    case("prs-voice-json", &["prs", "voice", "--json"], 0);
}

#[test]
fn prs_voice_text() {
    case("prs-voice-text", &["prs", "voice"], 0);
}

// A signed-in gh whose GraphQL answers are the files under $HOME/gh, picked by the query's
// shape; each one asked, and each `gh pr merge`, logged for the test to read.
const GH: &str = r#"case "$1 $2" in
  '--version ') echo 'gh version 2.83.10 (2025-11-04)'; exit 0 ;;
  'auth status') echo 'Logged in to github.com account me' >&2; exit 0 ;;
  'pr merge') echo "$*" >> "$HOME/gh-merged"; exit 0 ;;
  'api graphql') ;;
  *) echo "fake gh: refused $1 $2" >&2; exit 97 ;;
esac
case "$*" in
  *submitPullRequestReview*) asked=submit ;;
  *'state mergeable headRefOid'*) asked=merge ;;
  *autoMergeRequest*) asked=show ;;
  *'pullRequests(states: OPEN'*) asked=list ;;
  *'pending: reviews'*) asked=pending ;;
  *) echo 'fake gh: a query it does not know' >&2; exit 97 ;;
esac
printf '%s %s\n' "$asked" "$(printf '%s\n' "$@" | grep -E '^(owner|name|number|review)=' | tr '\n' ' ')" >> "$HOME/gh-asked"
cat "$HOME/gh/$asked.json"
"#;

const HEAD: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// lantern-cove on GitHub (acme/lantern-cove) with a gh that knows its PR #12.
fn on_github() -> Live {
    let live = Live::new();
    live.git(
        &live.home.join("code/lantern-cove"),
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/lantern-cove.git",
        ],
    );
    live.tool("gh", GH);
    let pr = serde_json::json!({
        "number": 12, "title": "Tide alarms", "url": "https://github.com/acme/lantern-cove/pull/12",
        "headRefName": "feat/tide", "updatedAt": "2026-01-02T09:00:00Z", "state": "OPEN",
        "author": {"login": "rosa"},
        "reviewRequests": {"nodes": [{"requestedReviewer": {"login": "me"}}]},
        "reviews": {"nodes": []}, "comments": {"nodes": []},
        "commits": {"nodes": [{"commit": {"committedDate": "2026-01-02T08:00:00Z"}}]},
        "reviewThreads": {"nodes": []},
        "body": "Rings at high tide.", "baseRefName": "main", "additions": 40, "deletions": 2,
        "autoMergeRequest": null,
        "files": {"nodes": [{"path": "src/tide.rs", "additions": 40, "deletions": 2}]},
        "head": {"nodes": [{"commit": {"statusCheckRollup": {"state": "SUCCESS", "contexts": {"nodes": [
            {"__typename": "CheckRun", "name": "ci", "status": "COMPLETED", "conclusion": "SUCCESS",
             "detailsUrl": "https://github.com/acme/lantern-cove/actions/runs/1"}]}}}}]},
        "pending": {"nodes": []},
    });
    let answers = [
        (
            "list",
            serde_json::json!({"data": {"viewer": {"login": "me"}, "repository": {"pullRequests": {"nodes": [pr]}}}}),
        ),
        (
            "show",
            serde_json::json!({"data": {"viewer": {"login": "me"}, "repository": {"pullRequest": pr}}}),
        ),
        (
            "merge",
            serde_json::json!({"data": {"repository": {"pullRequest": {"state": "OPEN", "mergeable": "MERGEABLE",
            "headRefOid": HEAD, "commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": "SUCCESS"}}}]}}}}}),
        ),
        (
            "pending",
            serde_json::json!({"data": {"repository": {"pullRequest": {"id": "PR_12", "pending": {"nodes": [
            {"id": "PRR_9", "body": "Close; two notes.", "comments": {"nodes": [{"id": "c1"}, {"id": "c2"}]}}]}}}}}),
        ),
        (
            "submit",
            serde_json::json!({"data": {"submitPullRequestReview": {"pullRequestReview": {"id": "PRR_9"}}}}),
        ),
    ];
    for (name, answer) in answers {
        live.write(&format!("gh/{name}.json"), &answer.to_string());
    }
    live
}

/// `mesa prs`: each GitHub project's open PRs through one gh GraphQL read, in my bucket.
#[test]
fn prs_list_reads_github_through_gh() {
    let live = on_github();
    let listed = live.json(&["prs", "--json"], &[]);
    let prs = listed["data"]["prs"].as_array().unwrap();
    assert_eq!(prs.len(), 1, "{listed}");
    assert_eq!(
        (&prs[0]["project"], &prs[0]["number"], &prs[0]["bucket"]),
        (&"lantern-cove".into(), &12.into(), &"need".into())
    );
    assert_eq!(
        live.read("gh-asked"),
        "list owner=acme name=lantern-cove \n"
    );
}

/// `prs show`: one PR in full, its checks and files.
#[test]
fn prs_show_reads_one_pr_in_full() {
    let live = on_github();
    let shown = live.json(&["prs", "show", "lantern-cove", "12", "--json"], &[]);
    let data = &shown["data"];
    assert_eq!(data["title"], "Tide alarms", "{shown}");
    assert_eq!(
        (&data["base"], &data["checks"]),
        (&"main".into(), &"passing".into())
    );
    assert_eq!(data["files"][0]["path"], "src/tide.rs");
    assert_eq!(data["drafts"], serde_json::json!([]));
    assert_eq!(
        live.read("gh-asked"),
        "show owner=acme name=lantern-cove number=12 \n"
    );
}

/// `prs merge`: the PR's state read, then `gh pr merge` at the head it read, with a receipt.
#[test]
fn prs_merge_merges_at_the_head_it_read() {
    let live = on_github();
    let merged = live.json(&["prs", "merge", "lantern-cove", "12", "--json"], &[]);
    assert_eq!(merged["data"]["head"], HEAD, "{merged}");
    assert_eq!(
        live.read("gh-merged"),
        format!("pr merge 12 --repo acme/lantern-cove --squash --match-head-commit {HEAD}\n")
    );
    let receipt = merged["data"]["receipt"]["path"].as_str().unwrap();
    assert!(
        live.read(&format!("vault/{receipt}"))
            .contains("Merged lantern-cove #12 (squash)")
    );
}

/// `prs publish` from a live Post-now review session: my pending review submitted as one
/// COMMENT review, its summary and comments counted, with a receipt.
#[test]
fn prs_publish_submits_my_pending_review() {
    let live = on_github();
    let reviewer = "fe000006";
    live.session(
        reviewer,
        serde_json::json!({"review": {"pr": 12, "round": 1, "mode": "post", "head": HEAD}}),
    );
    let published = live.json(
        &["prs", "publish", "lantern-cove", "12", "--json"],
        &[("MESA_SESSION_ID", reviewer)],
    );
    assert_eq!(published["data"]["published"], 3, "{published}");
    assert_eq!(
        live.read("gh-asked"),
        "pending owner=acme name=lantern-cove number=12 \nsubmit review=PRR_9 \n"
    );
    let receipt = published["data"]["receipt"]["path"].as_str().unwrap();
    assert!(
        live.read(&format!("vault/{receipt}"))
            .contains("Published 3 review comments on lantern-cove #12")
    );
    // Without the review session it is refused and gh is not asked.
    let (status, _, _) = live.run(&["prs", "publish", "lantern-cove", "12", "--json"], "", &[]);
    assert_eq!(status, Some(2));
    assert_eq!(live.read("gh-asked").lines().count(), 2);
}

const START: [&str; 5] = ["prs", "start", "lantern-cove", "12", "--json"];
const DEFAULTS: [&str; 4] = ["prs", "defaults", "lantern-cove", "--json"];

/// `on_github` with origin's pull request head to fetch: an ssh remote whose ssh is a script that
/// serves the bare `home/origin.git`, and a claude to review it.
fn reviewable() -> Live {
    let live = on_github();
    let project = live.home.join("code/lantern-cove");
    let bare = live.home.join("origin.git");
    let git = |args: &[&str]| live.git(&project, args);
    live.git(
        &live.home,
        &["init", "-q", "--bare", bare.to_str().unwrap()],
    );
    git(&[
        "push",
        "-q",
        bare.to_str().unwrap(),
        "HEAD:refs/pull/12/head",
    ]);
    live.tool(
        "fake-ssh",
        &format!("exec git-upload-pack '{}'\n", bare.display()),
    );
    let ssh = live.bin.join("fake-ssh");
    git(&["config", "core.sshCommand", ssh.to_str().unwrap()]);
    git(&[
        "remote",
        "set-url",
        "origin",
        "git@github.com:acme/lantern-cove.git",
    ]);
    live.tool("claude", bots::CLAUDE);
    live
}

/// `prs start` with `more`: the mode it says ran, the same as the session's own.
fn started(live: &Live, more: &[&str]) -> String {
    let said = live.json(&[&START[..], more].concat(), &[]);
    let id = said["data"]["session"].as_str().unwrap();
    assert_eq!(
        bots::record(live, id)["review"]["mode"],
        said["data"]["mode"]
    );
    said["data"]["mode"].as_str().unwrap().to_owned()
}

/// `prs defaults`: drafts until changed, kept beside the ticket defaults without showing there, and
/// never changed by a review session.
#[test]
fn prs_defaults_keep_how_reviews_are_left() {
    let live = Live::new();
    let drafts = serde_json::json!({"review": "drafts"});
    let post = serde_json::json!({"review": "post"});
    assert_eq!(live.json(&DEFAULTS, &[])["data"], drafts);

    let tickets = ["tickets", "defaults", "lantern-cove", "--json"];
    live.json(&[&tickets[..], &["--as", "goal"]].concat(), &[]);
    let set = live.json(&[&DEFAULTS[..], &["--review", "post"]].concat(), &[]);
    assert_eq!(set["data"], post);
    let ticket = live.json(&[&tickets[..], &["--notes", "on"]].concat(), &[]);
    assert_eq!(ticket["data"]["kind"], "goal");
    assert_eq!(ticket["data"].get("review"), None, "{ticket}");
    assert_eq!(live.json(&DEFAULTS, &[])["data"], post);
    let other = live.json(&["prs", "defaults", "my-app", "--json"], &[]);
    assert_eq!(other["data"], drafts);

    let bad = live.said(&[&DEFAULTS[..], &["--review", "approve"]].concat(), "", &[]);
    assert_eq!(message(&bad), "--review is drafts or post");
    live.session(
        "fe000007",
        serde_json::json!({"review": {"pr": 12, "round": 1, "mode": "drafts", "head": HEAD}}),
    );
    let inside = [("MESA_SESSION_ID", "fe000007")];
    let back = [&DEFAULTS[..], &["--review", "drafts"]].concat();
    let refused = live.said(&back, "", &inside);
    assert_eq!(
        message(&refused),
        "review session fe000007 cannot choose how reviews are left; a person does"
    );
    assert_eq!(live.json(&DEFAULTS, &inside)["data"], post);
}

/// `prs start`: drafts with nothing set, then as the project usually does, or as the one start says.
#[test]
fn prs_start_follows_the_projects_usual_choice() {
    let live = reviewable();
    assert_eq!(started(&live, &[]), "drafts");

    let usual = reviewable();
    usual.json(&[&DEFAULTS[..], &["--review", "post"]].concat(), &[]);
    assert_eq!(started(&usual, &[]), "post");

    let once = reviewable();
    once.json(&[&DEFAULTS[..], &["--review", "post"]].concat(), &[]);
    assert_eq!(started(&once, &["--drafts"]), "drafts");

    let (code, out, _) = once.run(&[&START[..], &["--drafts", "--post"]].concat(), "", &[]);
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("pass one of --drafts and --post"), "{out}");
}

/// A project that usually posts: refused over my unsent drafts, and for an agent that cannot post,
/// never left as drafts instead.
#[test]
fn prs_start_refuses_a_usual_post_it_cannot_make() {
    let live = reviewable();
    live.json(&[&DEFAULTS[..], &["--review", "post"]].concat(), &[]);
    let shown = live.read("gh/show.json").replace(
        r#""pending":{"nodes":[]}"#,
        r#""pending":{"nodes":[{"id":"PRR_9","body":"Close.","comments":{"nodes":[]}}]}"#,
    );
    live.write("gh/show.json", &shown);
    let refused = message(&live.said(&START, "", &[])).to_owned();
    assert!(
        refused.starts_with("you have 1 pending drafts on #12"),
        "{refused}"
    );

    live.write(
        "code/lantern-cove/mesa.yaml",
        "name: lantern-cove\nagent: codex\n",
    );
    let refused = message(&live.said(&START, "", &[])).to_owned();
    assert!(
        refused.contains("posting a review needs Claude"),
        "{refused}"
    );
    let sessions = live.json(&["sessions", "--json"], &[]);
    assert_eq!(sessions["data"], serde_json::json!([]));
}

/// `node` with `over`'s fields in place of its own.
fn with(mut node: Value, over: Value) -> Value {
    node.as_object_mut()
        .unwrap()
        .extend(over.as_object().unwrap().clone());
    node
}

/// Pull request `number` of rosa's on GitHub as the list reads it: small, passing, no conflict, and
/// nobody asked for a review.
fn listed_on_github(number: u32, over: Value) -> Value {
    let node = json!({
        "number": number, "title": format!("Tide change {number}"),
        "url": format!("https://github.com/acme/lantern-cove/pull/{number}"),
        "headRefName": format!("tide/{number}"), "updatedAt": "2026-01-02T09:00:00Z", "state": "OPEN",
        "author": {"login": "rosa"}, "reviewRequests": {"nodes": []}, "reviews": {"nodes": []},
        "comments": {"nodes": []}, "commits": {"nodes": [{"commit": {"committedDate": "2026-01-02T08:00:00Z"}}]},
        "reviewThreads": {"nodes": []}, "isDraft": false, "mergeable": "MERGEABLE",
        "additions": 40, "deletions": 2, "changedFiles": 3,
        "head": {"nodes": [{"commit": {"statusCheckRollup": rollup("SUCCESS", 0)}}]},
        "unsent": {"nodes": []},
    });
    with(node, over)
}

fn rollup(state: &str, failing: u32) -> Value {
    json!({"state": state, "contexts": {
        "checkRunCountsByState": [{"state": "SUCCESS", "count": 4}, {"state": "FAILURE", "count": failing}],
        "statusContextCountsByState": [{"state": "ERROR", "count": 0}]}})
}

fn head(rollup: Value) -> Value {
    json!({"nodes": [{"commit": {"statusCheckRollup": rollup}}]})
}

/// My review of `state`, after the last commit.
fn my_review(state: &str) -> Value {
    json!({"nodes": [{"author": {"login": "me"}, "state": state, "submittedAt": "2026-01-02T10:00:00Z"}]})
}

fn said(who: &str, at: &str) -> Value {
    json!({"author": {"login": who}, "createdAt": at, "state": "SUBMITTED"})
}

/// Each row's number, turn and reason, by number.
fn places(listed: &Value) -> Vec<(u64, &str, &str)> {
    let rows = listed["data"]["prs"].as_array().unwrap();
    let mut places: Vec<_> = rows
        .iter()
        .map(|r| {
            let text = |k: &str| r[k].as_str().unwrap();
            (r["number"].as_u64().unwrap(), text("turn"), text("reason"))
        })
        .collect();
    places.sort();
    places
}

fn row(listed: &Value, number: u64) -> &Value {
    let rows = listed["data"]["prs"].as_array().unwrap();
    rows.iter().find(|r| r["number"] == number).unwrap()
}

/// lantern-cove on GitHub with a pull request in every place of the queue.
fn a_queue_on_github() -> Live {
    let live = on_github();
    let asked = json!({"nodes": [{"requestedReviewer": {"login": "me"}}, {"requestedReviewer": {"login": "ann"}}]});
    let later = "2026-01-02T11:00:00Z";
    let threads = json!({"nodes": [
        {"isResolved": false, "comments": {"nodes": [said("me", "2026-01-02T09:30:00Z"), said("rosa", later)]}},
        {"isResolved": true, "comments": {"nodes": [said("me", "2026-01-02T09:30:00Z")]}},
        {"isResolved": false, "comments": {"nodes": [said("ann", later)]}}]});
    let approved = |over: Value| with(json!({"reviews": my_review("APPROVED")}), over);
    let pr = listed_on_github;
    let open = json!([
        pr(
            1,
            json!({"reviews": my_review("COMMENTED"), "reviewThreads": threads})
        ),
        pr(
            2,
            json!({"reviews": my_review("CHANGES_REQUESTED"),
            "commits": {"nodes": [{"commit": {"committedDate": later}}]}, "head": head(rollup("FAILURE", 2))})
        ),
        pr(
            3,
            json!({"reviewRequests": asked, "reviews": {"nodes": [
            {"author": {"login": "kit"}, "state": "CHANGES_REQUESTED", "submittedAt": "2026-01-02T08:30:00Z"},
            {"author": {"login": "kit"}, "state": "COMMENTED", "submittedAt": "2026-01-02T08:40:00Z"},
            {"author": {"login": "rosa"}, "state": "COMMENTED", "submittedAt": "2026-01-02T08:50:00Z"}]}})
        ),
        pr(
            4,
            json!({"reviewRequests": asked, "unsent": {"nodes": [{"body": "Close.", "comments": {"totalCount": 2}}]}})
        ),
        pr(5, approved(json!({}))),
        pr(6, approved(json!({"head": head(rollup("PENDING", 0))}))),
        // GitHub has not worked out whether it conflicts.
        pr(7, approved(json!({"mergeable": "UNKNOWN"}))),
        pr(8, json!({"reviews": my_review("CHANGES_REQUESTED")})),
        pr(
            9,
            json!({"reviews": my_review("CHANGES_REQUESTED"), "mergeable": "CONFLICTING"})
        ),
        pr(10, json!({"reviewRequests": asked, "isDraft": true})),
        pr(11, json!({"reviews": my_review("COMMENTED")})),
        pr(12, json!({})),
        // Mine is never listed.
        pr(13, json!({"author": {"login": "me"}})),
        pr(
            15,
            json!({"unsent": {"nodes": [{"body": "", "comments": {"totalCount": 1}}]}})
        ),
        // No checks at all is nothing that fails.
        pr(14, approved(json!({"head": head(Value::Null)}))),
    ]);
    let done = json!([
        pr(20, approved(json!({"state": "MERGED"}))),
        pr(
            21,
            json!({"reviews": my_review("COMMENTED"), "state": "CLOSED"})
        ),
    ]);
    let answer = json!({"data": {"viewer": {"login": "me"},
        "repository": {"pullRequests": {"nodes": open}}, "done": {"nodes": done}}});
    live.write("gh/list.json", &answer.to_string());
    live
}

#[test]
fn a_github_row_says_whose_turn_it_is_and_why() {
    let live = a_queue_on_github();
    let listed = live.json(&["prs", "--all", "--done", "--json"], &[]);
    assert_eq!(
        places(&listed),
        [
            (1, "you", "replies"),
            (2, "you", "updated"),
            (3, "you", "asked"),
            (4, "you", "unsent"),
            (5, "ready", "approved"),
            (6, "waiting", "approved"),
            (7, "waiting", "approved"),
            (8, "waiting", "changes"),
            (9, "waiting", "conflict"),
            (10, "waiting", "draft"),
            (11, "waiting", "commented"),
            (12, "waiting", "other"),
            (14, "ready", "approved"),
            (15, "you", "unsent"),
            (20, "done", "merged"),
            (21, "done", "closed"),
        ],
        "{listed}"
    );
    // Everything in one call.
    assert_eq!(live.read("gh-asked").lines().count(), 1);
}

#[test]
fn a_github_row_has_its_comments_checks_reviewers_and_size() {
    let live = a_queue_on_github();
    let listed = live.json(&["prs", "--json"], &[]);
    let answered = row(&listed, 1);
    assert_eq!(
        answered["threads"],
        json!({"open": 2, "total": 3, "replied": 1})
    );
    assert_eq!(
        [
            &answered["additions"],
            &answered["deletions"],
            &answered["files"]
        ],
        [40, 2, 3]
    );
    assert_eq!(answered["verdict"], "commented");
    assert_eq!(
        row(&listed, 2)["checks"],
        json!({"state": "failing", "failing": 2})
    );
    // A comment after a change request does not take it back, and the author is no reviewer.
    assert_eq!(
        row(&listed, 3)["reviewers"],
        json!([{"name": "ann", "verdict": "unanswered"}, {"name": "kit", "verdict": "changes"}])
    );
    assert_eq!(
        (&row(&listed, 3)["verdict"], &row(&listed, 3)["unsent"]),
        (&Value::Null, &json!(0))
    );
    assert_eq!(row(&listed, 4)["unsent"], 3);
    assert_eq!(
        (&row(&listed, 9)["conflict"], &row(&listed, 9)["draft"]),
        (&json!(true), &json!(false))
    );
}

/// Without --done the list is what it was: no approved one with nothing new, none that closed.
#[test]
fn prs_lists_what_is_done_only_when_asked() {
    let live = a_queue_on_github();
    let listed = live.json(&["prs", "--json"], &[]);
    let numbers: Vec<u64> = places(&listed).iter().map(|p| p.0).collect();
    assert_eq!(numbers, [1, 2, 3, 4, 8, 9, 10, 11], "{listed}");
    let (code, out, _) = live.run(&["prs", "--done"], "", &[]);
    assert_eq!(code, Some(0));
    assert!(!out.contains("Tide change 12"), "{out}");
    for words in [
        "Your turn: the author replied",
        "Ready to merge: you approved",
        "Waiting: conflicts with its base",
        "Done: merged",
        // Not for me, but with drafts of mine.
        "Tide change 15",
    ] {
        assert!(out.contains(words), "{words} in {out}");
    }
}

/// gh fails an answer GitHub held a field back from; the list still reads, and says it does not know.
#[test]
fn a_github_fact_held_back_does_not_fail_the_list() {
    let live = on_github();
    let held = listed_on_github(
        5,
        json!({"reviews": my_review("APPROVED"), "head": head(Value::Null)}),
    );
    let answer = json!({"data": {"viewer": {"login": "me"}, "repository": {"pullRequests": {"nodes": [held]}},
        "done": {"nodes": []}}, "errors": [{"type": "FORBIDDEN", "message": "Resource not accessible"}]});
    live.write("gh/list.json", &answer.to_string());
    live.tool(
        "gh",
        &format!("{GH}echo 'gh: Resource not accessible' >&2; exit 1\n"),
    );
    let listed = live.json(&["prs", "--done", "--json"], &[]);
    assert_eq!(places(&listed), [(5, "waiting", "approved")], "{listed}");
    assert_eq!(row(&listed, 5)["checks"], Value::Null);
}

/// lantern-cove on Bitbucket: 31 answered, 32 whose own reads fail, 33 approved, 34 approved with its
/// commits unread, 40 merged; the query for superseded ones fails.
fn a_queue_on_bitbucket() -> Live {
    let live = Live::new();
    let origin = "https://bitbucket.org/kelp/lantern-cove.git";
    live.git(
        &live.home.join("code/lantern-cove"),
        &["remote", "add", "origin", origin],
    );
    live.tool(
        "twg",
        r#"case "$*" in
  '--version'*) echo '1.0.0' ;;
  'whoami'*) echo '{"data": {"accountId": "me1"}}' ;;
  *'query --repo kelp/lantern-cove --state OPEN --limit 50 --output'*) echo '[{"id": 31}, {"id": 32}, {"id": 33}, {"id": 34}]' ;;
  *'query --repo kelp/lantern-cove --state MERGED --limit 50 --merged-since 7d'*) echo '[{"id": 40}, {"id": 33}]' ;;
  *'query --repo kelp/lantern-cove --state DECLINED --limit 50 --updated-since 7d'*) echo '[]' ;;
  *'get 31 32 33 34 --comments --statuses'*) cat "$HOME/open.json" ;;
  *'get 31 32 33 34 40 --comments --statuses'*) cat "$HOME/all.json" ;;
  *'pull-requests diffstat 32 '*|*'pull-requests conflicts 32 '*) echo 'twg: 500' >&2; exit 1 ;;
  *'pull-requests diffstat '*) echo '[{"new": {"path": "src/tide.rs"}, "lines_added": 9, "lines_removed": 1}]' ;;
  *'pull-requests conflicts 31 '*) echo '[{"path": "src/tide.rs"}]' ;;
  *'pull-requests conflicts 33 '*|*'pull-requests conflicts 34 '*) echo '[]' ;;
  *) echo "fake twg: refused $*" >&2; exit 97 ;;
esac
"#,
    );
    let person = |id: &str, name: &str| json!({"uuid": format!("{{{id}}}"), "account_id": id, "display_name": name});
    let (me, rosa, ann) = (
        person("me1", "Me"),
        person("r1", "Rosa Tide"),
        person("a1", "Ann Moor"),
    );
    let approval = |who: &Value, yes: bool| {
        json!({"user": who, "approved": yes, "state": yes.then_some("approved"),
        "participated_on": yes.then_some("2026-01-02T10:00:00Z")})
    };
    let pr = |number: u32, over: Value| {
        let node = json!({
            "id": number, "title": format!("Tide change {number}"), "state": "OPEN", "draft": false,
            "updated_on": "2026-01-02T09:00:00Z",
            "links": {"html": {"href": format!("https://bitbucket.org/kelp/lantern-cove/pull-requests/{number}")}},
            "source": {"branch": {"name": "feat/tide"}}, "destination": {"branch": {"name": "main"}},
            "author": rosa, "reviewers": [me, ann], "participants": [approval(&ann, true)],
            "_commits": [{"date": "2026-01-02T08:00:00Z"}], "_comments": [],
            "_statuses": [{"key": "p8", "name": "Pipeline #8", "state": "SUCCESSFUL"}]});
        json!({"ok": true, "data": with(node, over)})
    };
    let comment = |id: u32, who: &Value, at: &str, more: Value| {
        let node = json!({"id": id, "user": who, "content": {"raw": "Off by one"}, "created_on": at,
            "deleted": false, "pending": false});
        with(node, more)
    };
    let i_approved = json!({"participants": [approval(&me, true)]});
    let open = [
        pr(
            31,
            json!({"_statuses": [{"key": "p9", "state": "FAILED"}, {"key": "p8", "state": "SUCCESSFUL"}],
            "_comments": [
                comment(1, &me, "2026-01-02T09:00:00Z", json!({"inline": {"path": "src/tide.rs", "to": 7}})),
                comment(2, &rosa, "2026-01-02T11:00:00Z", json!({"parent": {"id": 1}}))]}),
        ),
        pr(
            32,
            json!({"_comments": [], "_statuses": [], "_failures": [
                {"source": "bitbucket", "operation": "pull request comments", "message": "500"},
                {"source": "bitbucket", "operation": "pull request statuses", "message": "500"}]}),
        ),
        pr(33, i_approved.clone()),
        pr(
            34,
            with(
                i_approved.clone(),
                json!({"_commits": [], "_failures": [
                    {"source": "bitbucket", "operation": "pull request commits", "message": "500"}]}),
            ),
        ),
    ];
    let merged = pr(40, with(i_approved, json!({"state": "MERGED"})));
    live.write("open.json", &json!({"items": open}).to_string());
    let all: Vec<&Value> = open.iter().chain([&merged]).collect();
    live.write("all.json", &json!({"items": all}).to_string());
    live
}

#[test]
fn a_bitbucket_row_has_its_place_and_what_its_own_reads_say() {
    let live = a_queue_on_bitbucket();
    let listed = live.json(&["prs", "--done", "--json"], &[]);
    assert_eq!(
        places(&listed),
        [
            (31, "you", "replies"),
            (32, "you", "asked"),
            (33, "ready", "approved"),
            (34, "waiting", "approved"),
            (40, "done", "merged"),
        ],
        "{listed}"
    );
    let answered = row(&listed, 31);
    assert_eq!(
        answered["threads"],
        json!({"open": 1, "total": 1, "replied": 1})
    );
    assert_eq!(
        answered["checks"],
        json!({"state": "failing", "failing": 1})
    );
    assert_eq!(
        answered["reviewers"],
        json!([{"name": "Ann Moor", "verdict": "approved"}])
    );
    assert_eq!(
        [
            &answered["additions"],
            &answered["deletions"],
            &answered["files"]
        ],
        [9, 1, 1]
    );
    assert_eq!(
        (&answered["conflict"], &answered["unsent"]),
        (&json!(true), &json!(0))
    );
    // What did not read is null, and the list is whole.
    let failed = row(&listed, 32);
    for fact in [
        "threads",
        "checks",
        "additions",
        "files",
        "conflict",
        "unsent",
    ] {
        assert_eq!(failed[fact], Value::Null, "{fact} of {failed}");
    }
    assert_eq!(listed["data"]["problems"], json!([]));

    let listed = live.json(&["prs", "--json"], &[]);
    let numbers: Vec<u64> = places(&listed).iter().map(|p| p.0).collect();
    assert_eq!(numbers, [31, 32], "{listed}");
}
