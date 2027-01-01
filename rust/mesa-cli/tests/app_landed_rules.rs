//! The app cases of the `pr` rules that wait for what lands on a project: a merge, and a release or tag.

use crate::common;

use common::{Live, ago};
use serde_json::{Value, json};

const GH: &str = r#"case "$1 $2" in
  '--version '|'auth status') exit 0 ;;
  'pr list') echo '[]'; exit 0 ;;
  'api graphql') cat "$HOME/merged.json"; exit 0 ;;
esac
exit 97
"#;
const TWG: &str = r#"case "$1 $2 $3 $7" in
  '--version   ') exit 0 ;;
  whoami*) echo '{"data": {"accountId": "me"}}'; exit 0 ;;
  'bitbucket pull-requests query OPEN') echo '[]'; exit 0 ;;
  'bitbucket pull-requests query MERGED') cat "$HOME/merged.json"; exit 0 ;;
esac
exit 97
"#;
/// Its origin is never read: only the tags it says it has.
const GIT: &str = r#"case "$*" in
  *ls-remote*) [ -f "$HOME/no-access" ] && exit 128
    while read -r tag; do printf 'abc\trefs/tags/%s\n' "$tag"; done < "$HOME/tags"; exit 0 ;;
esac
exec /usr/bin/git "$@"
"#;

/// lantern-cove with `origin` at `remote` and one rule on `event`, `more` among its keys.
fn rule(remote: &str, event: &str, more: &str) -> Live {
    let live = Live::new();
    let project = live.home.join("code/lantern-cove");
    live.git(&project, &["remote", "add", "origin", remote]);
    live.tool("gh", GH);
    live.tool("twg", TWG);
    live.tool("git", GIT);
    live.write(
        ".mesa/default/automation-state.yaml",
        "installed: true\nobservations: {}\nruns: []\n",
    );
    let rule = format!(
        "{{name: watch, project: lantern-cove, when: pr, pr: {event}, {more}run: open, goal: Look, guardrail: ask}}"
    );
    live.json(&["automations", "add", &rule, "--json"], &[]);
    live
}

fn at(hours: i64) -> String {
    ago(-hours)
}

/// What the rule ran for so far, once it looked `hours` from now.
fn tick(live: &Live, hours: i64) -> Vec<Value> {
    let clock = at(hours);
    live.json(
        &["automations", "tick", "--json"],
        &[("MESA_TEST_TICK", &clock)],
    );
    let state = live.json(&["automations", "status", "--json"], &[])["data"].clone();
    let runs = state["runs"].as_array().unwrap().iter();
    runs.map(|run| run["trigger"].clone()).collect()
}

#[test]
fn a_merge_after_the_first_look_runs_once_on_github_and_bitbucket() {
    let github = |all: &[(u64, i64)]| {
        let pr = |(n, hours): &(u64, i64)| json!({"number": n, "url": format!("https://github.com/acme/lantern-cove/pull/{n}"), "mergedAt": at(*hours), "baseRefName": "main"});
        let all: Vec<Value> = all.iter().map(pr).collect();
        json!({"data": {"repository": {"pullRequests": {"nodes": all}}}})
    };
    let bitbucket = |all: &[(u64, i64)]| {
        let pr = |(n, hours): &(u64, i64)| json!({"id": n, "links": {"html": {"href": format!("https://bitbucket.org/ws/lantern-cove/pull-requests/{n}")}}, "merged_on": at(*hours), "destination": {"branch": {"name": "main"}}});
        let all: Vec<Value> = all.iter().map(pr).collect();
        json!({"values": all, "hasMore": false})
    };
    type Answer<'a> = &'a dyn Fn(&[(u64, i64)]) -> Value;
    let hosts: [(&str, Answer); 2] = [
        ("https://github.com/acme/lantern-cove.git", &github),
        ("git@bitbucket.org:ws/lantern-cove.git", &bitbucket),
    ];
    for (remote, answer) in hosts {
        let live = rule(remote, "merged", "");
        let look = |all: &[(u64, i64)], hours| {
            live.write("merged.json", &answer(all).to_string());
            tick(&live, hours)
        };
        assert!(look(&[(4, -5)], 0).is_empty(), "{remote}");
        // 3 is old, and only listed now as somebody wrote on it.
        let ran = look(&[(5, 1), (3, -30), (4, -5)], 2);
        assert_eq!(ran.len(), 1, "{ran:?}");
        assert_eq!(
            (&ran[0]["value"], &ran[0]["into"], ran[0].get("branch")),
            (&json!("merged:5"), &json!("main"), None)
        );
        // Out of the list and back in it, it is the same merge.
        assert_eq!(look(&[], 3).len(), 1);
        assert_eq!(look(&[(5, 1)], 4).len(), 1);
    }
}

#[test]
fn a_new_tag_runs_once_and_again_hours_later_then_stops() {
    let live = rule(
        "git@bitbucket.org:ws/lantern-cove.git",
        "released",
        "again: '2,24', ",
    );
    live.write("tags", "v1.0.0\nv0.9.0\n");
    live.write("no-access", "");
    assert!(tick(&live, 0).is_empty());
    std::fs::remove_file(live.home.join("no-access")).unwrap();
    // Without a read there was no first look, so this is it.
    assert!(tick(&live, 1).is_empty());
    live.write("tags", "v1.0.0\nv0.9.0\ncore/v1.1.0\nv1.1.0\n");
    let ran = tick(&live, 2);
    assert_eq!(ran.len(), 1, "{ran:?}");
    assert_eq!(ran[0]["tag"], "core/v1.1.0, v1.1.0");
    assert_eq!(
        ran[0]["url"],
        "https://bitbucket.org/ws/lantern-cove/commits/tag/core%2Fv1.1.0"
    );
    assert_eq!(tick(&live, 3).len(), 1);
    let ran = tick(&live, 5);
    assert_eq!((ran.len(), &ran[1]["look"]), (2, &json!("2 of 3")));
    assert_eq!(tick(&live, 6).len(), 2);
    assert_eq!(tick(&live, 30)[2]["look"], "3 of 3");
    assert_eq!(tick(&live, 90).len(), 3);
}

#[test]
fn only_what_lands_is_looked_at_again() {
    let live = Live::new();
    for (pr, again) in [
        ("opened", "2"),
        ("merged", "8,2"),
        ("merged", "0"),
        ("released", "soon"),
    ] {
        let rule = format!(
            "{{name: r, project: lantern-cove, when: pr, pr: {pr}, again: '{again}', run: open, goal: g, guardrail: ask}}"
        );
        let (code, ..) = live.run(&["automations", "add", &rule, "--json"], "", &[]);
        assert_ne!(code, Some(0), "{pr} {again}");
    }
}

/// A GitHub answer with each pull request merged `hours` from now, in the order given.
fn merged(all: &[(u64, i64)]) -> String {
    let pr = |(n, hours): &(u64, i64)| json!({"number": n, "url": format!("https://github.com/acme/lantern-cove/pull/{n}"), "mergedAt": at(*hours), "baseRefName": "main"});
    let all: Vec<Value> = all.iter().map(pr).collect();
    json!({"data": {"repository": {"pullRequests": {"nodes": all}}}}).to_string()
}

const GITHUB: &str = "https://github.com/acme/lantern-cove.git";

#[test]
fn the_newest_of_two_merges_is_the_one_looked_at_again() {
    let live = rule(GITHUB, "merged", "again: '2', ");
    live.write("merged.json", &merged(&[]));
    tick(&live, 0);
    // Listed by their last change, the newest first.
    live.write("merged.json", &merged(&[(11, 2), (10, 1)]));
    assert_eq!(tick(&live, 3).len(), 2);
    let ran = tick(&live, 6);
    assert_eq!(
        (&ran[2]["look"], &ran[2]["pr"]),
        (&json!("2 of 2"), &json!(11))
    );
}

#[test]
fn a_rule_turned_on_again_runs_for_nothing_that_landed_while_it_was_off() {
    let live = rule(GITHUB, "released", "again: '2', ");
    live.write("tags", "v1.0.0\n");
    tick(&live, 0);
    live.write("tags", "v1.0.0\nv1.1.0\n");
    assert_eq!(tick(&live, 1).len(), 1);
    live.json(&["automations", "disable", "watch", "--json"], &[]);
    live.write("tags", "v1.0.0\nv1.1.0\nv1.2.0\n");
    live.json(&["automations", "enable", "watch", "--json"], &[]);
    // Neither the later look at v1.1.0 nor v1.2.0.
    assert_eq!(tick(&live, 9).len(), 1);
    live.write("tags", "v1.0.0\nv1.1.0\nv1.2.0\nv1.3.0\n");
    assert_eq!(tick(&live, 10)[1]["tag"], "v1.3.0");
}

#[test]
fn tags_that_do_not_read_hold_back_only_their_own_rule() {
    let live = rule(GITHUB, "released", "");
    live.write("no-access", "");
    live.write("merged.json", &merged(&[]));
    let other = "{name: merges, project: lantern-cove, when: pr, pr: merged, run: open, goal: Look, guardrail: ask}";
    live.json(&["automations", "add", other, "--json"], &[]);
    tick(&live, 0);
    live.write("merged.json", &merged(&[(5, 1)]));
    let ran = tick(&live, 2);
    assert_eq!(ran.len(), 1, "{ran:?}");
    assert_eq!(ran[0]["value"], "merged:5");
    let state = live.json(&["automations", "status", "--json"], &[])["data"].clone();
    assert_eq!(
        state["forges"]["lantern-cove"]["unread"],
        json!({"released": "git-tags"})
    );
}
