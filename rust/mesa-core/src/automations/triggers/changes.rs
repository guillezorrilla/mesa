//! One scheduled batch of changed tickets. Keep only revisions locally, never ticket bodies.
use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::trackers::View;
use crate::shared::formats::js_json::str_of;

const LIMIT: usize = 10;

pub(crate) const ORIGINAL: &str = "0 9 * * *";

/// Older ledgers stored just the next timestamp, always for the daily check.
fn timing(next: &Value) -> (&str, &str) {
    let text = next.as_str().unwrap_or_default();
    text.split_once('|').unwrap_or((text, ORIGINAL))
}

pub(crate) fn due(next: &Value, schedule: &str, now: i64) -> bool {
    let (at, previous) = timing(next);
    previous != schedule
        || crate::shared::formats::schema::iso_ms(at).is_none_or(|time| now >= time)
}

/// Recalculate a changed schedule without draining queued revisions before its first occurrence.
pub(crate) fn advance(seen: &mut Map<String, Value>, key: &str, schedule: &str, now: i64) -> bool {
    let previous = seen.get(key);
    if previous.is_some_and(|value| !due(value, schedule, now)) {
        return false;
    }
    let check = previous.is_none_or(|value| timing(value).1 == schedule);
    let next = crate::automations::cron::next(schedule, now);
    // A leap day may be beyond the one-year search window. Retry tomorrow without running it.
    let at = crate::shared::state::iso(next.unwrap_or(now + 86_400_000));
    let stored = if schedule == ORIGINAL {
        at
    } else {
        format!("{at}|{schedule}")
    };
    seen.insert(key.to_owned(), Value::String(stored));
    check && next.is_some()
}

pub(crate) fn batch(
    seen: &mut Map<String, Value>,
    key: &str,
    views: &[View],
    followed: Option<&str>,
    at: &str,
) -> Vec<Value> {
    let mut current = BTreeMap::new();
    for view in views
        .iter()
        .filter(|v| followed.is_none_or(|name| crate::tickets::views::same(name, &v.name)))
    {
        // A failed epic lookup must not discard the last successful baseline.
        let Some(epics) = &view.epics else {
            return Vec::new();
        };
        for ticket in view.tickets.iter().chain(epics) {
            let site = view.view["site"].as_str();
            let id = str_of(ticket, "id");
            let label = match site {
                Some(site) => format!("{id} [site {site}]"),
                None => id.to_owned(),
            };
            current.insert(label, (site, ticket));
        }
    }
    let prefix = format!("{key}:");
    let mut changed = Vec::new();
    for (id, (_, ticket)) in &current {
        let entry = format!("{prefix}{id}");
        let stamp = json!([
            ticket["activity"]["updated"],
            ticket["place"]["epic"]["id"],
            ticket["status"],
            ticket["summary"]
        ]);
        let stamp = json!(crate::shared::hash::sha256(stamp.to_string().as_bytes()));
        if let Some(old) = seen.get(&entry).filter(|old| **old != stamp) {
            // Oldest outstanding changes go first, even if the same tickets change every day.
            let since = old
                .as_str()
                .and_then(|s| s.strip_prefix("waiting:"))
                .unwrap_or(at);
            changed.push((since.to_owned(), id.as_str(), stamp));
        } else {
            seen.insert(entry, stamp);
        }
    }
    changed.sort_by(|a, b| a.0.cmp(&b.0));
    let deferred = changed.len().saturating_sub(LIMIT);
    let mut ids = Vec::new();
    for (since, id, stamp) in changed {
        let entry = format!("{prefix}{id}");
        if ids.len() < LIMIT {
            ids.push(id);
            seen.insert(entry, stamp);
        } else {
            seen.insert(entry, json!(format!("waiting:{since}")));
        }
    }
    seen.retain(|k, _| {
        k.strip_prefix(&prefix)
            .is_none_or(|id| current.contains_key(id))
    });
    if ids.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    for id in &ids {
        let (site, ticket) = current[*id];
        let parent = ticket["place"]["epic"]["id"].as_str();
        let group = parent.unwrap_or_else(|| str_of(ticket, "key"));
        let siblings: Vec<_> = current
            .iter()
            .filter_map(|(other, (other_site, t))| {
                (site == *other_site && other != *id && t["place"]["epic"]["id"] == group)
                    .then_some(other.as_str())
            })
            .take(5)
            .collect();
        let mut line = (*id).to_owned();
        if let Some(parent) = parent {
            line.push_str(&format!(" (epic {parent})"));
        }
        if !siblings.is_empty() {
            line.push_str(&format!("; related: {}", siblings.join(", ")));
        }
        lines.push(line);
    }
    if deferred > 0 {
        lines.push(format!("{deferred} more changes left for the next check."));
    }
    let excerpt =
        crate::shared::text::untrusted::short(&lines.join("\n"), 2000).unwrap_or_default();
    vec![json!({"kind": "ticket", "at": at, "value": ids.join(", "), "excerpt": excerpt})]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rescheduling_keeps_pending_revisions_and_skips_impossible_dates() {
        let mut seen = Map::new();
        let now = 1_800_000_000_000;
        seen.insert("k".into(), json!(crate::shared::state::iso(now + 3600000)));
        seen.insert("k:LC-1".into(), json!("waiting:earlier"));
        assert!(!advance(&mut seen, "k", "* * * * *", now));
        assert!(advance(&mut seen, "k", "* * * * *", now + 60000));
        assert!(!advance(&mut seen, "k", "0 9 31 2 *", now));
        assert!(!due(&seen["k"], "0 9 31 2 *", now + 60000));
        assert_eq!(seen["k:LC-1"], "waiting:earlier");
    }

    #[test]
    fn one_quiet_baseline_then_a_bounded_daily_review_with_related_tickets() {
        let schedule = "0 9 * * *";
        let now = 1_800_000_000_000;
        let at = crate::shared::state::iso(now);
        let mut seen = Map::new();
        let mut views = [View {
            name: "Sprint".into(),
            view: json!({}),
            epics: Some(vec![json!({"id":"jira:LC-0","key":"LC-0","status":"Open"})]),
            tickets: (1..12)
                .map(|n| {
                    json!({
                        "id":format!("jira:LC-{n}"), "key":format!("LC-{n}"),
                        "activity":{"updated":"before"}, "place":{"epic":{"id":"LC-0"}}
                    })
                })
                .collect(),
        }];
        assert!(batch(&mut seen, "k", &views, None, &at).is_empty());
        let next = crate::automations::cron::next(schedule, now).unwrap();
        let until = json!(crate::shared::state::iso(next));
        assert!(!due(&until, schedule, now));
        assert!(due(&until, schedule, next));
        assert!(batch(&mut seen, "k", &views, None, &at).is_empty());
        views[0].epics.as_mut().unwrap()[0]["status"] = json!("Review");
        for ticket in &mut views[0].tickets {
            ticket["activity"]["updated"] = json!("after");
        }
        let first = batch(&mut seen, "k", &views, None, &at);
        assert_eq!(first.len(), 1);
        assert_eq!(str_of(&first[0], "value").split(", ").count(), LIMIT);
        let excerpt = str_of(&first[0], "excerpt");
        assert!(
            excerpt.contains("related: jira:LC-1") && excerpt.contains("epic LC-0"),
            "{excerpt}"
        );
        for ticket in &mut views[0].tickets {
            ticket["status"] = json!("Active");
        }
        let next = batch(&mut seen, "k", &views, None, "2028-01-01T09:00:00.000Z");
        assert!(str_of(&next[0], "value").starts_with("jira:LC-8, jira:LC-9"));
        assert_eq!(batch(&mut seen, "k", &views, None, &at).len(), 1);
        assert!(batch(&mut seen, "k", &views, None, &at).is_empty());
    }
}
