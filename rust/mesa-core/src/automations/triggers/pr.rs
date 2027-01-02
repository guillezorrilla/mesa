//! `when: pr` rules: a rule's new pull request events since its baseline, over the events
//! `forges` read.

use serde_json::{Map, Value, json};

use crate::automations::triggers::landed::recent;
use crate::automations::triggers::limits;
use crate::automations::triggers::observations::take_seen;
use crate::shared::formats::schema::{iso_ms, iso_offset_ms};

/// A `pr` rule's triggers: with no baseline under `key` yet, the events of its kind are only
/// recorded; after that each new one triggers once. Kept as `<key>:<id>`, the ids of pull
/// requests no longer open dropped. shortcut: an open pull request past gh's 100 or twg's 50 drops
/// out of the read and its events fire again if it comes back; page the reads if a project gets there.
/// An event that says `when` it was is old when that is before the rule's first look, and its id is kept
/// while it is news, as the read lists only what changed last. One outside the rule's limits is seen and
/// starts nothing. An `unsure` conflict is none: what was known of it stays, and at the first look, where it
/// may be an old one, it counts as seen.
pub fn triggers(
    observations: &mut Map<String, Value>,
    rule: &Value,
    key: &str,
    events: &[Value],
    at: &str,
) -> Vec<Value> {
    let since = observations.get(key).cloned();
    let baseline = since.is_some();
    let since = since.as_ref().and_then(Value::as_str).and_then(iso_ms);
    let prefix = format!("{key}:");
    let dated = observations.iter();
    let dated = dated.filter(|(k, at)| k.starts_with(&prefix) && at.as_str().is_some_and(recent));
    let dated: Vec<(String, Value)> = dated.map(|(k, at)| (k.clone(), at.clone())).collect();
    let seen = take_seen(observations, key);
    observations.extend(dated);
    if !baseline {
        observations.insert(key.to_owned(), json!(at));
    }
    let mut triggers = Vec::new();
    for e in events.iter().filter(|e| e["event"] == rule["pr"]) {
        let id = e["id"].as_str().unwrap_or_default();
        let within = limits::within(rule, &e["pull"]);
        // A label often comes after the pull request opened, so that one is looked at again.
        let later = e["unsure"] == true || (!within && e["event"] == "opened");
        if later && baseline && !seen.contains(id) {
            continue;
        }
        let when = e.get("when").cloned().unwrap_or(json!("seen"));
        let old = when.as_str().and_then(iso_offset_ms) < since && e.get("when").is_some();
        observations.insert(format!("{key}:{id}"), when);
        if baseline && !old && within && !seen.contains(id) {
            let mut t = json!({"kind": "pr", "at": at, "value": id});
            for (k, v) in e.as_object().into_iter().flatten() {
                if !["id", "when", "pull", "unsure"].contains(&k.as_str()) {
                    t[k] = v.clone();
                }
            }
            let when = e["when"].as_str().and_then(iso_offset_ms);
            triggers.push((when, t));
        }
    }
    // The newest last, as `again` follows it; a forge lists merges by their last change.
    triggers.sort_by_key(|(when, _)| *when);
    let mut triggers = one_release(triggers.into_iter().map(|(_, t)| t).collect());
    let look = again(observations, rule, key, triggers.last(), at);
    triggers.extend(look);
    triggers
}

/// Forgets what the rule under `key` saw and follows, so it takes a first look again.
pub(crate) fn forget(observations: &mut Map<String, Value>, key: &str) {
    take_seen(observations, key);
    observations.shift_remove(key);
    observations.shift_remove(&format!("{key} again"));
}

/// Tags that came together are one release: a repository can tag each of its packages.
fn one_release(mut triggers: Vec<Value>) -> Vec<Value> {
    const NAMED: usize = 10;
    if triggers.len() < 2 || triggers[0]["event"] != "released" {
        return triggers;
    }
    let tags: Vec<&str> = triggers.iter().filter_map(|t| t["tag"].as_str()).collect();
    let mut names = tags[..tags.len().min(NAMED)].join(", ");
    if tags.len() > NAMED {
        names.push_str(&format!(" and {} more", tags.len() - NAMED));
    }
    let mut first = triggers.swap_remove(0);
    first["tag"] = json!(names);
    vec![first]
}

/// The rule's next look at the newest event it ran for, once one is due: `again` has the hours after
/// the event, and the looks end with the last. Looks the Mac slept through are one. A `new` event takes
/// the place of the one before it.
fn again(
    observations: &mut Map<String, Value>,
    rule: &Value,
    key: &str,
    new: Option<&Value>,
    at: &str,
) -> Option<Value> {
    let hours = crate::automations::rules::again_hours(rule);
    if hours.is_empty() {
        return None;
    }
    // Not under `<key>:`, where the ids are.
    let kept = format!("{key} again");
    if let Some(new) = new {
        let first = json!({"trigger": new, "done": 0});
        observations.insert(kept, json!(first.to_string()));
        return None;
    }
    let was = observations.get(&kept)?.as_str()?;
    let mut was: Value = serde_json::from_str(was).ok()?;
    let after = iso_ms(at)? - iso_ms(was["trigger"]["at"].as_str()?)?;
    let due = hours.iter().filter(|h| after >= **h * 3_600_000).count();
    if due as u64 <= was["done"].as_u64()? {
        return None;
    }
    let mut look = was["trigger"].clone();
    look["at"] = json!(at);
    look["look"] = json!(format!("{} of {}", due + 1, hours.len() + 1));
    if due == hours.len() {
        observations.shift_remove(&kept);
    } else {
        was["done"] = json!(due);
        observations.insert(kept, json!(was.to_string()));
    }
    Some(look)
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

    /// What a rule on `event` within `limits` fires for at each look, of pull request 7 alone.
    fn looks(rule: Value, each: &[Value]) -> Vec<usize> {
        let mut seen = Map::new();
        let mut look = |e: &Value| {
            let mut e = e.clone();
            e["id"] = json!("7");
            e["event"] = rule["pr"].clone();
            let events = Vec::from_iter((e["none"] != true).then_some(e));
            triggers(&mut seen, &rule, "k", &events, "T").len()
        };
        each.iter().map(&mut look).collect()
    }

    #[test]
    fn a_conflict_fires_each_time_it_comes_and_never_while_unsure() {
        let (none, yes, unsure) = (json!({"none": true}), json!({}), json!({"unsure": true}));
        let rule = || json!({"pr": "conflicted"});
        let fired = |each: &[&Value]| {
            looks(
                rule(),
                &each.iter().map(|e| (*e).clone()).collect::<Vec<_>>(),
            )
        };
        assert_eq!(fired(&[&yes, &yes, &none, &yes, &yes]), [0, 0, 0, 1, 0]);
        // Not known at the first look, it may have been there already.
        assert_eq!(
            fired(&[&unsure, &yes, &none, &unsure, &yes]),
            [0, 0, 0, 0, 1]
        );
        // A push makes the host think again of a conflict that stays.
        assert_eq!(fired(&[&none, &yes, &unsure, &yes]), [0, 1, 0, 0]);
    }

    #[test]
    fn only_what_is_within_the_limits_fires() {
        let pull = |label: &str| json!({"pull": {"labels": [label]}});
        let fired = |pr: &str, each: &[Value]| looks(json!({"pr": pr, "label": "tide"}), each);
        let none = json!({"none": true});
        let late = [none, pull("moss"), pull("tide"), pull("tide")];
        assert_eq!(fired("opened", &late), [0, 0, 1, 0]);
        assert_eq!(fired("conflicted", &late), [0, 0, 0, 0]);
        // One that was open before the rule is not new with its label.
        assert_eq!(fired("opened", &[pull("moss"), pull("tide")]), [0, 0]);
    }
}
