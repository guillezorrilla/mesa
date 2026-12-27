//! The trackers `ticket` rules read: each project's followed ticket views read through its
//! tracker as `mesa tickets` reads them.

use serde_json::{Value, json};
use std::collections::HashMap;

use crate::automations::triggers::project_read::ProjectRead;
use crate::cli::dispatch::Call;
use crate::sources::fetch::{Got, Sources};
use crate::tickets::service::UNREAD;
use crate::tickets::views::read_views;

/// One project's tracker for this tick: its state, as `automations status` reports it under
/// `trackers`, and its provider with each followed view when every view read.
pub type Tracker = ProjectRead<(String, Vec<View>)>;

/// A followed view, its name and the tickets it lists, each with its `id`.
pub struct View {
    pub name: String,
    pub view: Value,
    pub tickets: Vec<Value>,
    /// Read only for a daily check. Never include parents in new-ticket or mention triggers.
    pub epics: Option<Vec<Value>>,
}

/// A project rule and a saved-view rule may both need the same page in a tick.
#[derive(Default)]
struct Pages {
    lists: HashMap<String, Got<Value>>,
    epics: HashMap<String, Got<Vec<Value>>>,
}

/// The tracker of each project an enabled `ticket` rule or a bot's asks name, read once per tick.
pub fn trackers(call: &Call, enabled: &[&Value]) -> Vec<Tracker> {
    let projects = crate::automations::rules::projects_of(enabled, &["ticket", "asked"]);
    if projects.is_empty() {
        return Vec::new();
    }
    let tickets = crate::tickets::views::loaded(call);
    let src = Sources::of(call);
    let mut pages = Pages::default();
    projects
        .into_iter()
        .map(|project| {
            let (state, views) = match (&tickets, &src) {
                (Ok(tickets), Some(src)) => read(src, tickets, &project, enabled, &mut pages),
                (Err(f), _) => (unavailable(None, &f.message), None),
                (_, None) => (unavailable(None, UNREAD), None),
            };
            Tracker {
                project,
                state,
                read: views,
            }
        })
        .collect()
}

fn unavailable(provider: Option<&str>, reason: &str) -> Value {
    json!({"provider": provider, "state": "unavailable", "reason": reason})
}

/// The tracker of `project` and the views it follows there, once it is connected; else the state
/// that says what is missing.
pub(crate) fn connected(
    src: &Sources,
    tickets: &Value,
    project: &str,
) -> Result<(String, Vec<Value>), Value> {
    let (tracker, views) = if let Some(name) = project.strip_prefix("view: ") {
        let Some(at) = crate::tickets::views::view_at(tickets, name) else {
            return Err(
                json!({"provider": null, "state": "no-views", "reason": format!("No saved view named {name}. Choose one in Tasks.")}),
            );
        };
        let view = &tickets["views"][at];
        (
            view["provider"].as_str().map(str::to_owned),
            vec![view.clone()],
        )
    } else {
        read_views(tickets, project)
    };
    let Some(tracker) = tracker.clone().filter(|_| !views.is_empty()) else {
        let reason = format!("{project} follows no ticket view; see mesa tickets follow");
        return Err(json!({"provider": tracker, "state": "no-views", "reason": reason}));
    };
    let provider = Some(tracker.as_str());
    let source = crate::tickets::service::source_of(&tracker);
    match src.sites(source) {
        None => Err(unavailable(provider, UNREAD)),
        Some(Err(f)) => Err(unavailable(provider, &f.message)),
        Some(Ok(sites)) if sites.as_ref().is_none_or(|s| s.is_empty()) => {
            let reason = crate::sources::fetch::not_connected(source).message;
            Err(not_connected(&tracker, &reason))
        }
        Some(Ok(_)) => Ok((tracker, views)),
    }
}

fn not_connected(tracker: &str, reason: &str) -> Value {
    let source = crate::tickets::service::source_of(tracker);
    json!({"provider": tracker, "state": "not-connected", "reason": reason, "connect": source})
}

/// One project's tracker state and, when every followed view reads, the tickets they list.
fn read(
    src: &Sources,
    tickets: &Value,
    project: &str,
    enabled: &[&Value],
    pages: &mut Pages,
) -> (Value, Option<(String, Vec<View>)>) {
    let (tracker, views) = match connected(src, tickets, project) {
        Ok(found) => found,
        Err(state) => return (state, None),
    };
    let provider = Some(tracker.as_str());
    let mut read = Vec::new();
    let mut state = json!({"provider": tracker, "state": "ready"});
    for view in &views {
        let name = view["name"].as_str().unwrap_or_default();
        let page = pages
            .lists
            .entry(name.to_owned())
            .or_insert_with(|| crate::tickets::service::provider_read(src, view));
        let listed = match page {
            None => return (unavailable(provider, UNREAD), None),
            Some(Err(f))
                if f.details
                    .as_ref()
                    .is_some_and(|d| d.get("connect").is_some()) =>
            {
                return (not_connected(&tracker, &f.message), None);
            }
            Some(Err(f)) => return (unavailable(provider, &f.message), None),
            Some(Ok(listed)) => listed,
        };
        let tickets = listed["tickets"].as_array().into_iter().flatten();
        let tickets = tickets.filter_map(|t| {
            let mut t = t.clone();
            t["id"] = json!(format!("{tracker}:{}", t["key"].as_str()?));
            Some(t)
        });
        let tickets: Vec<_> = tickets.collect();
        let daily = tracker == "jira"
            && enabled.iter().any(|r| {
                r.get("changes").is_some()
                    && super::project_read::scope(r).as_deref() == Some(project)
                    && r["view"].as_str().is_none_or(|name| {
                        crate::tickets::views::same(name, view["name"].as_str().unwrap_or_default())
                    })
            });
        let epics = if daily {
            match pages
                .epics
                .entry(name.to_owned())
                .or_insert_with(|| crate::tickets::jira::parents(src, view, &tickets))
                .clone()
            {
                Some(Ok(epics)) => Some(epics),
                failure => {
                    let reason = failure
                        .and_then(Result::err)
                        .map(|f| f.message)
                        .unwrap_or_else(|| UNREAD.into());
                    state = unavailable(provider, &reason);
                    None
                }
            }
        } else {
            Some(Vec::new())
        };
        read.push(View {
            name: name.to_owned(),
            view: view.clone(),
            tickets,
            epics,
        });
    }
    (state, Some((tracker, read)))
}
