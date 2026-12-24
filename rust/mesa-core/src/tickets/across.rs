//! `mesa tickets` with no project: the tickets of every tracker in one list, a page of each read
//! at the same time. A tracker that is not connected, fails or does not answer in time says so in
//! its own entry, and the others still list.

use std::collections::BTreeMap;
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail, say_data, usage_error};
use crate::sources::fetch::{Sources, not_connected};
use crate::tickets::service::{self, UNREAD, provider_page};
use crate::tickets::views;

/// How long one tracker may take before the list goes on without it.
pub(super) const LIMIT: Duration = Duration::from_secs(30);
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
    /// A place, and the project, repo, Space or team there.
    scope: Option<(String, String)>,
    view: Option<Value>,
    mine: bool,
    after: Option<Cursors>,
    /// The sessions whose tickets are wanted, and no others.
    only: Option<Sessions>,
}

/// One tracker's entry and its tickets.
type Page = (Value, Vec<Value>);

/// `jobs` run at the same time, each result by its job's place.
pub(super) fn started<T: Send + 'static>(
    jobs: Vec<impl FnOnce() -> T + Send + 'static>,
) -> mpsc::Receiver<(usize, T)> {
    let (say, heard) = mpsc::channel();
    for (at, job) in jobs.into_iter().enumerate() {
        let say = say.clone();
        // Not scoped: a job past its time is left behind, not waited for.
        std::thread::spawn(move || say.send((at, job())));
    }
    heard
}

/// What the `count` jobs of `heard` answered by `until`; for one that did not, why.
pub(super) fn answered<T>(
    heard: &mpsc::Receiver<(usize, T)>,
    count: usize,
    until: Instant,
) -> Vec<Result<T, String>> {
    let mut all: Vec<Option<T>> = (0..count).map(|_| None).collect();
    let why = loop {
        match heard.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok((at, answer)) => all[at] = Some(answer),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                break format!("it did not answer within {} seconds", LIMIT.as_secs());
            }
            // Every job ended: one with no answer panicked.
            Err(mpsc::RecvTimeoutError::Disconnected) => break UNREAD.to_owned(),
        }
    };
    all.into_iter()
        .map(|answer| answer.ok_or_else(|| why.clone()))
        .collect()
}

/// `entry` with why its tracker lists nothing, or not everything, and the source to connect.
pub(super) fn failed(entry: &mut Value, failure: &Failure) {
    entry["error"] = json!(failure.message);
    if let Some(source) = failure.details.as_ref().and_then(|d| d.get("connect")) {
        entry["connect"] = source.clone();
    }
}

/// The places `tracker`'s connection reaches, or why it reaches none.
pub(super) fn places(src: &Sources, tracker: &str) -> Result<Vec<Value>, Failure> {
    let source = service::source_of(tracker);
    let unread = || Failure::internal(UNREAD);
    match src.sites(source).ok_or_else(unread)?? {
        Some(sites) if !sites.is_empty() => Ok(sites),
        _ => Err(not_connected(source)),
    }
}

/// The view that lists `place`'s open tickets, or its one scope's.
fn view_at(ask: &Ask, place: &str) -> Value {
    if let Some(view) = &ask.view {
        return view.clone();
    }
    let own = ask.scope.as_ref().map(|(_, own)| own.as_str());
    let mut view = json!({"provider": ask.tracker, "everyone": !ask.mine});
    match (ask.tracker, own) {
        ("jira", own) => {
            view["site"] = json!(place);
            view["jql"] = json!(own.map(|id| format!("project = {id}")).unwrap_or_default());
        }
        ("clickup", own) => {
            view["workspace"] = json!(place);
            view["kind"] = json!(if own.is_some() { "space" } else { "workspace" });
            view["id"] = json!(own.unwrap_or(place));
        }
        ("github", Some(repo)) => view["repo"] = json!(repo),
        (_, Some(team)) => view["scope"] = json!(team),
        (_, None) => {}
    }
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
            failed(&mut entry, &failure);
            return (entry, tickets);
        }
    };
    let places: Vec<String> = match (&ask.view, &ask.scope) {
        (None, Some((place, _))) => vec![place.clone()],
        (None, None) if ["jira", "clickup"].contains(&tracker) => sites
            .iter()
            .filter_map(|site| site["id"].as_str().map(str::to_owned))
            .collect(),
        _ => vec![String::new()],
    };
    // The items still to find, when only the tickets with a session are wanted.
    let mut left: Option<Vec<&str>> = ask
        .only
        .as_ref()
        .map(|only| only.iter().map(|(item, _)| item.as_str()).collect());
    let mut next = Cursors::new();
    for place in places {
        // A place with no cursor among those given had no more to list.
        let mut cursor = match &ask.after {
            Some(after) => after.get(&place).cloned(),
            None => Some(String::new()),
        };
        let view = view_at(ask, &place);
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
                    failed(&mut entry, &failure);
                    cursor = None;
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
        }
        if left.as_ref().is_some_and(Vec::is_empty) {
            cursor = None;
        }
        if let Some(cursor) = cursor {
            next.insert(place, cursor);
        }
    }
    if !next.is_empty() {
        entry["more"] = json!(true);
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

/// `given` as a Tracker scope: its tracker, its place there and its own id, each safe in a query.
fn scope_of(given: &str) -> Option<(&'static str, String, String)> {
    let (tracker, own) = given.split_once(':')?;
    let (tracker, _) = views::PROVIDERS.iter().find(|(id, _)| *id == tracker)?;
    let word = |text: &str| {
        !text.is_empty()
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    let (place, own) = match *tracker {
        "github" => ("", Some(own).filter(|repo| views::is_repo_name(repo))?),
        "linear" => ("", Some(own).filter(|team| word(team))?),
        _ => own.split_once('/').filter(|(p, o)| word(p) && word(o))?,
    };
    if *tracker == "jira" && !own.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((tracker, place.to_owned(), own.to_owned()))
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
        let Some((of, place, own)) = scope_of(given) else {
            return Err(usage(&format!(
                "{given} is not a scope's id; see mesa tickets scopes"
            )));
        };
        narrowed(of, given)?;
        scope = Some((place, own));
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
    let trackers = views::PROVIDERS.iter().map(|(id, _)| *id);
    let trackers = trackers.filter(|id| tracker.is_none_or(|only| only == *id));
    Ok(trackers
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
    let trackers: Vec<&str> = asks.iter().map(|ask| ask.tracker).collect();
    let jobs = asks.into_iter().map(|ask| {
        let src = Sources::of(call).expect("INFALLIBLE: Sources::of always gives the profile's");
        move || read(&src, &ask)
    });
    let until = Instant::now() + LIMIT;
    let heard = started(jobs.collect());
    let live = with_states(call, live);
    let mut entries = Vec::new();
    let mut tickets = Vec::new();
    let mut lines = Vec::new();
    for (tracker, page) in trackers.iter().zip(answered(&heard, trackers.len(), until)) {
        let (entry, listed) = page.unwrap_or_else(|why| {
            let error = format!("{}: {why}", views::provider_name(tracker));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_past_its_time_or_broken_leaves_the_others_their_answer() {
        let job = |n: u64| {
            move || {
                std::thread::sleep(Duration::from_secs(n * 60));
                n
            }
        };
        let soon = Instant::now() + Duration::from_millis(300);
        let all = answered(&started(vec![job(0), job(1)]), 2, soon);
        assert_eq!(all[0], Ok(0));
        assert!(
            all[1]
                .as_ref()
                .is_err_and(|why| why.contains("did not answer"))
        );

        let broken = |fails: bool| move || assert!(!fails);
        let all = answered(
            &started(vec![broken(true), broken(false)]),
            2,
            Instant::now() + LIMIT,
        );
        assert_eq!(all, [Err(UNREAD.to_owned()), Ok(())]);
    }

    #[test]
    fn a_scope_names_its_tracker_and_nothing_a_query_would_run() {
        let of = |given| scope_of(given).map(|(t, place, own)| format!("{t} {place} {own}"));
        assert_eq!(
            of("jira:site-1/10001").as_deref(),
            Some("jira site-1 10001")
        );
        assert_eq!(
            of("github:tide-co/quay").as_deref(),
            Some("github  tide-co/quay")
        );
        assert_eq!(of("clickup:9/s1").as_deref(), Some("clickup 9 s1"));
        for bad in [
            "jira:site-1/1 OR 1=1",
            "jira:10001",
            "github:quay",
            "clickup:9/s?x",
            "x:1",
            "",
        ] {
            assert_eq!(of(bad), None, "{bad}");
        }
    }
}
