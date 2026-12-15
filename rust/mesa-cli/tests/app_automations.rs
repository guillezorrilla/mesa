//! The app cases of `mesa automations` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::{Live, case};
use serde_json::{Value, json};

#[test]
fn automations_add_boolean_json() {
    case(
        "automations-add-boolean-json",
        &["automations", "add", "true", "--json"],
        4,
    );
}

#[test]
fn automations_add_help() {
    case("automations-add-help", &["automations", "add", "--help"], 0);
}

#[test]
fn automations_add_json() {
    case(
        "automations-add-json",
        &["automations", "add", "x", "--json"],
        4,
    );
}

#[test]
fn automations_add_true_json() {
    case(
        "automations-add-true-json",
        &["automations", "add", "true", "--json"],
        4,
    );
}

#[test]
fn automations_add_word_text() {
    case(
        "automations-add-word-text",
        &["automations", "add", "refresh"],
        4,
    );
}

#[test]
fn automations_approve_help() {
    case(
        "automations-approve-help",
        &["automations", "approve", "--help"],
        0,
    );
}

#[test]
fn automations_approve_json() {
    case(
        "automations-approve-json",
        &["automations", "approve", "x", "--json"],
        2,
    );
}

#[test]
fn automations_approve_text() {
    case(
        "automations-approve-text",
        &["automations", "approve", "r1"],
        2,
    );
}

#[test]
fn automations_cancel_help() {
    case(
        "automations-cancel-help",
        &["automations", "cancel", "--help"],
        0,
    );
}

#[test]
fn automations_cancel_json() {
    case(
        "automations-cancel-json",
        &["automations", "cancel", "x", "--json"],
        3,
    );
}

#[test]
fn automations_disable_help() {
    case(
        "automations-disable-help",
        &["automations", "disable", "--help"],
        0,
    );
}

#[test]
fn automations_disable_json() {
    case(
        "automations-disable-json",
        &["automations", "disable", "x", "--json"],
        3,
    );
}

#[test]
fn automations_enable_help() {
    case(
        "automations-enable-help",
        &["automations", "enable", "--help"],
        0,
    );
}

#[test]
fn automations_enable_json() {
    case(
        "automations-enable-json",
        &["automations", "enable", "x", "--json"],
        3,
    );
}

#[test]
fn automations_enable_no_profile_json() {
    case(
        "automations-enable-no-profile-json",
        &["--profile", "work", "automations", "enable", "x", "--json"],
        3,
    );
}

#[test]
fn automations_enable_none_json() {
    case(
        "automations-enable-none-json",
        &["automations", "enable", "nightly", "--json"],
        3,
    );
}

#[test]
fn automations_install_help() {
    case(
        "automations-install-help",
        &["automations", "install", "--help"],
        0,
    );
}

#[test]
fn automations_install_json() {
    case(
        "automations-install-json",
        &["automations", "install", "--json"],
        0,
    );
}

#[test]
fn automations_list_help() {
    case(
        "automations-list-help",
        &["automations", "list", "--help"],
        0,
    );
}

#[test]
fn automations_list_json() {
    case(
        "automations-list-json",
        &["automations", "list", "--json"],
        0,
    );
}

#[test]
fn automations_list_no_profile_text() {
    case(
        "automations-list-no-profile-text",
        &["--profile", "work", "automations", "list"],
        3,
    );
}

#[test]
fn automations_list_text() {
    case("automations-list-text", &["automations", "list"], 0);
}

#[test]
fn automations_remove_help() {
    case(
        "automations-remove-help",
        &["automations", "remove", "--help"],
        0,
    );
}

#[test]
fn automations_remove_json() {
    case(
        "automations-remove-json",
        &["automations", "remove", "x", "--json"],
        3,
    );
}

#[test]
fn automations_remove_none_text() {
    case(
        "automations-remove-none-text",
        &["automations", "remove", "x"],
        3,
    );
}

#[test]
fn automations_status_help() {
    case(
        "automations-status-help",
        &["automations", "status", "--help"],
        0,
    );
}

#[test]
fn automations_status_json() {
    case(
        "automations-status-json",
        &["automations", "status", "--json"],
        0,
    );
}

#[test]
fn automations_status_text() {
    case("automations-status-text", &["automations", "status"], 0);
}

#[test]
fn automations_tick_help() {
    case(
        "automations-tick-help",
        &["automations", "tick", "--help"],
        0,
    );
}

#[test]
fn automations_tick_json() {
    case(
        "automations-tick-json",
        &["automations", "tick", "--json"],
        0,
    );
}

#[test]
fn automations_tick_text() {
    case("automations-tick-text", &["automations", "tick"], 0);
}

#[test]
fn automations_uninstall_help() {
    case(
        "automations-uninstall-help",
        &["automations", "uninstall", "--help"],
        0,
    );
}

#[test]
fn automations_uninstall_json() {
    case(
        "automations-uninstall-json",
        &["automations", "uninstall", "--json"],
        0,
    );
}

#[test]
fn automations_uninstall_text() {
    case(
        "automations-uninstall-text",
        &["automations", "uninstall"],
        0,
    );
}

#[test]
fn example_010_profile() {
    case(
        "example-010-profile",
        &[
            "--profile",
            "work",
            "automations",
            "add",
            "{name: refresh-docs, project: lantern-cove, when: cron, cron: \"*/2 * * * *\", run: refresh, notes: false, agent: claude, guardrail: ask}",
            "--json",
        ],
        3,
    );
}

#[test]
fn example_011_profile() {
    case(
        "example-011-profile",
        &["--profile", "work", "automations", "list", "--json"],
        3,
    );
}

#[test]
fn example_012_profile() {
    case(
        "example-012-profile",
        &[
            "--profile",
            "work",
            "automations",
            "disable",
            "refresh-docs",
            "--json",
        ],
        3,
    );
}

#[test]
fn example_013_profile() {
    case(
        "example-013-profile",
        &[
            "--profile",
            "work",
            "automations",
            "enable",
            "refresh-docs",
            "--json",
        ],
        3,
    );
}

#[test]
fn example_014_profile() {
    case(
        "example-014-profile",
        &[
            "--profile",
            "work",
            "automations",
            "remove",
            "refresh-docs",
            "--json",
        ],
        3,
    );
}

#[test]
fn example_015_profile() {
    case(
        "example-015-profile",
        &["--profile", "work", "automations", "install", "--json"],
        1,
    );
}

#[test]
fn example_016_profile() {
    case(
        "example-016-profile",
        &["--profile", "work", "automations", "status", "--json"],
        0,
    );
}

#[test]
fn example_017_profile() {
    case(
        "example-017-profile",
        &[
            "--profile",
            "work",
            "automations",
            "approve",
            "RUN_ID",
            "--json",
        ],
        1,
    );
}

#[test]
fn example_018_profile() {
    case(
        "example-018-profile",
        &[
            "--profile",
            "work",
            "automations",
            "cancel",
            "RUN_ID",
            "--json",
        ],
        1,
    );
}

#[test]
fn example_019_profile() {
    case(
        "example-019-profile",
        &["--profile", "work", "automations", "uninstall", "--json"],
        1,
    );
}

/// A gh that is signed in and lists the pull requests in `$HOME/gh-prs.json`, or one signed out.
const GH_PRS: &str = r#"case "$1 $2" in
  '--version ') echo 'gh version 2.83.10 (2025-11-04)'; exit 0 ;;
  'auth status') [ -f "$HOME/gh-out" ] && exit 1; exit 0 ;;
  'pr list') cat "$HOME/gh-prs.json"; exit 0 ;;
esac
echo 'fake gh: refused' >&2; exit 97
"#;

/// A twg that is signed in, finds PR 4 open and reads it from `$HOME/twg-pr.json`.
const TWG_PRS: &str = r#"case "$1 $2 $3" in
  '--version  ') echo '1.0.0'; exit 0 ;;
  whoami*) [ -f "$HOME/twg-out" ] && exit 1; echo '{"data": {"accountId": "me"}}'; exit 0 ;;
  'bitbucket pull-requests query') echo '[{"id": 4}]'; exit 0 ;;
  'bitbucket pull-requests get') cat "$HOME/twg-pr.json"; exit 0 ;;
esac
echo 'fake twg: refused' >&2; exit 97
"#;

/// lantern-cove with `origin` at `remote`, the scheduler marked installed and one pr rule on
/// `event` that asks first, so a run waits as pending and nothing is started.
fn pr_rule(remote: &str, event: &str) -> Live {
    let live = Live::new();
    let project = live.home.join("code/lantern-cove");
    live.git(&project, &["remote", "add", "origin", remote]);
    live.tool("gh", GH_PRS);
    live.tool("twg", TWG_PRS);
    live.write(
        ".mesa/default/automation-state.yaml",
        "installed: true\nobservations: {}\nruns: []\n",
    );
    let rule = format!(
        "{{name: ci-triage, project: lantern-cove, when: pr, pr: {event}, run: open, goal: 'Say if this failure is flaky or real', guardrail: ask}}"
    );
    live.json(&["automations", "add", &rule, "--json"], &[]);
    live
}

fn status(live: &Live) -> Value {
    let (_, out, err) = live.run(&["automations", "status", "--json"], "", &[]);
    serde_json::from_str::<Value>(&out).unwrap_or_else(|e| panic!("{e}\n{out}\n{err}"))["data"]
        .clone()
}

fn tick(live: &Live) {
    live.json(&["automations", "tick", "--json"], &[]);
}

/// A GitHub pull request `n` whose check `ci` failed at `at`, from a fork or not.
fn gh_pr(n: u64, at: &str, fork: bool) -> Value {
    json!({"number": n, "url": format!("https://github.com/acme/lantern-cove/pull/{n}"), "isCrossRepository": fork,
        "statusCheckRollup": [{"__typename": "CheckRun", "name": "ci", "workflowName": "", "conclusion": "FAILURE",
            "completedAt": at, "detailsUrl": format!("https://github.com/acme/lantern-cove/actions/runs/{n}")}],
        "reviews": [], "comments": []})
}

/// `when: pr` takes one of the four events and only on a pr trigger.
#[test]
fn a_pr_rule_names_one_of_four_events() {
    let live = Live::new();
    let add = |rule: &str| live.run(&["automations", "add", rule, "--json"], "", &[]).0;
    let rule = |when: &str, pr: &str| {
        format!(
            "{{name: r, project: lantern-cove, when: {when}, {pr}, run: open, goal: g, guardrail: ask}}"
        )
    };
    assert_ne!(add(&rule("pr", "pr: merged")), Some(0));
    assert_ne!(add(&rule("cron", "cron: '* * * * *', pr: opened")), Some(0));
    assert_ne!(add(&rule("pr", "state: idle")), Some(0));
    assert_eq!(add(&rule("pr", "pr: check-failed")), Some(0));
}

/// The first tick is a baseline; a new failed check then queues one run, once, and a fork's
/// pull request never does.
#[test]
fn a_pr_rule_runs_once_per_new_github_event() {
    let live = pr_rule("https://github.com/acme/lantern-cove.git", "check-failed");
    let at1 = "2026-01-02T09:00:00Z";
    live.write("gh-prs.json", &json!([gh_pr(7, at1, false)]).to_string());
    tick(&live);
    let first = status(&live);
    assert_eq!(first["runs"], json!([]), "{first}");
    assert_eq!(first["forges"]["lantern-cove"]["state"], "ready", "{first}");
    let at2 = "2026-01-02T10:00:00Z";
    let prs = json!([gh_pr(7, at2, false), gh_pr(8, at2, true)]);
    live.write("gh-prs.json", &prs.to_string());
    tick(&live);
    tick(&live);
    let runs = status(&live)["runs"].clone();
    assert_eq!(runs.as_array().map(Vec::len), Some(1), "{runs}");
    let trigger = &runs[0]["trigger"];
    assert_eq!(
        (
            &trigger["kind"],
            &trigger["pr"],
            &trigger["event"],
            &trigger["url"],
            &runs[0]["status"]
        ),
        (
            &json!("pr"),
            &json!(7),
            &json!("check-failed"),
            &json!("https://github.com/acme/lantern-cove/actions/runs/7"),
            &json!("pending")
        ),
        "{runs}"
    );
}

/// A signed-out gh queues nothing and is reported; no baseline is taken until it reads.
#[test]
fn a_signed_out_forge_queues_nothing_and_says_so() {
    let live = pr_rule("https://github.com/acme/lantern-cove.git", "opened");
    live.write("gh-out", "");
    live.write(
        "gh-prs.json",
        &json!([gh_pr(7, "2026-01-02T09:00:00Z", false)]).to_string(),
    );
    tick(&live);
    let seen = status(&live);
    assert_eq!(
        seen["forges"]["lantern-cove"],
        json!({"provider": "github", "cli": "gh", "state": "unauthenticated"})
    );
    assert_eq!(seen["runs"], json!([]));
    assert_eq!(seen["observations"], json!({}), "{seen}");
}

/// Bitbucket Cloud through twg: a new comment after the baseline queues one run.
#[test]
fn a_pr_rule_reads_bitbucket_through_twg() {
    let live = pr_rule("git@bitbucket.org:ws/lantern-cove.git", "comment");
    let pr = |comments: Value| {
        json!({"id": 4, "links": {"html": {"href": "https://bitbucket.org/ws/lantern-cove/pull-requests/4"}},
            "source": {"repository": {"full_name": "ws/lantern-cove"}}, "destination": {"repository": {"full_name": "ws/lantern-cove"}},
            "participants": [], "_statuses": [], "_comments": comments})
    };
    let comment = |id: u64| json!({"id": id, "deleted": false, "pending": false, "links": {"html": {"href": format!("https://bitbucket.org/ws/lantern-cove/pull-requests/4#comment-{id}")}}});
    live.write("twg-pr.json", &pr(json!([comment(1)])).to_string());
    tick(&live);
    assert_eq!(status(&live)["runs"], json!([]));
    live.write(
        "twg-pr.json",
        &pr(json!([comment(1), comment(2)])).to_string(),
    );
    tick(&live);
    let runs = status(&live)["runs"].clone();
    assert_eq!(runs.as_array().map(Vec::len), Some(1), "{runs}");
    assert_eq!(runs[0]["trigger"]["value"], "comment:4:2");
    assert_eq!(
        runs[0]["trigger"]["url"],
        "https://bitbucket.org/ws/lantern-cove/pull-requests/4#comment-2"
    );
}

/// A twg that is signed out, or not installed, queues nothing and is reported; no baseline.
#[test]
fn a_signed_out_or_missing_twg_queues_nothing_and_says_so() {
    let live = pr_rule("git@bitbucket.org:ws/lantern-cove.git", "comment");
    live.write("twg-out", "");
    tick(&live);
    let seen = status(&live);
    assert_eq!(
        seen["forges"]["lantern-cove"],
        json!({"provider": "bitbucket", "cli": "twg", "state": "unauthenticated"})
    );
    assert_eq!(
        (&seen["runs"], &seen["observations"]),
        (&json!([]), &json!({})),
        "{seen}"
    );
    std::fs::remove_file(live.bin.join("twg")).unwrap();
    tick(&live);
    let seen = status(&live);
    assert_eq!(seen["forges"]["lantern-cove"]["state"], "missing", "{seen}");
    assert_eq!(
        (&seen["runs"], &seen["observations"]),
        (&json!([]), &json!({})),
        "{seen}"
    );
}

/// lantern-cove following a GitHub view named Sprint, through tickets.yaml.
const SPRINT: &str = "views:\n  - {name: Sprint, provider: github, repo: acme/lantern-cove}\nfollows: {lantern-cove: [Sprint]}\ntrackers: {lantern-cove: github}\n";

/// `when: ticket` takes an optional `view` the project follows; an unknown one is a usage error.
#[test]
fn a_ticket_rule_names_a_followed_view_or_none() {
    let live = Live::new();
    let add = |name: &str, extra: &str| {
        let rule = format!(
            "{{name: {name}, project: lantern-cove, when: ticket, {extra}run: open, goal: 'Check it has steps to reproduce and look for duplicates', guardrail: ask}}"
        );
        live.run(&["automations", "add", &rule, "--json"], "", &[])
            .0
    };
    assert_eq!(add("triage", ""), Some(0));
    assert_eq!(add("sprint", "view: Sprint, "), Some(2));
    live.write(".mesa/default/tickets.yaml", SPRINT);
    assert_eq!(add("sprint", "view: sprint, "), Some(0));
    assert_eq!(add("other", "view: Backlog, "), Some(2));
    assert_ne!(add("pr-view", "pr: opened, "), Some(0));
    let pr_view = "{name: v, project: lantern-cove, when: pr, pr: opened, view: Sprint, run: open, goal: g, guardrail: ask}";
    assert_ne!(
        live.run(&["automations", "add", pr_view, "--json"], "", &[])
            .0,
        Some(0)
    );
}

/// A project with no followed view, then one whose source is not connected, queues nothing,
/// takes no baseline and says so under `trackers`.
#[test]
fn a_ticket_rule_without_views_or_connection_queues_nothing_and_says_so() {
    let live = Live::new();
    live.write(
        ".mesa/default/automation-state.yaml",
        "installed: true\nobservations: {}\nruns: []\n",
    );
    let rule = "{name: triage, project: lantern-cove, when: ticket, run: open, goal: 'Check it has steps to reproduce', guardrail: ask}";
    live.json(&["automations", "add", rule, "--json"], &[]);
    tick(&live);
    let seen = status(&live);
    assert_eq!(
        seen["trackers"]["lantern-cove"]["state"], "no-views",
        "{seen}"
    );
    live.write(".mesa/default/tickets.yaml", SPRINT);
    tick(&live);
    let seen = status(&live);
    let tracker = &seen["trackers"]["lantern-cove"];
    assert_eq!(
        (&tracker["provider"], &tracker["state"], &tracker["connect"]),
        (&json!("github"), &json!("not-connected"), &json!("github")),
        "{seen}"
    );
    assert_eq!(seen["runs"], json!([]));
    assert_eq!(seen["observations"], json!({}), "{seen}");
}
