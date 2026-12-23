//! `when: pr` rules: a rule's new pull request events since its baseline, over the events
//! `forges` read.

use serde_json::{Map, Value, json};

use crate::automations::triggers::observations::take_seen;

/// A `pr` rule's triggers: with no baseline under `key` yet, the events of its kind are only
/// recorded; after that each new one triggers once. Kept as `<key>:<id>`, the ids of pull
/// requests no longer open dropped. shortcut: an open pull request past gh's 100 or twg's 50 drops
/// out of the read and its events fire again if it comes back; page the reads if a project gets there.
pub fn triggers(
    observations: &mut Map<String, Value>,
    rule: &Value,
    key: &str,
    events: &[Value],
    at: &str,
) -> Vec<Value> {
    let baseline = observations.contains_key(key);
    let seen = take_seen(observations, key);
    observations.insert(key.to_owned(), json!("pr"));
    let mut triggers = Vec::new();
    for e in events.iter().filter(|e| e["event"] == rule["pr"]) {
        let id = e["id"].as_str().unwrap_or_default();
        observations.insert(format!("{key}:{id}"), json!("seen"));
        if baseline && !seen.contains(id) {
            let mut t = json!({"kind": "pr", "at": at, "value": id});
            for (k, v) in e.as_object().into_iter().flatten() {
                if k != "id" {
                    t[k] = v.clone();
                }
            }
            triggers.push(t);
        }
    }
    triggers
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::automations::triggers::forges::{PrRef, event};

    #[test]
    fn a_baseline_first_then_each_new_event_once() {
        let rule = json!({"pr": "comment"});
        let url = json!("https://github.com/acme/web/pull/7");
        let on = PrRef {
            number: 7.0,
            url: &url,
            branch: "fix-tide",
        };
        let ev = |kind: &str, what: &str| Value::from(event(kind, &on, what.into(), url.clone()));
        let one = vec![ev("opened", ""), ev("comment", "c1")];
        let mut seen = Map::new();
        assert!(triggers(&mut seen, &rule, "k", &one, "T").is_empty());
        let mut two = one.clone();
        two.push(ev("comment", "c2"));
        let fired = triggers(&mut seen, &rule, "k", &two, "T");
        assert_eq!(
            fired,
            vec![
                json!({"kind": "pr", "at": "T", "value": "comment:7:c2", "pr": 7, "event": "comment", "url": url, "prUrl": url, "branch": "fix-tide"})
            ]
        );
        assert!(triggers(&mut seen, &rule, "k", &two, "T").is_empty());
        assert_eq!(seen.len(), 3);
    }
}
