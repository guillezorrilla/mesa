//! What a tick reads to find the asks of each bot: the comments and labels of the tickets that
//! changed since its last look.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::automations::project_read;
use crate::automations::trackers::{Tracker, View};
use crate::bots::asks::settings::{is_on, key};
use crate::bots::asks::trigger::labelled;
use crate::cli::dispatch::Call;
use crate::sources::fetch::Sources;
use crate::tickets::remarks::{self, Remarks};

/// The most tickets a tick reads; the rest wait for the next.
const READS: usize = 25;
/// How often a ClickUp task is read though it looks unchanged.
const CLICKUP_MS: i64 = 15 * 60_000;
const UNREAD: &str = "the ticket provider could not be read";

/// One bot that can be asked, and what was read of each ticket that changed, or why it was not.
pub struct Look {
    pub bot: Value,
    pub remarks: HashMap<String, Result<Remarks, String>>,
}

/// What tells that the ticket row `ticket` changed since a look. ClickUp does not say whether a
/// comment changes a task's `date_updated`, so its tasks change with the clock too.
pub(crate) fn stamp(ticket: &Value, now: i64) -> String {
    let updated = ticket["activity"]["updated"].as_str().unwrap_or_default();
    match ticket["id"].as_str() {
        Some(id) if id.starts_with("clickup:") => format!("{updated} {}", now / CLICKUP_MS),
        _ => updated.to_owned(),
    }
}

/// The tickets of `views` that may have a new ask for `bot`, each with its view and the time from
/// which it is watched.
fn changed<'a>(
    seen: &Map<String, Value>,
    bot: &Value,
    provider: &str,
    views: &'a [View],
    now: i64,
) -> Vec<(&'a View, &'a Value, i64)> {
    let key = key(bot, provider);
    let name = bot["name"].as_str().unwrap_or_default();
    let mut tickets = Vec::new();
    for view in views {
        let marker = format!("{key}:view:{}", view.name.trim().to_lowercase());
        let since = seen.get(&marker).and_then(Value::as_str);
        let Some(since) = since.and_then(crate::shared::schema::iso_ms) else {
            continue;
        };
        for ticket in &view.tickets {
            let id = ticket["id"].as_str().unwrap_or_default();
            let same = seen.get(&format!("{key}:t:{id}")) == Some(&json!(stamp(ticket, now)));
            let known = seen.contains_key(&format!("{key}:l:{id}"));
            if !same || labelled(ticket, name) && !known {
                tickets.push((view, ticket, since));
            }
        }
    }
    tickets
}

/// A look for each `asked` rule of `enabled`, over the `trackers` read and what the ledger has
/// `seen`; none when the bots do not read.
pub fn looks(
    call: &Call,
    seen: &Map<String, Value>,
    enabled: &[&Value],
    trackers: &[Tracker],
    now: i64,
) -> Option<Vec<Look>> {
    let rules: Vec<&&Value> = enabled.iter().filter(|r| r["when"] == "asked").collect();
    if rules.is_empty() {
        return Some(Vec::new());
    }
    let bots = crate::bots::store::list(call).ok()?;
    let src = Sources::of(call)?;
    let mut me: HashMap<String, Result<String, String>> = HashMap::new();
    let mut read: HashMap<String, (i64, Result<Remarks, String>)> = HashMap::new();
    let mut looks = Vec::new();
    for rule in rules {
        let Some(bot) = bots.iter().find(|b| b["name"] == rule["bot"]) else {
            continue;
        };
        let mut look = Look {
            bot: bot.clone(),
            remarks: HashMap::new(),
        };
        let views = project_read::of(trackers, rule).flatten();
        let views = views.filter(|(provider, _)| is_on(bot, provider));
        if let Some((provider, views)) = views {
            for (view, ticket, since) in changed(seen, bot, provider, views, now) {
                let id = ticket["id"].as_str().unwrap_or_default();
                let known = read.get(id).filter(|(from, _)| *from <= since);
                let found = match known {
                    Some((_, found)) => found.clone(),
                    None if read.len() >= READS => continue,
                    None => {
                        let me = me.entry(provider.clone()).or_insert_with(|| {
                            let me = crate::tickets::service::provider_me(&src, provider);
                            let me = me.ok_or(UNREAD)?.map_err(|f| f.message)?;
                            Ok(me["id"].as_str().unwrap_or_default().to_owned())
                        });
                        let found = match me {
                            Ok(me) => remarks::read(&src, &view.view, ticket, me, since)
                                .unwrap_or_else(|| {
                                    Err(crate::cli::output::Failure::internal(UNREAD))
                                })
                                .map_err(|f| f.message),
                            Err(reason) => Err(reason.clone()),
                        };
                        read.insert(id.to_owned(), (since, found.clone()));
                        found
                    }
                };
                look.remarks.insert(id.to_owned(), found);
            }
        }
        looks.push(look);
    }
    Some(looks)
}
