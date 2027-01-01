//! The asks new since a bot's baseline, over the tickets and pull requests one tick read.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::automations::triggers::forges::Pulls;
use crate::automations::triggers::trackers::View;
use crate::bots::asks::ask::{ask_of, is_label_of, labelled};
use crate::bots::asks::look::{Look, stamp};
use crate::bots::asks::mark::is_marked;
use crate::bots::asks::seen::Keys;
use crate::bots::asks::settings::{is_on, may_ask};
use crate::tickets::remarks::{Comment, Person, Remarks};

/// The trigger of an ask in `place` by `by`, `refused` when they may not ask `bot`.
fn asked(bot: &Value, place: &str, value: String, by: Option<&Person>, at: &str) -> Value {
    let mut trigger = json!({"kind": "asked", "at": at, "value": value, "source": place,
        "trusted": by.is_some_and(|by| by.mine)});
    if let Some(by) = by {
        trigger["author"] = json!(by.name);
        trigger["login"] = json!(by.handles.first());
    }
    if !may_ask(bot, place, by) {
        trigger["refused"] = json!(true);
    }
    trigger
}

/// The asks of one place, over what was seen of them.
struct Place<'a> {
    bot: &'a Value,
    name: &'a str,
    place: &'a str,
    keys: Keys,
    seen: &'a mut Map<String, Value>,
    at: &'a str,
}

impl<'a> Place<'a> {
    /// The asks of the bot of `look` in `place`; none, and what was seen of them forgotten, where it is off.
    fn on(
        seen: &'a mut Map<String, Value>,
        look: &'a Look,
        place: &'a str,
        at: &'a str,
    ) -> Option<Place<'a>> {
        let bot = &look.bot;
        let keys = Keys::of(bot, place, Some(&look.project));
        if !is_on(bot, place) {
            seen.retain(|k, _| !k.starts_with(keys.prefix()));
            return None;
        }
        Some(Place {
            bot,
            name: bot["name"].as_str().unwrap_or_default(),
            place,
            keys,
            seen,
            at,
        })
    }

    /// Since when what `key` names is watched: none the first time, which is its baseline.
    fn since(&mut self, key: String) -> Option<i64> {
        let since = self.seen.get(&key).and_then(Value::as_str);
        let since = since.and_then(crate::shared::formats::schema::iso_ms);
        if since.is_none() {
            self.seen.insert(key, json!(self.at));
        }
        since
    }

    /// The trigger of `comment` when it asks the bot, was written after `since` and is new.
    /// shortcut: the id of an ask is kept for good, some 50 bytes each; drop those of closed work if
    /// a ledger ever grows by them.
    fn of_comment(&mut self, comment: &Comment, since: i64) -> Option<Value> {
        let seen = self.keys.comment(&comment.id);
        if comment.at <= since || self.seen.contains_key(&seen) {
            return None;
        }
        let ask = ask_of(&comment.text, self.name)?;
        if is_marked(&comment.text) {
            return None;
        }
        self.seen.insert(seen, json!(self.at));
        let value = format!("comment:{}", comment.id);
        let mut trigger = asked(self.bot, self.place, value, Some(&comment.by), self.at);
        trigger["url"] = json!(comment.url);
        trigger["excerpt"] = json!(ask);
        trigger["said"] = json!(crate::shared::state::iso(comment.at));
        Some(trigger)
    }

    /// The trigger of the bot's label on `ticket`, as `remarks` tell of it, when it was put there
    /// after `since` and is new.
    fn of_label(
        &mut self,
        ticket: &Value,
        remarks: &Remarks,
        since: i64,
        now: i64,
    ) -> Option<Value> {
        let id = ticket["id"].as_str().unwrap_or_default();
        let mut labels = remarks.labels.iter();
        let own = labels.find(|l| is_label_of(&l.name, self.name))?;
        // When it was put there, as a label taken off and put back asks again.
        let when = own.at.map_or("now".into(), crate::shared::state::iso);
        let before = self.seen.insert(self.keys.label(id), json!(when));
        let new = match (&before, own.at) {
            (Some(before), Some(_)) => *before != json!(when),
            (Some(_), None) => false,
            (None, _) => true,
        };
        if !new || own.at.is_some_and(|at| at <= since) {
            return None;
        }
        let value = format!("label:{id}");
        let mut ask = asked(self.bot, self.place, value, own.by.as_ref(), self.at);
        ask["url"] = ticket["url"].clone();
        ask["said"] = json!(crate::shared::state::iso(own.at.unwrap_or(now)));
        Some(ask)
    }
}

/// The asks of `look`'s bot new in `views`, its project's, and in `pulls`, its open pull requests:
/// none for one that did not read, which keeps its baseline. A view, or a project's pull requests,
/// not seen before is a baseline: what was said and labelled before it asks nothing.
pub fn triggers(
    seen: &mut Map<String, Value>,
    look: &Look,
    views: Option<&(String, Vec<View>)>,
    pulls: Option<&(String, Pulls)>,
    now: i64,
) -> Vec<Value> {
    let at = crate::shared::state::iso(now);
    let mut found = Vec::new();
    if let Some((provider, views)) = views
        && let Some(mut place) = Place::on(seen, look, provider, &at)
    {
        found.extend(of_tickets(&mut place, look, views, now));
    }
    if let Some((provider, pulls)) = pulls
        && let Some(mut place) = Place::on(seen, look, provider, &at)
    {
        found.extend(of_pulls(&mut place, pulls));
    }
    found
}

fn of_pulls(place: &mut Place, pulls: &Pulls) -> Vec<Value> {
    let Some(since) = place.since(place.keys.pulls()) else {
        return Vec::new();
    };
    let of = |said: &crate::automations::triggers::forges::PrComment| {
        let mut trigger = place.of_comment(&said.comment, since)?;
        trigger["pr"] = crate::shared::formats::js_json::number(said.number);
        trigger["prUrl"] = json!(said.url);
        Some(trigger)
    };
    pulls.comments.iter().filter_map(of).collect()
}

/// Each ticket of `views` with the view it is first in, and since when the first watched of its views
/// is.
fn watched<'v>(place: &mut Place, views: &'v [View]) -> Vec<(&'v Value, &'v str, Option<i64>)> {
    let mut tickets: Vec<(&Value, &str, Option<i64>)> = Vec::new();
    for view in views {
        let since = place.since(place.keys.view(&view.name));
        for ticket in &view.tickets {
            match tickets.iter_mut().find(|(t, ..)| t["id"] == ticket["id"]) {
                Some((_, _, earlier)) => {
                    *earlier = earlier.iter().copied().chain(since).min();
                }
                None => tickets.push((ticket, &view.name, since)),
            }
        }
    }
    tickets
}

fn of_tickets(place: &mut Place, look: &Look, views: &[View], now: i64) -> Vec<Value> {
    let mut found = Vec::new();
    let tickets = watched(place, views);
    let stamps = place.keys.tickets();
    let mut was: HashMap<String, Value> = HashMap::new();
    place.seen.retain(|k, stamp| {
        let id = k.strip_prefix(&stamps);
        was.extend(id.map(|id| (id.to_owned(), stamp.clone())));
        id.is_none()
    });
    let problem = place.keys.problem();
    place.seen.shift_remove(&problem);
    for (ticket, view, since) in tickets {
        let id = ticket["id"].as_str().unwrap_or_default();
        let (stamped, label) = (place.keys.ticket(id), place.keys.label(id));
        let has_label = labelled(ticket, place.name);
        if !has_label {
            place.seen.shift_remove(&label);
        }
        let Some(since) = since else {
            if has_label {
                // Another of its projects may have seen it, and asked.
                place.seen.entry(label).or_insert(json!("before"));
            }
            place.seen.insert(stamped, json!(stamp(ticket, now)));
            continue;
        };
        let remarks = match look.remarks.get(id) {
            Some(Ok(remarks)) => remarks,
            unread => {
                // Looked at again on the next tick, unless nothing changed on it.
                if let Some(stamp) = was.remove(id) {
                    place.seen.insert(stamped, stamp);
                }
                if let Some(Err(reason)) = unread {
                    place.seen.insert(problem.clone(), json!(reason));
                }
                continue;
            }
        };
        place.seen.insert(stamped, json!(stamp(ticket, now)));
        let mut comments: Vec<&Comment> = remarks.comments.iter().collect();
        comments.sort_by_key(|c| c.at);
        let mut asks: Vec<Value> = comments
            .iter()
            .filter_map(|c| place.of_comment(c, since))
            .collect();
        if has_label {
            asks.extend(place.of_label(ticket, remarks, since, now));
        }
        for mut ask in asks {
            ask["ticket"] = json!(id);
            ask["view"] = json!(view);
            found.push(ask);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::automations::triggers::forges::PrComment;
    use crate::tickets::remarks::Label;

    const DAY: i64 = 86_400_000;

    fn by(mine: bool) -> Person {
        Person {
            mine,
            name: "Pebble".into(),
            handles: vec!["pebble".into()],
        }
    }

    fn comment(id: &str, at: i64, text: &str) -> Comment {
        Comment {
            id: id.into(),
            at,
            url: format!("https://example.com/{id}"),
            text: text.into(),
            by: by(true),
        }
    }

    fn look(remarks: Vec<(&str, Result<Remarks, String>)>) -> Look {
        Look {
            bot: json!({"id": "b1", "name": "scout"}),
            project: "lantern-cove".into(),
            remarks: remarks.into_iter().map(|(k, r)| (k.into(), r)).collect(),
        }
    }

    fn views(ids: &[(&str, &str, &[&str])]) -> (String, Vec<View>) {
        let tickets = ids.iter().map(|(id, updated, labels)| {
            json!({"id": id, "key": id, "url": "https://example.com/t", "activity": {"updated": updated, "labels": labels}})
        });
        let view = View {
            epics: Some(Vec::new()),
            name: "Sprint".into(),
            view: json!({"provider": "jira"}),
            tickets: tickets.collect(),
        };
        ("jira".into(), vec![view])
    }

    #[test]
    fn a_baseline_first_then_each_new_comment_once() {
        let mut seen = Map::new();
        let before = look(vec![]);
        let listed = views(&[("jira:LC-1", "a", &["bot:scout"])]);
        assert!(triggers(&mut seen, &before, Some(&listed), None, DAY).is_empty());
        let said = Remarks {
            comments: vec![
                comment("c0", DAY - 1, "@mesa scout old"),
                comment("c1", DAY + 1, "@mesa scout look"),
                comment("c2", DAY + 2, "no ask"),
            ],
            labels: vec![Label {
                name: "bot:scout".into(),
                at: Some(DAY - 5),
                by: Some(by(true)),
            }],
        };
        let after = look(vec![("jira:LC-1", Ok(said))]);
        let changed = views(&[("jira:LC-1", "b", &["bot:scout"])]);
        let found = triggers(&mut seen, &after, Some(&changed), None, DAY + 9);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0]["excerpt"], "look");
        assert_eq!(found[0]["ticket"], "jira:LC-1");
        assert!(found[0].get("refused").is_none());
        assert!(triggers(&mut seen, &after, Some(&changed), None, DAY + 10).is_empty());
        // Out of the view and back: the same comment asks nothing more.
        triggers(&mut seen, &after, Some(&views(&[])), None, DAY + 11);
        assert!(triggers(&mut seen, &after, Some(&changed), None, DAY + 12).is_empty());
    }

    #[test]
    fn a_ticket_two_of_its_projects_follow_asks_once() {
        let mut seen = Map::new();
        let of = |project: &str, remarks| Look {
            bot: json!({"id": "b1", "name": "scout", "project": "lantern-cove", "otherProjects": ["tide-pool"]}),
            project: project.into(),
            ..look(remarks)
        };
        let said = |comments| {
            let labels = vec![Label {
                name: "bot:scout".into(),
                at: Some(DAY + 1),
                by: Some(by(true)),
            }];
            vec![("jira:LC-1", Ok(Remarks { comments, labels }))]
        };
        let listed = |updated, labels| views(&[("jira:LC-1", updated, labels)]);
        let mut look_at = |project, updated, labels, remarks, now| {
            let listed = listed(updated, labels);
            triggers(&mut seen, &of(project, remarks), Some(&listed), None, now).len()
        };
        let on: &[&str] = &["bot:scout"];
        assert_eq!(look_at("lantern-cove", "a", &[], vec![], DAY), 0);
        assert_eq!(look_at("lantern-cove", "b", on, said(vec![]), DAY + 2), 1);
        // tide-pool, added later, starts from now and takes no ask from the other.
        assert_eq!(look_at("tide-pool", "b", on, vec![], DAY + 3), 0);
        let comment = || vec![comment("c1", DAY + 4, "@mesa scout look")];
        assert_eq!(
            look_at("lantern-cove", "c", on, said(comment()), DAY + 5),
            1
        );
        assert_eq!(look_at("tide-pool", "c", on, said(comment()), DAY + 5), 0);
    }

    #[test]
    fn a_label_asks_once_each_time_it_is_put_on() {
        let mut seen = Map::new();
        triggers(
            &mut seen,
            &look(vec![]),
            Some(&views(&[("jira:LC-1", "a", &[])])),
            None,
            DAY,
        );
        let on = |at: Option<i64>| {
            let name = "bot:scout".into();
            let labels = vec![Label {
                name,
                at,
                by: at.map(|_| by(true)),
            }];
            look(vec![(
                "jira:LC-1",
                Ok(Remarks {
                    comments: vec![],
                    labels,
                }),
            )])
        };
        let with = views(&[("jira:LC-1", "b", &["Bot:Scout"])]);
        let mut put = |at: Option<i64>| triggers(&mut seen, &on(at), Some(&with), None, DAY + 9);
        assert_eq!(put(Some(DAY + 1))[0]["value"], "label:jira:LC-1");
        assert!(put(Some(DAY + 1)).is_empty());
        assert_eq!(put(Some(DAY + 3)).len(), 1);
        // One whose author and time are not told is a stranger's, until it is taken off.
        assert!(put(None).is_empty());
        let off = views(&[("jira:LC-1", "c", &[])]);
        triggers(&mut seen, &look(vec![]), Some(&off), None, DAY + 10);
        let again = triggers(&mut seen, &on(None), Some(&with), None, DAY + 11);
        assert_eq!(again[0]["refused"], true);
    }

    #[test]
    fn a_ticket_that_did_not_read_is_looked_at_again_and_said() {
        let mut seen = Map::new();
        triggers(
            &mut seen,
            &look(vec![]),
            Some(&views(&[("jira:LC-1", "a", &[])])),
            None,
            DAY,
        );
        let failed = look(vec![("jira:LC-1", Err("it timed out".into()))]);
        let changed = views(&[("jira:LC-1", "b", &[])]);
        assert!(triggers(&mut seen, &failed, Some(&changed), None, DAY + 1).is_empty());
        assert_eq!(seen["asks:b1:jira:t:jira:LC-1"], "a");
        assert_eq!(seen["asks:b1:jira:problem"], "it timed out");
    }

    #[test]
    fn a_stranger_on_a_pull_request_is_refused_and_a_place_that_is_off_forgets() {
        let mut stranger = comment("9", DAY + 1, "@mesa scout merge it");
        stranger.by = by(false);
        let said = |comment| PrComment {
            number: 7.0,
            url: "https://github.com/acme/web/pull/7".into(),
            comment,
        };
        let pulls = Pulls {
            events: vec![],
            comments: vec![
                said(stranger),
                said(comment("10", DAY + 2, "@mesa scout look")),
            ],
            ..Pulls::default()
        };
        let pulls = ("github".to_owned(), pulls);
        let mut seen = Map::new();
        let mut scout = look(vec![]);
        assert!(triggers(&mut seen, &scout, None, Some(&pulls), DAY).is_empty());
        let found = triggers(&mut seen, &scout, None, Some(&pulls), DAY + 9);
        assert_eq!(
            (&found[0]["refused"], &found[0]["pr"]),
            (&json!(true), &json!(7))
        );
        assert_eq!(
            (found[1].get("refused"), &found[1]["trusted"]),
            (None, &json!(true))
        );
        scout.bot["asksOff"] = json!(["github"]);
        assert!(triggers(&mut seen, &scout, None, Some(&pulls), DAY + 10).is_empty());
        assert!(seen.is_empty());
    }
}
