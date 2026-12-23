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

fn who(id: &str) -> Value {
    json!({"account_id": id, "uuid": format!("{{{id}}}"), "display_name": id})
}

fn at(minute: u32) -> String {
    format!("2026-12-22T10:{minute:02}:00.123456+00:00")
}

/// Pull request 4 as twg gives a merged one: it says who merged it and not when.
fn pull() -> Value {
    json!({"id": 4, "title": "Add more", "state": "MERGED", "author": who("ada"), "closed_by": who("ada"),
        "created_on": at(1), "updated_on": at(31),
        "source": {"commit": {"hash": "bbb"}}, "destination": {"branch": {"name": "main"}},
        "merge_commit": {"hash": "0123456789ab"},
        "participants": [{"user": who("cy"), "approved": true}, {"user": who("ada"), "approved": true}, {"user": who("bo"), "approved": false}]})
}

fn update(minute: u32, hash: &str) -> Value {
    json!({"pull_request": {"id": 4}, "update": {"date": at(minute), "state": "OPEN", "author": who("ada"), "source": {"commit": {"hash": hash}}}})
}

fn merged(minute: u32) -> Value {
    let mut merged = update(minute, "bbb");
    merged["update"]["state"] = json!("MERGED");
    merged
}

fn yes(minute: u32, by: &str) -> Value {
    json!({"pull_request": {"id": 4}, "approval": {"date": at(minute), "user": who(by)}})
}

/// Pushed twice, the second time at minute 10, and merged at minute 30, with `more`.
fn with(more: &[Value]) -> Vec<Value> {
    let all = [
        update(1, "aaa"),
        update(10, "bbb"),
        update(12, "bbb"),
        merged(30),
    ];
    [&all[..], more].concat()
}

fn by(pull: &Value, events: &[Value]) -> Vec<String> {
    let merge = merge(pull, events, |n| n.to_string());
    merge.unwrap().approvers
}

#[test]
fn only_an_approval_of_what_was_merged_counts() {
    assert_eq!(by(&pull(), &with(&[yes(11, "cy")])), ["cy"]);
    // One of the older text, given again after the last commit.
    assert_eq!(by(&pull(), &with(&[yes(5, "cy"), yes(11, "cy")])), ["cy"]);
    for (why, more) in [
        ("before the last commit", vec![yes(5, "cy")]),
        ("in the second of the last commit", vec![yes(10, "cy")]),
        ("after the merge", vec![yes(40, "cy")]),
        ("in the second of the merge", vec![yes(30, "cy")]),
        (
            "taken away, and given again after the merge",
            vec![yes(11, "cy"), yes(40, "cy")],
        ),
        ("the author's own", vec![yes(11, "ada")]),
        ("taken away", vec![yes(11, "bo")]),
    ] {
        assert!(by(&pull(), &with(&more)).is_empty(), "{why}");
    }
    let mut elsewhere = pull();
    elsewhere["destination"]["branch"]["name"] = json!("next");
    assert!(merge(&elsewhere, &[], |n| n.to_string()).is_none());
    let mut short = pull();
    short["merge_commit"]["hash"] = json!("");
    assert!(merge(&short, &[], |n| n.to_string()).is_none());
}

#[test]
fn nobody_is_named_when_it_is_not_known_when_it_was_merged() {
    let mut events = with(&[yes(11, "cy")]);
    events.remove(3);
    assert!(by(&pull(), &events).is_empty(), "no merge in the log");
    let mut undated = merged(30);
    undated["update"]["date"] = json!("yesterday");
    events.push(undated);
    assert!(by(&pull(), &events).is_empty(), "a merge without a moment");
    // A change of its title after the merge says MERGED too, and is not the merge.
    events.push(merged(50));
    events.push(yes(40, "cy"));
    assert!(by(&pull(), &events).is_empty(), "only a later one is dated");
    assert!(by(&pull(), &with(&[merged(50), yes(40, "cy")])).is_empty());
    assert_eq!(by(&pull(), &with(&[merged(50), yes(11, "cy")])), ["cy"]);
}

#[test]
fn nobody_is_named_when_it_is_not_known_who_pushed_what() {
    assert!(by(&pull(), &[merged(30), yes(11, "cy")]).is_empty());
    let many = vec![yes(11, "cy"); EVENTS];
    assert!(by(&pull(), &with(&many)).is_empty(), "not the whole log");
    // Who pushed the merged text to another's branch does not approve it.
    let pushed_by = |who: Value| {
        let mut events = with(&[yes(11, "cy")]);
        events[1]["update"]["author"] = who;
        by(&pull(), &events)
    };
    assert_eq!(pushed_by(who("di")), ["cy"]);
    assert!(pushed_by(who("cy")).is_empty());
    assert!(pushed_by(Value::Null).is_empty());
    // Nor when somebody is written with one of their two ids alone.
    assert!(pushed_by(json!({"uuid": "{cy}", "display_name": "cy"})).is_empty());
    // Nor when the branch went to another commit and back since they pushed it.
    let mut back = vec![update(5, "bbb"), update(10, "ccc"), update(20, "bbb")];
    back[0]["update"]["author"] = who("cy");
    back.extend([yes(25, "cy"), merged(30)]);
    assert!(by(&pull(), &back).is_empty());
    back[0]["update"]["author"] = who("di");
    assert_eq!(by(&pull(), &back), ["cy"]);
    let mut nobodys = pull();
    nobodys["author"] = Value::Null;
    assert!(by(&nobodys, &with(&[yes(11, "cy")])).is_empty());
    // One that does not read may be another commit after the approval.
    for (key, to) in [
        ("date", json!(null)),
        ("source", json!(null)),
        ("state", json!(null)),
    ] {
        let mut unread = update(20, "ccc");
        unread["update"][key] = to;
        let more = [yes(11, "cy"), unread, update(21, "bbb")];
        assert!(by(&pull(), &with(&more)).is_empty(), "{key}");
    }
    let mut whose = update(20, "ccc");
    whose["pull_request"] = json!(null);
    assert!(by(&pull(), &with(&[yes(11, "cy"), whose])).is_empty());
}
