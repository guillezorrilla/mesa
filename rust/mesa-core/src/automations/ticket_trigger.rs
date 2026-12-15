//! `when: ticket` rules: each project's followed ticket views read through its tracker as
//! `mesa tickets` reads them, and a rule's tickets new since its baseline. A ticket already seen
//! is never a trigger again while it stays listed; changes to it are not events.

use std::collections::HashSet;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::sources::fetch::Sources;
use crate::tickets::views::{followed, same, tracker_of};

/// One project's tracker for this tick: its state, as `automations status` reports it under
/// `trackers`, and each followed view's ticket ids when every view read.
pub struct Tracker {
    pub project: String,
    pub state: Value,
    pub views: Option<Vec<ViewIds>>,
}

/// A followed view's name and the ids of the tickets it lists.
pub type ViewIds = (String, Vec<String>);

/// The project's tracker and the followed views it reads, as `tickets.list` takes them.
pub fn views_of(tickets: &Value, project: &str) -> (Option<String>, Vec<Value>) {
    let tracker = tracker_of(tickets, project);
    let views = followed(tickets, project)
        .into_iter()
        .filter(|v| v["provider"].as_str() == tracker.as_deref())
        .collect();
    (tracker, views)
}

/// The tracker of each project an enabled `ticket` rule names, read once per tick.
pub fn trackers(call: &Call, enabled: &[&Value]) -> Vec<Tracker> {
    let mut projects: Vec<&str> = Vec::new();
    for rule in enabled.iter().filter(|r| r["when"] == "ticket") {
        if let Some(p) = rule["project"].as_str()
            && !projects.contains(&p)
        {
            projects.push(p);
        }
    }
    if projects.is_empty() {
        return Vec::new();
    }
    let tickets = crate::tickets::views::loaded(call);
    let src = Sources::of(call);
    projects
        .into_iter()
        .map(|project| {
            let (state, views) = match (&tickets, &src) {
                (Ok(tickets), Some(src)) => read(src, tickets, project),
                (Err(f), _) => (unavailable(None, &f.message), None),
                (_, None) => (unavailable(None, UNREAD), None),
            };
            Tracker {
                project: project.to_owned(),
                state,
                views,
            }
        })
        .collect()
}

const UNREAD: &str = "the ticket provider could not be read";

fn unavailable(provider: Option<&str>, reason: &str) -> Value {
    json!({"provider": provider, "state": "unavailable", "reason": reason})
}

/// One project's tracker state and, when every followed view reads, their ticket ids.
fn read(src: &Sources, tickets: &Value, project: &str) -> (Value, Option<Vec<ViewIds>>) {
    let (tracker, views) = views_of(tickets, project);
    let Some(tracker) = tracker.clone().filter(|_| !views.is_empty()) else {
        let reason = format!("{project} follows no ticket view; see mesa tickets follow");
        return (
            json!({"provider": tracker, "state": "no-views", "reason": reason}),
            None,
        );
    };
    let provider = Some(tracker.as_str());
    let source = crate::tickets::service::source_of(&tracker);
    let not_connected = |reason: &str| json!({"provider": tracker, "state": "not-connected", "reason": reason, "connect": source});
    match src.sites(source) {
        None => return (unavailable(provider, UNREAD), None),
        Some(Err(f)) => return (unavailable(provider, &f.message), None),
        Some(Ok(sites)) if sites.as_ref().is_none_or(|s| s.is_empty()) => {
            let reason = crate::sources::fetch::not_connected(source).message;
            return (not_connected(&reason), None);
        }
        Some(Ok(_)) => {}
    }
    let mut read = Vec::new();
    for view in &views {
        let listed = match crate::tickets::service::provider_read(src, view) {
            None => return (unavailable(provider, UNREAD), None),
            Some(Err(f))
                if f.details
                    .as_ref()
                    .is_some_and(|d| d.get("connect").is_some()) =>
            {
                return (not_connected(&f.message), None);
            }
            Some(Err(f)) => return (unavailable(provider, &f.message), None),
            Some(Ok(listed)) => listed,
        };
        let ids = listed["tickets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t["key"].as_str().map(|k| format!("{tracker}:{k}")))
            .collect();
        read.push((view["name"].as_str().unwrap_or_default().to_owned(), ids));
    }
    (json!({"provider": tracker, "state": "ready"}), Some(read))
}

/// A `ticket` rule's triggers over the views it watches (its `view`, else every one read): a
/// view not seen before is a baseline that queues nothing; after that each ticket id not seen
/// in any of them triggers once. Kept as `<key>:view:<name>` and `<key>:<id>`, the ids no longer
/// listed dropped. shortcut: a ticket that leaves its views and comes back, or one past a
/// provider's read limit that comes into it, triggers as new; keep ids longer if that bites.
pub fn triggers(
    observations: &mut Map<String, Value>,
    rule: &Value,
    key: &str,
    views: &[ViewIds],
    at: &str,
) -> Vec<Value> {
    let prefix = format!("{key}:");
    let seen: HashSet<String> = observations
        .keys()
        .filter_map(|k| k.strip_prefix(&prefix).map(str::to_owned))
        .collect();
    observations.retain(|k, _| !k.starts_with(&prefix));
    let mut triggers = Vec::new();
    let watched = views
        .iter()
        .filter(|(name, _)| rule["view"].as_str().is_none_or(|v| same(v, name)));
    for (name, ids) in watched {
        let marker = format!("view:{}", name.trim().to_lowercase());
        let based = seen.contains(&marker);
        observations.insert(format!("{prefix}{marker}"), json!("seen"));
        for id in ids {
            let first = observations
                .insert(format!("{prefix}{id}"), json!("seen"))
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

    fn views(sprint: &[&str], backlog: &[&str]) -> Vec<ViewIds> {
        let ids = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect();
        vec![
            ("Sprint".into(), ids(sprint)),
            ("Backlog".into(), ids(backlog)),
        ]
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
