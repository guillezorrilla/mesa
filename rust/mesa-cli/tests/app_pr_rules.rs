//! The app cases of the `pr` rules that wait for a conflict, and of the limits of any: author, label and
//! target branch.

use crate::common;

use common::Live;
use common::bots::refused;
use serde_json::{Value, json};

const GITHUB: &str = "https://github.com/acme/lantern-cove.git";
const BITBUCKET: &str = "https://bitbucket.org/kelp/lantern-cove.git";

const GH: &str = r#"case "$1 $2" in
  '--version '|'auth status') exit 0 ;;
  'pr list') cat "$HOME/prs.json"; exit 0 ;;
esac
exit 97
"#;
/// Pull request 4 is open, and conflicts when `conflicts.json` names a file; without one twg does not say.
const TWG: &str = r#"case "$*" in
  '--version'*) exit 0 ;;
  'whoami'*) echo '{"data": {"accountId": "me"}}' ;;
  'bitbucket pull-requests query '*) cat "$HOME/prs.json" ;;
  'bitbucket pull-requests get 4 '*) cat "$HOME/pr.json" ;;
  'bitbucket pull-requests diffstat 4 '*) echo '[]' ;;
  'bitbucket pull-requests conflicts 4 '*) echo asked >> "$HOME/conflicts-asked"; cat "$HOME/conflicts.json" ;;
  'bitbucket repo query '*) echo '[]' ;;
  *) exit 97 ;;
esac
"#;

/// lantern-cove with `origin` at `remote` and the scheduler marked installed.
fn on(remote: &str) -> Live {
    let live = Live::new();
    let project = live.home.join("code/lantern-cove");
    live.git(&project, &["remote", "add", "origin", remote]);
    live.tool("gh", GH);
    live.tool("twg", TWG);
    common::bots::scheduled(&live);
    live
}

/// A rule on `event` with `more` among its keys, as `automations add` takes it.
fn rule(event: &str, more: &str) -> String {
    format!(
        "{{name: watch, project: lantern-cove, when: pr, pr: {event}, {more}run: open, goal: Look, guardrail: ask}}"
    )
}

fn add(live: &Live, rule: &str) {
    live.json(&["automations", "add", rule, "--json"], &[]);
}

/// The events the rules ran for so far, once they looked again.
fn tick(live: &Live) -> Vec<String> {
    live.json(&["automations", "tick", "--json"], &[]);
    let state = live.json(&["automations", "status", "--json"], &[])["data"].clone();
    let runs = state["runs"].as_array().unwrap().iter();
    let value = |run: &Value| run["trigger"]["value"].as_str().unwrap().to_owned();
    runs.map(value).collect()
}

/// A GitHub pull request `n` by `author` with `label`, as `gh pr list` has it.
fn pr(n: u64, mergeable: &str, author: &str, label: &str) -> Value {
    json!({"number": n, "url": format!("https://github.com/acme/lantern-cove/pull/{n}"), "headRefName": "feat/tide",
        "isCrossRepository": n == 99, "mergeable": mergeable, "author": {"login": author},
        "labels": [{"name": label}], "baseRefName": "main", "statusCheckRollup": [], "reviews": [], "comments": []})
}

#[test]
fn a_github_pull_request_starts_the_rule_each_time_it_gets_conflicts() {
    let live = on(GITHUB);
    add(&live, &rule("conflicted", ""));
    let look = |seven: &str, eight: &str| {
        let prs = [(7, seven), (8, eight), (99, "CONFLICTING")];
        let prs = prs.map(|(n, mergeable)| pr(n, mergeable, "rosa", "tide"));
        live.write("prs.json", &json!(prs).to_string());
        tick(&live)
    };
    let (none, yes, unknown) = ("MERGEABLE", "CONFLICTING", "UNKNOWN");
    assert!(look(yes, none).is_empty());
    assert!(look(yes, unknown).is_empty());
    assert_eq!(look(yes, yes), ["conflicted:8"]);
    assert_eq!(look(unknown, unknown).len(), 1);
    assert_eq!(look(yes, yes).len(), 1);
    assert_eq!(look(none, yes).len(), 1);
    let ran = look(yes, yes);
    assert_eq!(ran.len(), 2, "{ran:?}");
    assert!(ran.contains(&"conflicted:7".to_owned()));
    // One that comes while the rule is off is no news when it is on again.
    look(none, yes);
    live.json(&["automations", "disable", "watch", "--json"], &[]);
    live.json(&["automations", "enable", "watch", "--json"], &[]);
    assert_eq!(look(yes, yes).len(), 2);
}

#[test]
fn a_bitbucket_pull_request_starts_the_rule_once_its_conflicts_are_known() {
    let live = on(BITBUCKET);
    let look = |moved: u32, conflicts: Option<&str>| {
        let who = json!({"uuid": "{r1}", "account_id": "r1", "display_name": "Rosa Tide"});
        let pr = json!({"id": 4, "title": "Tides", "state": "OPEN", "author": who, "reviewers": [], "participants": [],
            "updated_on": format!("2026-01-02T09:00:0{moved}Z"), "comment_count": 0, "_comments": [], "_statuses": [], "_commits": [],
            "links": {"html": {"href": "https://bitbucket.org/kelp/lantern-cove/pull-requests/4"}},
            "source": {"branch": {"name": "feat/tide"}, "commit": {"hash": "abc"}}, "destination": {"branch": {"name": "main"}}});
        live.write("prs.json", &json!([pr]).to_string());
        live.write("pr.json", &pr.to_string());
        let _ = std::fs::remove_file(live.home.join("conflicts.json"));
        if let Some(conflicts) = conflicts {
            live.write("conflicts.json", conflicts);
        }
        tick(&live)
    };
    let some = Some(r#"[{"path": "src/tide.rs"}]"#);
    // Nobody waits for conflicts, so nobody asks for them.
    add(&live, &rule("opened", "author: rosa tide, into: main, "));
    assert!(look(1, some).is_empty());
    assert!(!live.home.join("conflicts-asked").exists());
    add(&live, &rule("conflicted", "").replace("watch", "clash"));
    assert!(look(2, Some("[]")).is_empty());
    assert!(look(3, None).is_empty());
    assert_eq!(look(4, some), ["conflicted:4"]);
    assert_eq!(look(5, some).len(), 1);
    // Nothing moved: what was read a moment ago is not asked again.
    let asked = live.read("conflicts-asked");
    assert_eq!(look(5, some).len(), 1);
    assert_eq!(live.read("conflicts-asked"), asked);

    let label = rule("opened", "label: urgent, ").replace("watch", "labelled");
    let (code, why) = refused(&live, &["automations", "add", &label], &[]);
    assert!(
        code == "usage" && why.contains("no labels"),
        "{code}: {why}"
    );
    let pulls = [
        "automations",
        "pulls",
        "lantern-cove",
        "--author",
        "Ann Reef",
        "--json",
    ];
    let pulls = live.json(&pulls, &[])["data"].clone();
    assert_eq!(
        (
            &pulls["hasLabels"],
            &pulls["open"],
            &pulls["matches"],
            &pulls["authors"]
        ),
        (&json!(false), &json!(1), &json!(0), &json!(["Rosa Tide"]))
    );
}

#[test]
fn a_rule_starts_only_within_its_limits() {
    let live = on(GITHUB);
    let list = |prs: &[Value]| live.write("prs.json", &json!(prs).to_string());
    list(&[]);
    add(
        &live,
        &rule("opened", "author: Rosa, label: urgent, into: main, "),
    );
    assert!(tick(&live).is_empty());
    let none = "MERGEABLE";
    list(&[
        pr(1, none, "ann", "urgent"),
        pr(2, none, "rosa", "moss"),
        pr(3, none, "rosa", "Urgent"),
    ]);
    assert_eq!(tick(&live), ["opened:3"]);
    // It gets its label later, as most do.
    list(&[pr(2, none, "rosa", "urgent"), pr(3, none, "rosa", "moss")]);
    let ran = tick(&live);
    assert!(
        ran.len() == 2 && ran.contains(&"opened:2".to_owned()),
        "{ran:?}"
    );

    let pulls = |more: &[&str]| {
        let args = [&["automations", "pulls", "lantern-cove"], more, &["--json"]].concat();
        live.json(&args, &[])["data"].clone()
    };
    let all = pulls(&[]);
    assert_eq!(
        (
            &all["matches"],
            &all["labels"],
            &all["targets"],
            &all["hasLabels"]
        ),
        (
            &json!(2),
            &json!(["moss", "urgent"]),
            &json!(["main"]),
            &json!(true)
        )
    );
    assert_eq!(pulls(&["--label", "moss", "--into", "next"])["matches"], 0);

    // A fork's starts no rule, and a full list may not be all there is.
    let mut many: Vec<Value> = (1..100).map(|n| pr(n + 100, none, "ann", "moss")).collect();
    many.push(pr(99, none, "rosa", "moss"));
    list(&many);
    let full = pulls(&["--author", "rosa"]);
    assert_eq!(
        (&full["matches"], &full["open"], &full["more"]),
        (&json!(0), &json!(99), &json!(true))
    );

    let (_, why) = refused(
        &live,
        &["automations", "add", &rule("released", "into: main, ")],
        &[],
    );
    assert!(why.contains("release"), "{why}");
}
