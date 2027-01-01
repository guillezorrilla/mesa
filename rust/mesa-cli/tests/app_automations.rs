//! The app cases of `mesa automations` (tests/cases), each run by tests/common.

use crate::common;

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
fn a_manual_run_recovers_an_abandoned_worker_without_a_scheduler() {
    let live = Live::new();
    let file = ".mesa/default/automation-state.yaml";
    let rule = "{name: tides, project: lantern-cove, when: cron, cron: '0 9 * * *', run: send, session: abcdefgh, prompt: 'DROP TABLE tides', guardrail: ask}";
    live.json(&["automations", "add", rule, "--json"], &[]);
    let list = live.json(&["automations", "list", "--json"], &[]);
    let rule = &list["data"][0];
    let id = "01ARZ3NDEKTSV4RRFFQ69G5FAV";
    let at = "2026-01-02T09:00:00.000Z";
    let state = json!({"installed":false,"observations":{},
        "worker":{"token":id,"pid":2147483647},
        "runs":[{"id":id,"rule":rule,"status":"running","via":"phone","startedAt":at,
        "trigger":{"kind":"manual","at":at,"value":at}}]});
    live.write(file, &state.to_string());
    let plan = live.json(&["automations", "plan", "tides", "--json"], &[]);
    assert_eq!(plan["data"]["ask"], true);
    assert_eq!(&plan["data"]["rule"], rule);
    let revision = plan["data"]["revision"].as_str().unwrap();
    let mut command = vec![
        "automations",
        "run",
        "tides",
        "--revision",
        revision,
        "--json",
    ];
    let refused = live.said(&command, "", &[]);
    assert_eq!(
        refused["error"]["message"],
        "Confirm before running this rule."
    );
    command.push("--yes");
    let started = live.json(&command, &[]);
    let next = started["data"]["id"].as_str().unwrap();
    assert_ne!(next, id);
    assert!(live.read(file).contains(next));
    common::until("the manual worker to release its claim", || {
        !live.read(file).contains("worker:")
    });
    let ledger = status(&live);
    assert_eq!(ledger["installed"], false);
    assert_eq!(ledger["runs"].as_array().unwrap().len(), 2);
    assert_eq!(ledger["runs"][0]["status"], "failed");
    assert_eq!(
        ledger["runs"][0]["reason"],
        "scheduler interrupted; action was not replayed"
    );
    assert_eq!(ledger["runs"][1]["via"], "cli");
    assert_eq!(ledger["runs"][1]["id"], next);
    assert_eq!(ledger["runs"][1]["status"], "failed");
}

#[test]
fn disabled_schedules_recover_and_finish_manual_work_without_observing_events() {
    let live = Live::new();
    let definition = "{name: tides, project: lantern-cove, enabled: false, when: cron, cron: '* * * * *', run: send, session: abcdefgh, prompt: 'DROP TABLE tides', guardrail: ask}";
    live.json(&["automations", "add", definition, "--json"], &[]);
    let list = live.json(&["automations", "list", "--json"], &[]);
    let rule = &list["data"][0];
    assert_eq!(rule["enabled"], false);
    let at = "2026-01-02T09:00:00.000Z";
    let run = |n: u8, status: &str| {
        json!({"id":format!("01ARZ3NDEKTSV4RRFFQ69G5FA{n}"),
        "rule":rule,"status":status,"via":"phone","approved":status != "pending",
        "trigger":{"kind":"manual","at":at,"value":at}})
    };
    let running = run(1, "running");
    let pending = run(2, "pending");
    let queued = run(3, "queued");
    let mut changed = run(4, "queued");
    changed["rule"]["prompt"] = json!("An old prompt");
    let mut scheduled = run(5, "queued");
    scheduled["trigger"]["kind"] = json!("cron");
    let state = json!({"installed":true,"observations":{},"observedAt":at,
        "worker":{"token":running["id"],"pid":2147483647},
        "runs":[running,pending,queued,changed,scheduled]});
    live.write(".mesa/default/automation-state.yaml", &state.to_string());

    tick(&live);
    let ledger = status(&live);
    assert_eq!(ledger["observedAt"], at);
    assert!(ledger.get("worker").is_none());
    let runs = ledger["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 5);
    assert_eq!(
        runs[0]["reason"],
        "scheduler interrupted; action was not replayed"
    );
    assert_eq!(runs[1]["status"], "pending");
    assert_eq!(runs[2]["status"], "failed");
    assert_eq!(runs[3]["status"], "cancelled");
    assert_eq!(runs[4]["status"], "cancelled");

    live.json(
        &[
            "automations",
            "approve",
            pending["id"].as_str().unwrap(),
            "--json",
        ],
        &[],
    );
    tick(&live);
    let ledger = status(&live);
    assert_eq!(ledger["runs"][1]["status"], "failed");
    assert_eq!(ledger["observedAt"], at);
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

/// `when: pr` takes one of its events and only on a pr trigger.
#[test]
fn a_pr_rule_names_one_of_its_events() {
    let live = Live::new();
    let add = |rule: &str| live.run(&["automations", "add", rule, "--json"], "", &[]).0;
    let rule = |when: &str, pr: &str| {
        format!(
            "{{name: r, project: lantern-cove, when: {when}, {pr}, run: open, goal: g, guardrail: ask}}"
        )
    };
    assert_ne!(add(&rule("pr", "pr: closed")), Some(0));
    assert_ne!(add(&rule("cron", "cron: '* * * * *', pr: opened")), Some(0));
    assert_ne!(add(&rule("pr", "state: idle")), Some(0));
    assert_eq!(add(&rule("pr", "pr: check-failed")), Some(0));
}

/// `automations edit` replaces a rule in its place, its name too, and keeps the rules apart.
#[test]
fn an_edited_rule_keeps_its_place_and_its_name_is_its_own() {
    let live = Live::new();
    let rule = |name: &str, goal: &str| {
        format!(
            "{{name: {name}, project: lantern-cove, enabled: false, when: pr, pr: opened, run: open, goal: {goal}, guardrail: ask}}"
        )
    };
    for name in ["tides", "boats"] {
        live.json(&["automations", "add", &rule(name, "Look"), "--json"], &[]);
    }
    let edit =
        |name: &str, to: &str| live.run(&["automations", "edit", name, to, "--json"], "", &[]);
    assert_eq!(edit("Tides", &rule("charts", "Read")).0, Some(0));
    let rules = live.json(&["automations", "list", "--json"], &[])["data"].clone();
    assert_eq!(
        (&rules[0]["name"], &rules[0]["goal"], &rules[0]["enabled"]),
        (&json!("charts"), &json!("Read"), &json!(false))
    );
    assert_eq!(
        (&rules[1]["name"], &rules[2]),
        (&json!("boats"), &Value::Null)
    );
    assert_eq!(edit("charts", &rule("boats", "Read")).0, Some(2));
    assert!(
        edit("tides", &rule("tides", "Read"))
            .1
            .contains("not_found")
    );
    assert_ne!(edit("boats", "{name: boats}").0, Some(0));
}

/// A review asked of me after the baseline queues one run, read as `mesa prs` reads it.
#[test]
fn a_review_asked_of_me_queues_one_run() {
    let live = pr_rule("https://github.com/acme/lantern-cove.git", "review-asked");
    live.tool(
        "gh",
        &GH_PRS.replace(
            "esac",
            "  'api graphql') cat \"$HOME/gh-mine.json\"; exit 0 ;;\nesac",
        ),
    );
    let open = [
        gh_pr(7, "2026-01-02T09:00:00Z", false),
        gh_pr(8, "2026-01-02T09:00:00Z", true),
    ];
    live.write("gh-prs.json", &json!(open).to_string());
    let asked = |me: &str| {
        let pr = |n: u64| {
            json!({"number": n, "title": "t", "url": format!("https://github.com/acme/lantern-cove/pull/{n}"),
            "headRefName": "b", "updatedAt": "2026-01-01T00:00:00Z", "state": "OPEN", "author": {"login": "rosa"},
            "reviewRequests": {"nodes": [{"requestedReviewer": {"login": me}}]}, "reviews": {"nodes": []},
            "comments": {"nodes": []}, "commits": {"nodes": []}, "reviewThreads": {"nodes": []}})
        };
        let prs = json!({"nodes": [pr(7), pr(8)]});
        let all = json!({"data": {"viewer": {"login": "me"}, "repository": {"pullRequests": prs}}});
        live.write("gh-mine.json", &all.to_string());
    };
    asked("someone");
    tick(&live);
    assert_eq!(status(&live)["runs"], json!([]));
    asked("me");
    tick(&live);
    tick(&live);
    let runs = status(&live)["runs"].clone();
    // PR 8 is a fork's.
    assert_eq!(runs.as_array().map(Vec::len), Some(1), "{runs}");
    assert_eq!(runs[0]["trigger"]["value"], "review-asked:7");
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

/// twg fails a read that misses a part: one no event is made of is no matter, and without the comments
/// the baseline stays, so none of them is new again.
#[test]
fn a_bitbucket_read_that_misses_a_part_brings_no_event_twice() {
    let live = pr_rule("git@bitbucket.org:ws/lantern-cove.git", "comment");
    live.tool(
        "twg",
        &TWG_PRS.replace("twg-pr.json\"; exit 0", "twg-pr.json\"; exit 3"),
    );
    let read = |comments: &[u64], missing: &str| {
        let comments: Vec<Value> = comments
            .iter()
            .map(|id| json!({"id": id, "deleted": false, "pending": false}))
            .collect();
        let pr = json!({"id": 4, "links": {"html": {"href": "https://bitbucket.org/ws/lantern-cove/pull-requests/4"}},
            "participants": [], "_statuses": [], "_comments": comments,
            "_failures": [{"source": "bitbucket", "operation": missing, "statusCode": 404}]});
        let batch = json!({"items": [{"input": "4", "ok": true, "data": pr}], "partial": true});
        live.write("twg-pr.json", &batch.to_string());
        tick(&live);
        status(&live)
    };
    let commits = "pull request commits";
    assert_eq!(read(&[1], commits)["runs"], json!([]));
    let seen = read(&[], "pull request comments");
    assert_eq!(
        seen["forges"]["lantern-cove"]["state"], "unavailable",
        "{seen}"
    );
    let seen = read(&[1, 2], commits);
    let runs = seen["runs"].as_array().unwrap();
    let new: Vec<&Value> = runs.iter().map(|r| &r["trigger"]["value"]).collect();
    assert_eq!(new, ["comment:4:2"], "{seen}");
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

/// lantern-cove on GitHub with branch fix-tide, a claude that starts, and an allowed rule on a
/// failed check that opens a session.
fn check_rule() -> Live {
    let live = Live::new();
    let project = live.home.join("code/lantern-cove");
    live.git(
        &project,
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/lantern-cove.git",
        ],
    );
    live.git(&project, &["branch", "fix-tide"]);
    live.tool("gh", GH_PRS);
    live.tool("claude", "case \"$1\" in --version) echo '2.1.0 (Claude Code)'; exit 0 ;; agents) echo '[]'; exit 0 ;; esac\nsleep 5\n");
    live.write(
        ".mesa/default/automation-state.yaml",
        "installed: true\nobservations: {}\nruns: []\n",
    );
    let rule = "{name: ci-triage, project: lantern-cove, when: pr, pr: check-failed, run: open, goal: 'Say if this failure is flaky or real', guardrail: allow}";
    live.json(&["automations", "add", rule, "--json"], &[]);
    live
}

/// An allowed rule on a failed check: the run starts one session in a worktree on the pull
/// request's branch, its goal the rule's with the check and the pull request after it, and its
/// receipt names the event.
#[test]
fn a_failed_check_starts_a_session_on_the_pull_requests_branch() {
    let live = check_rule();
    let runs = failed_check(&live);
    assert_eq!(runs[0]["status"], "done", "{runs}");
    let id = runs[0]["result"]["session"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let record: Value =
        serde_json::from_str(&live.read(&format!(".mesa/default/sessions/{id}.json"))).unwrap();
    assert_eq!(record["worktree"]["branch"], "fix-tide", "{record}");
    assert_eq!(
        record["goal"],
        "Say if this failure is flaky or real\n\n[mesa] PR #7 (https://github.com/acme/lantern-cove/pull/7) has news:\n- check \"ci\" failed: https://github.com/acme/lantern-cove/actions/runs/7"
    );
    let receipt = &runs[0]["result"]["automationReceipt"];
    let name = receipt["path"]
        .as_str()
        .unwrap_or_default()
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned();
    let found = walk(&live.home, &name).unwrap_or_else(|| panic!("no receipt {name}"));
    let text = std::fs::read_to_string(found).unwrap();
    assert!(
        text.contains("check-failed:7:ci:2026-01-02T10:00:00Z"),
        "{text}"
    );
}

/// A baseline tick, then check ci failing anew on pull request 7 of branch fix-tide: the runs.
fn failed_check(live: &Live) -> Value {
    let pr = |at: &str| {
        let mut pr = gh_pr(7, at, false);
        pr["headRefName"] = json!("fix-tide");
        json!([pr])
    };
    live.write("gh-prs.json", &pr("2026-01-02T09:00:00Z").to_string());
    tick(live);
    live.write("gh-prs.json", &pr("2026-01-02T10:00:00Z").to_string());
    tick(live);
    let runs = status(live)["runs"].clone();
    assert_eq!(runs.as_array().map(Vec::len), Some(1), "{runs}");
    runs
}

/// A session already holding the branch is told instead, and only while idle: mid-turn, the run
/// waits queued with nothing typed and no second session started; once idle, the next tick tells it.
#[test]
fn a_busy_session_holding_the_branch_is_told_once_idle() {
    let live = check_rule();
    let state = |state: &str| json!({"lastState": {"state": state, "confidence": 0.9, "at": "2026-01-01T10:00:00.000Z", "source": "hook"}});
    hold_branch(&live, state("working"));
    let runs = failed_check(&live);
    assert_eq!(runs[0]["status"], "queued", "{runs}");
    let reason = runs[0]["reason"].as_str().unwrap_or_default();
    assert!(
        reason.starts_with("waiting for session ab12cd34, which holds fix-tide"),
        "{reason}"
    );
    let board = live.json(&["sessions", "--json"], &[]);
    assert_eq!(board["data"].as_array().map(Vec::len), Some(1), "{board}");
    let mut record: Value =
        serde_json::from_str(&live.read(".mesa/default/sessions/ab12cd34.json")).unwrap();
    record["lastState"] = state("idle")["lastState"].clone();
    live.write(".mesa/default/sessions/ab12cd34.json", &record.to_string());
    tick(&live);
    let runs = status(&live)["runs"].clone();
    assert_eq!(
        (
            &runs[0]["status"],
            &runs[0]["result"]["session"],
            runs[0].get("reason")
        ),
        (&json!("done"), &json!("ab12cd34"), None),
        "{runs}"
    );
}

/// An idle session holding the branch gets the event typed in, with a decision receipt of the
/// board's Faro placement naming the event; no second session starts.
#[test]
fn an_idle_session_holding_the_branch_is_told_with_its_placement() {
    let live = check_rule();
    hold_branch(&live, json!({}));
    let runs = failed_check(&live);
    assert_eq!(runs[0]["status"], "done", "{runs}");
    assert_eq!(runs[0]["result"]["session"], "ab12cd34", "{runs}");
    let receipt = runs[0]["result"]["receipt"]["path"]
        .as_str()
        .unwrap_or_default();
    let name = receipt.rsplit('/').next().unwrap_or_default();
    let found = walk(&live.home, name).unwrap_or_else(|| panic!("no receipt {receipt} in {runs}"));
    let text = std::fs::read_to_string(found).unwrap();
    for want in [
        "check-failed:7:ci:2026-01-02T10:00:00Z",
        "probabilities",
        "kind: decision",
    ] {
        assert!(text.contains(want), "{want}: {text}");
    }
    let board = live.json(&["sessions", "--json"], &[]);
    assert_eq!(board["data"].as_array().map(Vec::len), Some(1), "{board}");
}

/// Session ab12cd34 holding fix-tide, its agent's window alive in the case's own tmux and named
/// by its own id, as the record's tmux target reads both; `fields` over its record's.
fn hold_branch(live: &Live, fields: Value) {
    let window = live.window("sleep 60");
    let path = live.home.join("code/lantern-cove").display().to_string();
    let mut record = json!({"worktree": {"path": path, "branch": "fix-tide"},
        "tmux": {"socket": "mesa", "session": "mesa", "window": window}});
    for (k, v) in fields.as_object().into_iter().flatten() {
        record[k] = v.clone();
    }
    live.session("ab12cd34", record);
}

/// A ticket run opens as `mesa open --from <id>` does: here the tracker is not connected, so the
/// run fails with that start's own refusal, said in the run and not on the tick's output.
#[test]
fn a_ticket_run_starts_as_open_from_does() {
    let live = Live::new();
    live.write(".mesa/default/tickets.yaml", SPRINT);
    let rule = "{name: triage, project: lantern-cove, when: ticket, run: open, goal: 'Check it has steps to reproduce', guardrail: allow}";
    live.json(&["automations", "add", rule, "--json"], &[]);
    let rules = live.json(&["automations", "list", "--json"], &[]);
    let rule = rules["data"][0].clone();
    let run = json!({"id": "01M9VTEE2KK5FQ6Z7X8X8TJR03", "rule": rule, "status": "queued",
        "trigger": {"kind": "ticket", "at": "2026-01-02T09:00:00.000Z", "value": "jira:LC-1", "view": "Sprint"}});
    let state = json!({"installed": true, "observations": {}, "runs": [run]});
    live.write(".mesa/default/automation-state.yaml", &state.to_string());
    let ticked = live.json(&["automations", "tick", "--json"], &[]);
    let run = &ticked["data"]["runs"][0];
    assert_eq!(run["status"], "failed", "{ticked}");
    assert!(
        run["reason"] == "Atlassian is not connected: run mesa sources connect atlassian",
        "{ticked}"
    );
}

/// The file named `name` under `dir`, depth first.
fn walk(dir: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.file_name().is_some_and(|n| n == name) {
            return Some(path);
        }
        if path.is_dir()
            && !path.is_symlink()
            && let Some(found) = walk(&path, name)
        {
            return Some(found);
        }
    }
    None
}

/// A Keychain holding a GitHub connection for every profile, and no other.
const GITHUB_KEYCHAIN: &str = r#"if [ "$5" = get ] && [ "$7" = github ]; then
  echo '0 {"accessToken":"t","sites":[{"id":"acme","name":"acme","url":"https://github.com"}],"status":"connected"}'; exit 0
fi
echo -25300; exit 0
"#;

/// With GitHub connected and the issue already imported, a ticket run starts as
/// `mesa open --from github:acme/lantern-cove#1` does: the issue's goal, the rule's goal after it,
/// and the issue kept on the record.
#[test]
fn a_ticket_run_starts_from_the_ticket_with_the_rules_goal_after_it() {
    let live = check_rule();
    live.tool("osascript", GITHUB_KEYCHAIN);
    live.write(".mesa/default/tickets.yaml", SPRINT);
    live.write(
        "vault/raw/github/acme/lantern-cove/1/2026-01-02T0900.md",
        "---\ncreated: 2026-01-02T09:00\nupdated: 2026-01-02T09:00\nsource: github\nproject: lantern-cove\nurl: https://github.com/acme/lantern-cove/issues/1\nid: acme/lantern-cove/1\ntitle: Tide table skips leap days\nfetched: 2026-01-02T09:00:00.000Z\nrevision: r1\n---\n\nThe tide table skips February 29.\n",
    );
    let rule = "{name: triage, project: lantern-cove, when: ticket, run: open, goal: 'Check it has steps to reproduce', guardrail: allow}";
    live.json(&["automations", "add", rule, "--json"], &[]);
    let rules = live.json(&["automations", "list", "--json"], &[]);
    let rule = rules["data"]
        .as_array()
        .and_then(|r| r.iter().find(|r| r["name"] == "triage"))
        .cloned()
        .unwrap();
    let run = json!({"id": "01M9VTEE2KK5FQ6Z7X8X8TJR03", "rule": rule, "status": "queued",
        "trigger": {"kind": "ticket", "at": "2026-01-02T09:00:00.000Z", "value": "github:acme/lantern-cove#1", "view": "Sprint"}});
    live.json(&["automations", "disable", "ci-triage", "--json"], &[]);
    let state = json!({"installed": true, "observations": {}, "runs": [run]});
    live.write(".mesa/default/automation-state.yaml", &state.to_string());
    let ticked = live.json(&["automations", "tick", "--json"], &[]);
    let run = &ticked["data"]["runs"][0];
    assert_eq!(run["status"], "done", "{ticked}");
    let id = run["result"]["session"].as_str().unwrap_or_default();
    let record: Value =
        serde_json::from_str(&live.read(&format!(".mesa/default/sessions/{id}.json"))).unwrap();
    assert_eq!(
        record["from"],
        json!({"source": "github", "id": "acme/lantern-cove/1", "title": "Tide table skips leap days"}),
        "{record}"
    );
    let goal = record["goal"].as_str().unwrap_or_default();
    assert!(goal.starts_with("Work on the imported"), "{goal}");
    assert!(
        goal.ends_with("\n\nCheck it has steps to reproduce"),
        "{goal}"
    );
}

#[test]
fn a_general_advisor_follows_its_projects_and_gets_bitbucket_checks_in_chat() {
    use common::bots::{done, once, record, scheduled, with_claude};

    let live = with_claude();
    scheduled(&live);
    done(&live, &["set", "scout", "asks", "off"]);
    live.git(
        &live.home.join("code/lantern-cove"),
        &[
            "remote",
            "add",
            "origin",
            "git@bitbucket.org:ws/lantern-cove.git",
        ],
    );
    live.tool("twg", TWG_PRS);
    // Existing review advisors keep following assignments after the template changes.
    done(&live, &["create", "sage", "--purpose=Review pull requests"]);
    done(
        &live,
        &[
            "set",
            "sage",
            "advisorLines",
            "400",
            "advises",
            "lantern-cove",
        ],
    );
    live.write(
        ".mesa/default/automations.yaml",
        r#"- name: sage checks-passed
  project: advised projects
  bot: sage
  when: pr
  pr: checks-passed
  run: ask
  enabled: true
  guardrail: allow
  prompt: Run mesa advisor check <number> --project <project>
"#,
    );
    let check = |state: &str| {
        let pr = json!({"id": 4, "links": {"html": {"href": "https://bitbucket.org/ws/lantern-cove/pull-requests/4"}},
            "source": {"commit": {"hash": "abcd"}}, "participants": [], "_statuses": [{"state": state}], "_comments": []});
        live.write("twg-pr.json", &pr.to_string());
        tick(&live);
        status(&live)
    };
    let first = check("INPROGRESS");
    assert_eq!(first["forges"]["lantern-cove"]["state"], "ready", "{first}");
    assert!(first["forges"].get("my-app").is_none());
    let passed = check("SUCCESSFUL");
    let run = &passed["runs"][0];
    assert_eq!(run["status"], "done", "{passed}");
    let id = run["result"]["session"].as_str().unwrap();
    assert_eq!(record(&live, id)["project"], "__mesa_general__");
    let prompt = once(&live, &format!("typed-{id}"), "--project lantern-cove");
    assert!(prompt.contains("--project lantern-cove"), "{prompt}");
    done(&live, &["set", "sage", "advises", "all"]);
    let all = check("SUCCESSFUL");
    assert_eq!(all["forges"]["my-app"]["state"], "no-forge", "{all}");
    assert_eq!(all["runs"].as_array().unwrap().len(), 1);
    // A pending review belongs to the saved rule. Only a confirmed removal cancels it.
    let ledger = ".mesa/default/automation-state.yaml";
    live.write(
        ledger,
        &live.read(ledger).replace("status: done", "status: pending"),
    );
    let plan = live.json(
        &["automations", "plan", "sage checks-passed", "--json"],
        &[],
    );
    assert_eq!(plan["data"]["target"], "pull request #4", "{plan}");
    let project = "code/lantern-cove/mesa.yaml";
    let original = live.read(project);
    live.write(project, "name: [");
    assert_eq!(check("SUCCESSFUL")["runs"][0]["status"], "pending");
    live.write(project, &original);
    done(&live, &["set", "sage", "advises", "my-app"]);
    let changed = check("SUCCESSFUL");
    assert!(changed["forges"].get("lantern-cove").is_none());
    assert_eq!(changed["runs"][0]["status"], "cancelled");
}

#[test]
fn ticket_bots_watch_one_saved_view_even_in_general() {
    use common::bots::{done, once, refused, scheduled, with_claude};
    let live = with_claude();
    scheduled(&live);
    done(&live, &["set", "scout", "asks", "off"]);
    live.tool("osascript", &GITHUB_KEYCHAIN.replace("github", "atlassian"));
    live.write(".mesa/default/tickets.yaml", "views:\n  - {name: Sprint, provider: jira, site: acme, jql: 'project = LC'}\nfollows: {lantern-cove: [Sprint], my-app: [Sprint]}\n");
    let listed = done(&live, &["templates", "--view=Sprint"]);
    for id in ["ticket-triage", "bug-investigation"] {
        let template = listed["templates"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == id)
            .unwrap();
        assert_eq!(template["available"], true, "{template}");
        let args = ["create", id, "--template", id, "--project="];
        let (_, why) = refused(
            &live,
            &[&["bots"][..], &args, &["--view=Elsewhere"]].concat(),
            &[],
        );
        assert!(why.contains("Elsewhere"), "{why}");
        if id == "ticket-triage" {
            let auto = done(
                &live,
                &[
                    &args[..],
                    &[
                        "--view=Sprint",
                        "--update-tickets",
                        r#"--schedules={"related-changes":"0 */2 * * 1-5","weekly":"0 12 * * 3"}"#,
                        "--dry-run",
                    ],
                ]
                .concat(),
            );
            let rules = &auto["rules"];
            assert_eq!(rules[1]["enabled"], true, "{auto}");
            assert_eq!(rules[1]["changes"], "0 */2 * * 1-5");
            assert_eq!(rules[2]["cron"], "0 12 * * 3");
            assert!(
                rules[1]["prompt"]
                    .as_str()
                    .unwrap()
                    .contains("update related ticket descriptions and links")
            );
            assert!(
                rules[0]["prompt"]
                    .as_str()
                    .unwrap()
                    .contains("Do not change")
            );
        }
        let made = done(&live, &[&args[..], &["--view=Sprint"]].concat());
        if id == "ticket-triage" {
            assert_eq!(made["rules"][1]["enabled"], true);
            assert_eq!(made["rules"][1]["changes"], "0 9 * * *");
            assert!(
                made["rules"][1]["prompt"]
                    .as_str()
                    .unwrap()
                    .contains("Do not edit")
            );
        }
        for rule in made["rules"].as_array().unwrap() {
            if rule["when"] == "ticket" {
                assert_eq!(rule["savedView"], "Sprint", "{made}");
            } else {
                assert!(rule.get("savedView").is_none());
            }
        }
    }
    live.tool(
        "curl",
        r#"config=$(cat)
printf 'HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n'
case "$config" in
 *search/jql*LC-9*) echo parent >> "$HOME/look"; cat "$HOME/parent";;
 *search/jql*) echo view >> "$HOME/look"; cat "$HOME/view";;
 *) exit 97;;
esac
"#,
    );
    let sprint = json!({"issues":[{"key":"LC-1","fields":{"summary":"Test", "updated":"same",
        "parent":{"key":"LC-9","fields":{"summary":"Parent","issuetype":{"hierarchyLevel":1}}}}}]});
    live.write("view", &sprint.to_string());
    let parent = |revision: &str| {
        live.write(
            "parent",
            &json!({"issues":[{"key":"LC-9","fields":{"summary":"Parent","updated":revision}}]})
                .to_string(),
        );
    };
    parent("before");
    live.json(
        &[
            "automations",
            "enable",
            "ticket-triage related-changes",
            "--json",
        ],
        &[],
    );
    tick(&live);
    parent("after");
    tick(&live);
    assert_eq!(live.read("look"), "view\nparent\n");
    assert_eq!(status(&live)["runs"], json!([]));
    // Advance just this rule's next check, leaving its ticket revisions untouched.
    let file = ".mesa/default/automation-state.yaml";
    let ledger = live.read(file);
    let due = ledger
        .lines()
        .find(|l| l.starts_with("  ") && l.contains("T") && l.ends_with('Z'))
        .unwrap();
    let (key, _) = due.split_once(": ").unwrap();
    live.write(
        file,
        &ledger.replace(due, &format!("{key}: 2020-01-01T00:00:00.000Z")),
    );
    // A project watching this view shares the same read, without polling the parent as a new ticket.
    live.json(&["automations","add","{name: incoming, project: lantern-cove, when: ticket, run: open, goal: Triage, guardrail: ask}","--json"],&[]);
    tick(&live);
    assert_eq!(live.read("look"), "view\nparent\nview\nparent\n");
    let runs = &status(&live)["runs"];
    assert_eq!(runs.as_array().unwrap().len(), 1, "{runs}");
    assert_eq!(runs[0]["status"], "done", "{runs}");
    let id = runs[0]["result"]["session"].as_str().unwrap();
    let prompt = once(&live, &format!("typed-{id}"), "jira:LC-9");
    assert!(
        prompt.contains("jira:LC-9 [site acme]") && prompt.contains("jira:LC-1 [site acme]"),
        "{prompt}"
    );
}
