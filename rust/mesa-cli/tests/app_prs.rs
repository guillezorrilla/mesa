//! The app cases of `mesa prs` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::{Live, bots, case, message};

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
