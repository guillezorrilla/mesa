//! The scheduler's side of a bot's waits: the rule of each, which are over at this tick and how, and
//! those that ended taken off the record.

use std::collections::{BTreeSet, HashMap};

use serde_json::{Map, Value, json};

use super::{kept, rule, rule_name, run_of, trigger};
use crate::automations::triggers::one_pull::{self, Pull};
use crate::cli::dispatch::Call;
use crate::prs::reach::link::of_url;
use crate::shared::formats::schema::iso_ms;
use crate::shared::state::iso;

/// The rule of each wait of `bot`.
pub(crate) fn rules(bot: &Value) -> Vec<Value> {
    kept(bot).iter().map(|wait| rule(bot, wait)).collect()
}

/// Takes the waits whose run ended off the records of `bots`. One that stays is only looked at again.
pub(crate) fn prune(call: &Call, bots: &mut [Value]) {
    if bots.iter().all(|bot| kept(bot).is_empty()) {
        return;
    }
    let Ok(ledger) = super::ledger(call) else {
        return;
    };
    let over = |wait: &Value| !super::is_open(&ledger, wait);
    for bot in bots.iter_mut().filter(|bot| kept(bot).iter().any(over)) {
        if super::forget(call, bot, over).is_ok()
            && let Some(waits) = bot["waits"].as_array_mut()
        {
            waits.retain(|wait| !over(wait));
        }
    }
}

/// How many pull requests are read at once.
const AT_ONCE: usize = 8;

/// The waits of `bots` that are over now, each by the name of its rule among `enabled` with its
/// trigger. Each pull request is read once; one that does not read is looked at again next time.
pub(crate) fn due(
    enabled: &[&Value],
    bots: &[Value],
    ledger: &Map<String, Value>,
    now: i64,
) -> Vec<(String, Value)> {
    let on = |wait: &&Value| {
        let name = rule_name(wait);
        enabled.iter().any(|rule| rule["name"] == name.as_str()) && run_of(ledger, wait).is_none()
    };
    let waits: Vec<&Value> = bots.iter().flat_map(kept).filter(on).collect();
    let pulls = read(
        waits
            .iter()
            .filter_map(|wait| wait["url"].as_str())
            .collect(),
    );
    let over = waits.iter().filter_map(|wait| {
        let pull = wait["url"].as_str().and_then(|url| pulls.get(url));
        let mut trigger = over(wait, pull, now)?;
        // From before the reads, so that what is said meanwhile is new to the next wait.
        trigger["at"] = json!(iso(now));
        Some((rule_name(wait), trigger))
    });
    over.collect()
}

/// The pull requests at `urls` that read, some at once. When none of some reads, the rest wait for
/// the next tick: with no network each would hold up every rule.
fn read(urls: BTreeSet<&str>) -> HashMap<&str, Pull> {
    let one = |url: &str| {
        let (provider, repo, number) = of_url(url)?;
        one_pull::read(provider, &repo, number).ok()
    };
    let mut pulls = HashMap::new();
    for some in urls.into_iter().collect::<Vec<_>>().chunks(AT_ONCE) {
        let read: Vec<Option<Pull>> = std::thread::scope(|scope| {
            let reads: Vec<_> = some.iter().map(|url| scope.spawn(|| one(url))).collect();
            reads.into_iter().map(|r| r.join().ok()?).collect()
        });
        if read.iter().all(Option::is_none) {
            break;
        }
        pulls.extend(
            some.iter()
                .zip(read)
                .filter_map(|(url, pull)| Some((*url, pull?))),
        );
    }
    pulls
}

/// How `wait` is over at `now`, with its `pull` request as it is then; none while it is not.
fn over(wait: &Value, pull: Option<&Pull>, now: i64) -> Option<Value> {
    let past = |key: &str| {
        let at = wait[key].as_str().and_then(iso_ms);
        at.is_some_and(|at| at <= now)
    };
    if past("at") {
        return Some(trigger(wait, "time"));
    }
    pull.and_then(|pull| happened(wait, pull)).or_else(|| {
        let mut trigger = past("expiresAt").then(|| trigger(wait, "expired"))?;
        if pull.is_none() {
            trigger["state"] = json!("unread");
        }
        Some(trigger)
    })
}

/// What `wait` waits for on `pull`, when it has happened. Nothing more comes on one that is merged
/// or closed, so that ends each.
pub(super) fn happened(wait: &Value, pull: &Pull) -> Option<Value> {
    let what = wait["for"].as_str()?;
    if what == "review" || what == "comment" {
        let since = wait["since"].as_str().and_then(iso_ms);
        if let Some(news) = pull.news(what, since) {
            let mut trigger = trigger(wait, what);
            let news = news.as_object()?.iter().filter(|(key, _)| *key != "id");
            for (key, value) in news {
                trigger[key] = value.clone();
            }
            return Some(trigger);
        }
    }
    if what == "checks"
        && let Some(failed) = &pull.checks
        && pull.state == "open"
    {
        let mut trigger = trigger(wait, what);
        trigger["state"] = json!(if failed.is_empty() {
            "passing"
        } else {
            "failing"
        });
        if !failed.is_empty() {
            trigger["check"] = json!(failed.join(", "));
        }
        return Some(trigger);
    }
    (pull.state != "open").then(|| trigger(wait, pull.state))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_comes_and_a_pull_request_that_does_not_read_only_expires() {
        let at = |s: &str| iso_ms(s).unwrap();
        let time = json!({"id": "a1", "for": "time", "at": "2026-01-02T09:00:00.000Z"});
        assert_eq!(over(&time, None, at("2026-01-02T08:59:00.000Z")), None);
        let came = over(&time, None, at("2026-01-02T09:00:00.000Z")).unwrap();
        assert_eq!(
            (&came["kind"], &came["value"]),
            (&json!("once"), &json!("time"))
        );
        let review = json!({"id": "a2", "for": "review", "pr": 7, "url": "https://github.com/acme/web/pull/7",
            "session": "home0001", "expiresAt": "2026-01-09T09:00:00.000Z"});
        assert_eq!(over(&review, None, at("2026-01-05T09:00:00.000Z")), None);
        let ended = over(&review, None, at("2026-01-09T09:01:00.000Z")).unwrap();
        assert_eq!(
            (
                &ended["value"],
                &ended["previous"],
                &ended["session"],
                &ended["pr"]
            ),
            (
                &json!("expired"),
                &json!("review"),
                &json!("home0001"),
                &json!(7)
            )
        );
    }
}
