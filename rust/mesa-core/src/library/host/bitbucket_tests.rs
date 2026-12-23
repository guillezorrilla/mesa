use super::*;
use serde_json::json;

fn rule(kind: &str, pattern: &str) -> Value {
    json!({"kind": kind, "branch_match_kind": "glob", "pattern": pattern, "value": 1, "users": [], "groups": []})
}

#[test]
fn an_approval_is_asked_for_only_where_nothing_gets_around_it() {
    let all = [
        "push",
        "require_approvals_to_merge",
        "enforce_merge_checks",
        "reset_pullrequest_approvals_on_change",
    ];
    let rules = |pattern: &str| all.map(|kind| rule(kind, pattern)).to_vec();
    for pattern in ["main", "*", "**", "ma*"] {
        assert!(asks(&rules(pattern)), "{pattern}");
    }
    for pattern in ["mai", "main2", "release/*", ""] {
        assert!(!asks(&rules(pattern)), "{pattern}");
    }
    for (without, kind) in all.into_iter().enumerate() {
        let mut some = rules("main");
        some.remove(without);
        assert!(!asks(&some), "without {kind}");
    }
    let changed = |n: usize, key: &str, to: Value| {
        let mut rules = rules("main");
        rules[n][key] = to;
        asks(&rules)
    };
    assert!(!changed(0, "users", json!([{"uuid": "{a}"}])));
    assert!(!changed(0, "groups", json!([{"slug": "all"}])));
    assert!(!changed(0, "users", Value::Null));
    assert!(!changed(1, "value", json!(0)));
    assert!(!changed(1, "branch_match_kind", json!("branching_model")));
    // One who may write directly by another rule gets around it too.
    let mut two = rules("main");
    two.push(rule("push", "*"));
    two[4]["users"] = json!([{"uuid": "{a}"}]);
    assert!(!asks(&two));
    two[4]["branch_match_kind"] = json!("branching_model");
    two[4]["pattern"] = json!("");
    assert!(!asks(&two));
}

#[test]
fn only_an_approval_of_what_was_merged_counts() {
    let who = |id: &str| json!({"account_id": id, "uuid": id, "display_name": id});
    let at = |minute: u32| format!("2026-12-22T10:{minute:02}:00.123456+00:00");
    let pull = json!({"id": 4, "title": "Add more", "state": "MERGED", "author": who("ada"),
        "source": {"commit": {"hash": "bbb"}}, "destination": {"branch": {"name": "main"}},
        "merge_commit": {"hash": "0123456789ab"}, "closed_on": at(30),
        "participants": [{"user": who("cy"), "approved": true}, {"user": who("ada"), "approved": true}, {"user": who("bo"), "approved": false}]});
    let update = |minute: u32, hash: &str| json!({"pull_request": {"id": 4}, "update": {"date": at(minute), "author": who("ada"), "source": {"commit": {"hash": hash}}}});
    let yes = |minute: u32, by: &str| json!({"pull_request": {"id": 4}, "approval": {"date": at(minute), "user": who(by)}});
    let by = |events: Vec<Value>| merge(&pull, &events, |n| n.to_string()).unwrap().approvers;
    let pushed = || vec![update(1, "aaa"), update(10, "bbb"), update(12, "bbb")];
    let with = |more: Value| [pushed(), vec![more]].concat();
    assert_eq!(by(with(yes(11, "cy"))), ["cy"]);
    for other in [yes(5, "cy"), yes(40, "cy"), yes(11, "ada"), yes(11, "bo")] {
        assert!(by(with(other.clone())).is_empty(), "{other}");
    }
    assert!(by(vec![yes(11, "cy")]).is_empty());
    let many = (0..EVENTS).map(|_| yes(11, "cy")).collect();
    assert!(by([pushed(), many].concat()).is_empty());
    // Who pushed the merged text to another's branch does not approve it.
    let mut pushed_by_cy = pushed();
    pushed_by_cy[1]["update"]["author"] = who("cy");
    assert!(by([pushed_by_cy.clone(), vec![yes(11, "cy")]].concat()).is_empty());
    pushed_by_cy[1]["update"]["author"] = Value::Null;
    assert!(by([pushed_by_cy, vec![yes(11, "cy")]].concat()).is_empty());
    let mut elsewhere = pull.clone();
    elsewhere["destination"]["branch"]["name"] = json!("next");
    assert!(merge(&elsewhere, &[], |n| n.to_string()).is_none());
    let mut short = pull.clone();
    short["merge_commit"]["hash"] = json!("");
    assert!(merge(&short, &[], |n| n.to_string()).is_none());
}
