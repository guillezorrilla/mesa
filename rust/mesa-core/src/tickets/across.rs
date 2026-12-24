//! `mesa tickets` with no project: the tickets of every tracker in one list, a page of each read
//! at the same time. A tracker that is not connected, fails or does not answer in time says so in
//! its own entry, and the others still list.

use std::collections::BTreeMap;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail, say_data, usage_error};
use crate::sources::fetch::Sources;
use crate::tickets::scope_id::ScopeId;
use crate::tickets::service::{self, UNREAD, provider_page};
use crate::tickets::together::{Reads, chosen, failed, places};
use crate::tickets::views;

/// How many pages a read for the tickets with a session looks through at most.
const SESSION_PAGES: usize = 5;

/// A tracker's place (an Atlassian site or a ClickUp Workspace; "" for a tracker with one) and the
/// cursor of the page to read there.
type Cursors = BTreeMap<String, String>;
/// Sessions, each after the item it was started from.
type Sessions = Vec<(String, Value)>;

/// What one tracker is asked for.
struct Ask {
    tracker: &'static str,
    scope: Option<ScopeId>,
    view: Option<Value>,
    mine: bool,
    after: Option<Cursors>,
    /// The sessions whose tickets are wanted, and no others.
    only: Option<Sessions>,
}

/// One tracker's entry and its tickets.
type Page = (Value, Vec<Value>);

/// The view that lists the open tickets of `place`, or of the scope asked for.
fn view_at(ask: &Ask, place: &str) -> Value {
    if let Some(view) = &ask.view {
        return view.clone();
    }
    let mut view = match (&ask.scope, ask.tracker) {
        (Some(scope), _) => scope.view(),
        (None, "jira") => json!({"provider": "jira", "site": place, "jql": ""}),
        (None, "clickup") => {
            json!({"provider": "clickup", "workspace": place, "kind": "workspace", "id": place})
        }
        (None, tracker) => json!({"provider": tracker}),
    };
    view["everyone"] = json!(!ask.mine);
    view
}

/// One tracker's page: its entry, and its tickets with no sessions on them yet.
fn read(src: &Sources, ask: &Ask) -> Page {
    let tracker = ask.tracker;
    let mut entry = json!({"tracker": tracker, "more": false, "next": null});
    let mut tickets = Vec::new();
    let sites = match places(src, tracker) {
        Ok(sites) => sites,
        Err(failure) => {
            failed(&mut entry, &failure, None);
            return (entry, tickets);
        }
    };
    let places: Vec<String> = match (&ask.view, &ask.scope) {
        (None, None) if ["jira", "clickup"].contains(&tracker) => sites
            .iter()
            .filter_map(|site| site["id"].as_str().map(str::to_owned))
            .collect(),
        _ => vec![String::new()],
    };
    if let Some(after) = &ask.after
        && !after.keys().all(|place| places.contains(place))
    {
        let foreign = Failure::usage("--after is not a page of this list");
        failed(&mut entry, &foreign, None);
        return (entry, tickets);
    }
    // The items still to find, when only the tickets with a session are wanted.
    let mut left: Option<Vec<&str>> = ask
        .only
        .as_ref()
        .map(|only| only.iter().map(|(item, _)| item.as_str()).collect());
    let mut next = Cursors::new();
    let mut more = false;
    // shortcut: one site after another within the tracker's time, all lost when one hangs; read
    // them at the same time if people connect several.
    for place in &places {
        // A place with no cursor among those given had no more to list.
        let mut cursor = match &ask.after {
            Some(after) => after.get(place).cloned(),
            None => Some(String::new()),
        };
        let view = view_at(ask, place);
        // Whether the cursor is of a page a read just now said there is.
        let mut follows = false;
        let pages = if left.is_some() { SESSION_PAGES } else { 1 };
        for _ in 0..pages {
            if left.as_ref().is_some_and(Vec::is_empty) {
                cursor = None;
            }
            let Some(at) = &cursor else { break };
            let page = provider_page(src, &view, Some(at))
                .unwrap_or_else(|| Err(Failure::internal(UNREAD)));
            let page = match page {
                Ok(page) => page,
                Err(failure) => {
                    // Its cursor stays, so `next` asks for this one again.
                    let site = sites.iter().find(|site| site["id"] == place.as_str());
                    let site = site.filter(|_| places.len() > 1);
                    failed(&mut entry, &failure, site);
                    break;
                }
            };
            for key in ["note", "sprints"] {
                if let Some(said) = page.get(key) {
                    entry[key] = said.clone();
                }
            }
            for ticket in page["tickets"].as_array().into_iter().flatten() {
                if let Some(left) = &mut left {
                    let item =
                        service::item_id(tracker, ticket["key"].as_str().unwrap_or_default());
                    if !left.contains(&item.as_str()) {
                        continue;
                    }
                    left.retain(|wanted| *wanted != item);
                }
                tickets.push(ticket.clone());
            }
            cursor = page["next"].as_str().map(str::to_owned);
            follows = cursor.is_some();
        }
        if left.as_ref().is_some_and(Vec::is_empty) {
            cursor = None;
        }
        if let Some(cursor) = cursor {
            more |= follows;
            next.insert(place.clone(), cursor);
        }
    }
    if !next.is_empty() {
        entry["more"] = json!(more);
        entry["next"] = json!(json!(next).to_string());
    }
    // Without the account no ticket reads as the person's; the list still shows.
    let me = (!tickets.is_empty())
        .then(|| service::provider_me(src, tracker))
        .flatten()
        .and_then(Result::ok)
        .map(|me| me["id"].clone());
    let tickets = tickets.into_iter().map(|t| row(tracker, t, me.as_ref()));
    (entry, tickets.collect())
}

/// A provider's ticket as the list shows it: its scope, sprint and epic beside its own fields.
fn row(tracker: &str, mut ticket: Value, me: Option<&Value>) -> Value {
    ticket["mine"] = json!(service::is_mine(&ticket, me));
    ticket["id"] = json!(format!(
        "{tracker}:{}",
        ticket["key"].as_str().unwrap_or_default()
    ));
    ticket["provider"] = json!(tracker);
    if let Some(fields) = ticket.as_object_mut() {
        fields.shift_remove("activity");
        if let Some(Value::Object(place)) = fields.shift_remove("place") {
            fields.extend(place);
        }
    }
    ticket
}

/// `live`, each session with the state the Session Board shows now; null when the board does not
/// read. No session, no look.
fn with_states(call: &Call, mut live: Sessions) -> Sessions {
    if live.is_empty() {
        return live;
    }
    let rows = crate::sessions::board::look::rows(call, "all")
        .and_then(Result::ok)
        .unwrap_or_default();
    for (_, session) in &mut live {
        let row = rows.iter().find(|row| row["id"] == session["id"]);
        session["state"] = row.map_or(Value::Null, |row| row["lastState"]["state"].clone());
    }
    live
}

/// What each tracker the flags leave is asked for, or the usage error.
fn asks(call: &Call, live: &Sessions) -> Result<Vec<Ask>, ExitCode> {
    let json = call.json;
    let usage = |message: &str| usage_error(json, message);
    let flag = |name: &str| call.values.value(name).filter(|v| !v.is_empty());
    let mut tracker = match flag("tracker") {
        Some(id) => Some(views::provider_of(json, id)?),
        None => None,
    };
    let mut narrowed = |to: &'static str, what: &str| match tracker.replace(to) {
        Some(given) if given != to => Err(usage(&format!(
            "{what} is in {}, not {}",
            views::provider_name(to),
            views::provider_name(given)
        ))),
        _ => Ok(()),
    };
    let mut scope = None;
    if let Some(given) = flag("scope") {
        let Some(found) = ScopeId::parse(given) else {
            return Err(usage(&format!(
                "{given} is not a scope's id; see mesa tickets scopes"
            )));
        };
        narrowed(found.tracker, given)?;
        scope = Some(found);
    }
    let mut view = None;
    if let Some(name) = flag("view") {
        if scope.is_some() || call.values.given("mine") {
            return Err(usage(
                "a saved view says what it lists: leave out --scope and --mine",
            ));
        }
        let file = service::coded(json, views::read(call))?;
        let at = views::view_at(&file, name).ok_or_else(|| views::not_found_view(json, name))?;
        let found = file["views"][at].clone();
        let of = views::provider_of(json, found["provider"].as_str().unwrap_or("jira"))?;
        narrowed(of, name)?;
        view = Some(found);
    }
    let after = match flag("after") {
        None => None,
        Some(_) if tracker.is_none() => {
            return Err(usage(
                "--after goes on in one tracker: name it with --tracker, --scope or --view",
            ));
        }
        Some(cursor) => Some(
            serde_json::from_str::<Cursors>(cursor)
                .map_err(|_| usage("--after takes the next a tracker's entry gave"))?,
        ),
    };
    Ok(chosen(tracker)
        .into_iter()
        .map(|tracker| Ask {
            tracker,
            scope: scope.clone(),
            view: view.clone(),
            mine: call.values.given("mine"),
            after: after.clone(),
            only: call.values.given("with-session").then(|| {
                let own = format!("{tracker}:");
                let mut live = live.clone();
                live.retain(|(item, _)| item.starts_with(&own));
                live
            }),
        })
        .collect())
}

/// `mesa tickets` with no project.
pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(list(call).unwrap_or_else(|code| code))
}

fn list(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    crate::profile::config::loaded(call)?;
    let live = service::live_sessions(call)
        .ok_or_else(|| fail(json, "invalid_config", "a session record does not read"))?;
    let asks = asks(call, &live)?;
    let asks = asks.into_iter().map(|ask| (ask.tracker, ask)).collect();
    let reads = Reads::start(call, asks, read);
    let live = with_states(call, live);
    let mut entries = Vec::new();
    let mut tickets = Vec::new();
    let mut lines = Vec::new();
    for (tracker, page) in reads.finish() {
        let (entry, listed) = page.unwrap_or_else(|error| {
            let entry = json!({"tracker": tracker, "more": false, "next": null, "error": error});
            (entry, Vec::new())
        });
        let name = views::provider_name(tracker);
        for key in ["error", "note"] {
            if let Some(said) = entry[key].as_str() {
                lines.push(format!("{name}: {said}"));
            }
        }
        if entry["more"] == true {
            lines.push(format!("{name}: more tickets than these"));
        }
        entries.push(entry);
        tickets.extend(listed.into_iter().map(|mut ticket| {
            let key = ticket["key"].as_str().unwrap_or_default();
            ticket["sessions"] = json!(service::sessions_from(&live, tracker, key));
            ticket
        }));
    }
    if !lines.is_empty() {
        lines.push(String::new());
    }
    lines.push(service::ticket_lines(&tickets));
    let mut data = Map::new();
    data.insert("trackers".into(), json!(entries));
    data.insert("tickets".into(), json!(tickets));
    Ok(say_data(json, &Value::Object(data), &lines.join("\n")))
}
