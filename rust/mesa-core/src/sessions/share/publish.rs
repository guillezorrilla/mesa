//! `mesa share <session>` and what follows it: a sealed share sent to its store, listed, given new
//! bytes under its link, and removed.

use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use super::bundle::Parts;
use super::command::{Sealed, parts, receipt, sealed, switched_on};
use super::kept::{self, Shares};
use super::link::Link;
use super::place::{self, Place};
use super::seal::Key;
use super::store;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::impact::report::counted;
use crate::profile::context::{path_of, person_only};
use crate::receipts::write::{Action, record_or_warn, recorded};
use crate::shared::state::now_iso;

/// How long a share lasts, and the longest it may (apps/broker/src/shares-limits.ts).
const DAYS: u64 = 7;
const MAX_DAYS: u64 = 30;

/// `--expires`, none without it.
fn expires(call: &Call) -> Result<Option<u64>, Failure> {
    let Some(given) = call.values.value("expires") else {
        return Ok(None);
    };
    let days = given.parse().ok().filter(|d| (1..=MAX_DAYS).contains(d));
    let message =
        || format!("--expires must be a number of days from 1 to {MAX_DAYS}, not {given}");
    days.map(Some).ok_or_else(|| Failure::usage(message()))
}

/// The person's yes to sending `sealed`, asked for unless `--yes`; `Ok(false)` is their no.
fn agreed(
    call: &Call,
    id: &str,
    sealed: &Sealed,
    place: &Place,
    days: u64,
) -> Result<bool, Failure> {
    if call.values.given("yes") {
        return Ok(true);
    }
    let store = place.name();
    let pays = match place.is_own() {
        true => " You pay your provider for each download.",
        false => "",
    };
    let leaves = format!(
        "Session {id}, {}\n{}\nTo {store}, for {}. Anyone with the link can read it.{pays}",
        sealed.counts(),
        sealed.notes(),
        counted(days as usize, "day")
    );
    if call.json || !std::io::stdin().is_terminal() {
        let mut details = sealed.data();
        details["store"] = json!(store);
        details["own"] = json!(place.is_own());
        details["days"] = json!(days);
        details["reason"] = json!("not_agreed");
        let message = format!("{leaves}\nNothing was sent: pass --yes to send it");
        return Err(Failure::usage(message).with(details));
    }
    eprintln!("{leaves}");
    Ok(crate::decisions::guardrail_gate::confirm("Share it?"))
}

fn not_shared(call: &Call) -> ExitCode {
    say_data(call.json, &json!({"outcome": "cancelled"}), "Not shared.")
}

/// The session's record with `shared` set; a record that is gone needs none.
fn mark(call: &Call, session: &str, shared: Value) {
    let sessions = path_of(call, "sessions");
    crate::sessions::record::store::update(Path::new(&sessions), session, |_| {
        vec![("shared", Some(shared))]
    });
}

/// What the person has once a share is at the store.
fn said(
    call: &Call,
    session: &str,
    sealed: &Sealed,
    link: &Link,
    (did, at, place): (&str, &str, &Place),
) -> ExitCode {
    let store = place.name();
    let summary = format!("{did} the share of session {session} at {store}, until {at}");
    let action = receipt(
        call,
        session,
        summary,
        sealed,
        json!({"store": store, "id": link.id()}),
    );
    let mut data = sealed.data();
    data["id"] = json!(link.id());
    data["own"] = json!(place.is_own());
    data["url"] = json!(link.url());
    data["expiresAt"] = json!(at);
    let stays = match place.is_own() {
        true => {
            " The file stays in your bucket after that, until you remove the share or a lifecycle rule of the bucket deletes it. You pay your provider for each download."
        }
        false => "",
    };
    let text = format!(
        "{}\n{did} session {session}: {}\n{}\nUntil {at}. Anyone with the link can read it; mesa share remove {session} takes it back.{stays}",
        link.url(),
        sealed.counts(),
        sealed.notes()
    );
    recorded(call.json, data, &text, record_or_warn(call, action))
}

pub(super) fn share(call: &Call, pinned: Option<&str>) -> Result<ExitCode, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    let id = call.arg("session");
    let days = expires(call).map_err(refuse)?.unwrap_or(DAYS);
    let place = Place::chosen(call, pinned).map_err(refuse)?;
    let days = place.lasts(days).map_err(refuse)?;
    let parts = parts(call).map_err(refuse)?;
    // Before anything is sent, so a Keychain that does not answer leaves no share nobody can remove.
    let already = |kept: &Shares| match kept::find(kept, id).filter(|(_, s)| !kept::ended(s)) {
        Some(_) => Err(Failure::usage(format!(
            "session {id} is shared already: mesa share update {id} sends it as it is now, and mesa share remove {id} takes it back"
        ))),
        None => Ok(()),
    };
    already(&kept::read(call).map_err(refuse)?).map_err(refuse)?;
    let key = Key::new().map_err(refuse)?;
    let sealed = sealed(call, id, &key, &parts)?;
    if !agreed(call, id, &sealed, &place, days).map_err(refuse)? {
        return Ok(not_shared(call));
    }
    let root = path_of(call, "root");
    let placed = place
        .send(Path::new(&root), &sealed.bytes, days)
        .map_err(refuse)?;
    let at = now_iso();
    let mut share = json!({"session": id, "at": at, "expiresAt": placed.expires_at,
        "days": days, "diff": parts.diff, "last": parts.last, "key": key.text()});
    holds(&mut share, &sealed);
    for (name, value) in place.kept(&placed).as_object().into_iter().flatten() {
        share[name] = value.clone();
    }
    let link = Link { at: placed.at, key };
    let saved = kept::change(call, |kept| {
        already(kept)?;
        kept.insert(link.id().to_owned(), share);
        Ok(())
    });
    if let Err(failure) = saved {
        // A share this Mac cannot remove later must not stay.
        let left = place.remove(link.id(), placed.owner.as_deref()).err();
        let left = left.map_or("the share was taken back".to_owned(), |_| {
            format!(
                "the share could not be taken back: it is {} at {}, and its link ends at {}",
                link.id(),
                place.name(),
                placed.expires_at
            )
        });
        let message = format!("{}; {left}", failure.message);
        return Err(refuse(Failure::new(failure.code, message)));
    }
    let shared = json!({"id": link.id(), "at": at, "expiresAt": placed.expires_at});
    mark(call, id, shared);
    let how = ("Shared", &*placed.expires_at, &place);
    Ok(said(call, id, &sealed, &link, how))
}

/// The share `named` is, by its id or its session's.
fn known(call: &Call, named: &str) -> Result<(String, Value), Failure> {
    let kept = kept::read(call)?;
    let message = || format!("{named} has no share from this Mac: mesa share list shows them");
    let (id, share) =
        kept::find(&kept, named).ok_or_else(|| Failure::new("not_found", message()))?;
    Ok((id.clone(), share.clone()))
}

/// What a share holds, as `mesa share list` says it.
const HOLDS: [&str; 6] = ["bytes", "turns", "allTurns", "files", "added", "removed"];

fn holds(share: &mut Value, sealed: &Sealed) {
    let data = sealed.data();
    for key in HOLDS {
        share[key] = data[key].clone();
    }
}

fn text<'a>(share: &'a Value, key: &str) -> &'a str {
    share[key].as_str().unwrap_or_default()
}

/// Share `id` of `session` dropped here, and the session's mark when it is of this share.
fn forget(call: &Call, id: &str, session: &str) -> Result<(), Failure> {
    kept::change(call, |kept| {
        kept.remove(id);
        Ok(())
    })?;
    let sessions = path_of(call, "sessions");
    crate::sessions::record::store::update(Path::new(&sessions), session, |record| {
        let this = record
            .get("shared")
            .is_some_and(|shared| shared["id"] == id);
        this.then_some(("shared", None)).into_iter().collect()
    });
    Ok(())
}

/// `mesa share update`: the session as it is now under the same link, its life counted from now.
pub(super) fn update(call: &Call) -> Result<ExitCode, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    person_only("mesa share update").map_err(refuse)?;
    let session = call.arg("session");
    let pinned = switched_on(call, session).map_err(refuse)?;
    let given = parts(call).map_err(refuse)?;
    let days = expires(call).map_err(refuse)?;
    let (id, was) = known(call, session).map_err(refuse)?;
    let session = text(&was, "session");
    let place = Place::of(call, &was).map_err(refuse)?;
    let again = |message: &str| {
        let message = format!("{message}: mesa share remove {id}, then share it again");
        Err(refuse(Failure::usage(message)))
    };
    if let Some(project) = pinned.filter(|_| !place.is_own()) {
        return again(&format!(
            "project {project} shares to your own store alone, and this share is in Mesa's"
        ));
    }
    if kept::ended(&was) {
        return again("this share's link has ended");
    }
    if place.is_own() && days.is_some() {
        return again("a link into your own bucket ends when it was made to");
    }
    let days = days.or(was["days"].as_u64()).unwrap_or(DAYS);
    // What the person left out of the share stays out of it.
    let parts = Parts {
        diff: given.diff && was["diff"] != false,
        last: given.last.or(was["last"].as_u64().map(|n| n as usize)),
    };
    let unread = || Failure::internal("the share's key in the Keychain does not read");
    let key = Key::parse(text(&was, "key")).ok_or_else(|| refuse(unread()))?;
    let sealed = sealed(call, session, &key, &parts)?;
    let at = place::at(&id, &was).ok_or_else(|| refuse(unread()))?;
    if !agreed(call, session, &sealed, &place, days).map_err(refuse)? {
        return Ok(not_shared(call));
    }
    let root = path_of(call, "root");
    let sent = place.replace(Path::new(&root), (&id, &was), &sealed.bytes, days);
    let expires_at = sent.map_err(|failure| {
        if !store::gone(&failure) {
            return refuse(failure);
        }
        let _ = forget(call, &id, session);
        let message = format!("{}: mesa share {session} makes a new link", failure.message);
        refuse(Failure::new("not_found", message))
    })?;
    kept::change(call, |kept| {
        if let Some(share) = kept.get_mut(&id) {
            share["expiresAt"] = json!(expires_at);
            holds(share, &sealed);
            share["days"] = json!(days);
            share["diff"] = json!(parts.diff);
            share["last"] = json!(parts.last);
        }
        Ok(())
    })
    .map_err(refuse)?;
    let shared = json!({"id": id, "at": was["at"], "expiresAt": expires_at});
    mark(call, session, shared);
    let link = Link { at, key };
    let how = ("Updated", &*expires_at, &place);
    Ok(said(call, session, &sealed, &link, how))
}

/// `mesa share remove`: deleted at the store, then here.
pub(super) fn remove(call: &Call) -> Result<ExitCode, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    person_only("mesa share remove").map_err(refuse)?;
    let (id, was) = known(call, call.arg("share")).map_err(refuse)?;
    let (session, store) = (text(&was, "session"), text(&was, "store"));
    let gone = Place::of(call, &was).and_then(|place| place.remove(&id, was["owner"].as_str()));
    // A bucket no longer set, or gone, would keep an ended share in the list for good.
    let left = gone.is_err() && kept::is_own(&was) && kept::ended(&was);
    if !left {
        gone.map_err(refuse)?;
    }
    forget(call, &id, session).map_err(refuse)?;
    let sessions = path_of(call, "sessions");
    let action = Action {
        kind_type: "action",
        kind: "share",
        summary: format!("Removed the share of session {session} from {store}"),
        project: super::command::project(Path::new(&sessions), session),
        session: Some(session.to_owned()),
        inputs: json!({}),
        outputs: json!({"removed": id, "to": {"store": store, "id": id}}),
        ..Action::default()
    };
    let data = json!({"id": id, "session": session, "removed": true, "left": left});
    let mut text = format!("Removed the share of session {session}: its link opens nothing now.");
    if left {
        text +=
            &format!(" Its file could not be deleted: if {store} still exists, delete {id} there.");
    }
    Ok(recorded(
        call.json,
        data,
        &text,
        record_or_warn(call, action),
    ))
}

/// `mesa share link`: the link of a share this Mac made, again.
pub(super) fn link(call: &Call) -> Result<ExitCode, ExitCode> {
    let made = || {
        person_only("mesa share link")?;
        let (id, was) = known(call, call.arg("share"))?;
        let unread = || Failure::internal("the share in the Keychain does not read");
        let at = place::at(&id, &was).ok_or_else(unread)?;
        let key = Key::parse(text(&was, "key")).ok_or_else(unread)?;
        Ok(Link { at, key }.url())
    };
    let url = made().map_err(|failure: Failure| failure.answer(call.json))?;
    Ok(say_data(call.json, &json!({"url": url}), &url))
}

/// `mesa share list`: the shares this Mac made that are still kept, newest first, with no key.
pub(super) fn list(call: &Call) -> Result<ExitCode, ExitCode> {
    use crate::sessions::record::store::{get, project_label, title};
    let kept = kept::read(call).map_err(|failure| failure.answer(call.json))?;
    let sessions = path_of(call, "sessions");
    let sessions = Path::new(&sessions);
    let row = |(id, share): (&String, &Value)| {
        let mut row = Map::from_iter([("id".to_owned(), json!(id))]);
        let facts = ["session", "at", "expiresAt", "store", "diff"];
        for key in facts.into_iter().chain(HOLDS) {
            row.insert(key.to_owned(), share[key].clone());
        }
        row.insert("own".to_owned(), json!(kept::is_own(share)));
        row.insert("ended".to_owned(), json!(kept::ended(share)));
        let session = Value::Object(get(sessions, text(share, "session")).unwrap_or_default());
        let project = session["project"].as_str().map(project_label);
        let title = project.map(|project| title(&session, project));
        row.insert("title".to_owned(), json!(title));
        row.insert("project".to_owned(), json!(project));
        Value::Object(row)
    };
    let mut rows: Vec<Value> = kept.iter().map(row).collect();
    rows.sort_by(|a, b| text(b, "at").cmp(text(a, "at")));
    let line = |r: &Value| {
        let (session, id, at) = (text(r, "session"), text(r, "id"), text(r, "expiresAt"));
        let until = if r["ended"] == true { "ended" } else { "until" };
        format!(
            "{session}  {id}  {until} {at}  {} bytes  {}",
            r["bytes"],
            text(r, "store")
        )
    };
    let lines: Vec<String> = rows.iter().map(line).collect();
    let text = match lines.is_empty() {
        true => "Nothing is shared.".to_owned(),
        false => lines.join("\n"),
    };
    Ok(say_data(call.json, &json!(rows), &text))
}
