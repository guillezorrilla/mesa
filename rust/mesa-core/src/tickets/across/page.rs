//! One tracker's page of the list of every tracker: the tickets of its places, or of the scope or
//! saved view asked for, and the cursors of the page after.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::sources::fetch::Sources;
use crate::tickets::columns;
use crate::tickets::scope_id::ScopeId;
use crate::tickets::service::{self, finished, provider_page};
use crate::tickets::together::{answered, failed, has_places, places, started};

/// How many pages a read for the tickets with a session looks through at most.
const SESSION_PAGES: usize = 5;
/// How long the columns may take, well within a tracker's own time: the tickets go on without them.
const COLUMNS_LIMIT: Duration = Duration::from_secs(8);

/// A tracker's place (an Atlassian site or a ClickUp Workspace; "" for a tracker with one) and the
/// cursor of the page to read there.
pub(super) type Cursors = BTreeMap<String, String>;
/// Sessions, each after the item it was started from.
pub(super) type Sessions = Vec<(String, Value)>;

/// What one tracker is asked for.
pub(super) struct Ask {
    pub tracker: &'static str,
    pub scope: Option<ScopeId>,
    pub view: Option<Value>,
    pub mine: bool,
    /// It is the only tracker asked for.
    pub alone: bool,
    pub after: Option<Cursors>,
    /// The sessions whose tickets are wanted, and no others.
    pub only: Option<Sessions>,
}

/// One tracker's entry and its tickets.
pub(super) type Page = (Value, Vec<Value>);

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

/// The entry of a tracker nothing is read from yet.
pub(super) fn blank(tracker: &str) -> Value {
    json!({"tracker": tracker, "more": false, "next": null})
}

/// One tracker's page: its entry, and its tickets with no sessions on them yet.
pub(super) fn read(src: &Sources, ask: &Ask) -> Page {
    let tracker = ask.tracker;
    let mut entry = blank(tracker);
    let mut tickets = Vec::new();
    let sites = match places(src, tracker) {
        Ok(sites) => sites,
        Err(failure) => {
            failed(&mut entry, &failure, None);
            return (entry, tickets);
        }
    };
    let places: Vec<String> = match (&ask.view, &ask.scope) {
        (None, None) if has_places(tracker) => sites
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
    // Read beside the first page; without them, or when they do not read, the board has the
    // statuses its tickets have.
    let columns = match &places[..] {
        [place] if ask.alone && ask.after.is_none() => {
            let (profile, root, token) = (src.profile.clone(), src.root.clone(), src.token.clone());
            let own = Sources {
                profile,
                root,
                token,
            };
            let view = view_at(ask, place);
            let job = move || finished(columns::of(&own, &view)).ok().flatten();
            Some((started(vec![job]), Instant::now() + COLUMNS_LIMIT))
        }
        _ => None,
    };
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
            let page = match finished(provider_page(src, &view, Some(at))) {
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
    if entry.get("error").or(entry.get("note")).is_none()
        && let Some((heard, until)) = columns
        && let Some(Ok(Some(columns))) = answered(&heard, 1, until).pop()
    {
        entry["columns"] = json!(columns);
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
