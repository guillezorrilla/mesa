//! `when: ticket` rules: a rule's tickets new since its baseline, over the views `trackers`
//! read. A ticket already seen is never a trigger again while it stays listed; changes to it are
//! not events.

use serde_json::{Map, Value, json};

use crate::automations::triggers::observations::take_seen;
use crate::automations::triggers::trackers::View;
use crate::tickets::views::same;

/// A `ticket` rule's triggers over the views it watches (its `view`, else every one read): a
/// view not seen before is a baseline that queues nothing; after that each ticket id not seen
/// in any of them triggers once. Kept as `<key>:view:<name>` and `<key>:<id>`, the ids no longer
/// listed dropped. shortcut: a ticket that leaves its views and comes back, or one past a
/// provider's read limit that comes into it, triggers as new; keep ids longer if that bites.
pub fn triggers(
    observations: &mut Map<String, Value>,
    rule: &Value,
    key: &str,
    views: &[View],
    at: &str,
) -> Vec<Value> {
    let seen = take_seen(observations, key);
    let mut triggers = Vec::new();
    let watched = views
        .iter()
        .filter(|w| rule["view"].as_str().is_none_or(|v| same(v, &w.name)));
    for View { name, tickets, .. } in watched {
        let marker = format!("view:{}", name.trim().to_lowercase());
        let based = seen.contains(&marker);
        observations.insert(format!("{key}:{marker}"), json!("seen"));
        for id in tickets.iter().filter_map(|t| t["id"].as_str()) {
            let first = observations
                .insert(format!("{key}:{id}"), json!("seen"))
                .is_none();
            if based && first && !seen.contains(id) {
                triggers.push(json!({"kind": "ticket", "at": at, "value": id, "view": name}));
            }
        }
    }
    triggers
}

#[cfg(test)]
mod tests {
    use super::*;

    fn views(sprint: &[&str], backlog: &[&str]) -> Vec<View> {
        let view = |name: &str, ids: &[&str]| View {
            epics: Some(Vec::new()),
            name: name.into(),
            view: json!({}),
            tickets: ids.iter().map(|id| json!({"id": id})).collect(),
        };
        vec![view("Sprint", sprint), view("Backlog", backlog)]
    }

    #[test]
    fn a_baseline_first_then_each_new_ticket_once() {
        let rule = json!({});
        let mut seen = Map::new();
        let one = views(&["jira:LC-1"], &["jira:LC-2"]);
        assert!(triggers(&mut seen, &rule, "k", &one, "T").is_empty());
        // LC-2 moving between followed views is not new; LC-3 is, once, in the first view it shows.
        let two = views(&["jira:LC-1", "jira:LC-2", "jira:LC-3"], &["jira:LC-3"]);
        let fired = triggers(&mut seen, &rule, "k", &two, "T");
        assert_eq!(
            fired,
            vec![json!({"kind": "ticket", "at": "T", "value": "jira:LC-3", "view": "Sprint"})]
        );
        assert!(triggers(&mut seen, &rule, "k", &two, "T").is_empty());
    }

    #[test]
    fn a_rule_on_one_view_watches_only_it_and_a_new_view_is_a_baseline() {
        let rule = json!({"view": " sprint "});
        let mut seen = Map::new();
        assert!(triggers(&mut seen, &rule, "k", &views(&[], &["github:a/b#1"]), "T").is_empty());
        let fired = triggers(
            &mut seen,
            &rule,
            "k",
            &views(&["github:a/b#1"], &["github:a/b#2"]),
            "T",
        );
        assert_eq!(fired.len(), 1, "{fired:?}");
        assert_eq!(fired[0]["value"], "github:a/b#1");
        // A rule on every view, the Backlog first seen now: its tickets are a baseline.
        let all = json!({});
        let mut seen = Map::new();
        triggers(&mut seen, &all, "k", &views(&["x:1"], &[])[..1], "T");
        assert!(triggers(&mut seen, &all, "k", &views(&["x:1"], &["x:2"]), "T").is_empty());
    }
}
