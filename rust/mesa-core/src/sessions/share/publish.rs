//! `mesa share <session>` and what follows it: a sealed share sent to Mesa's store, listed, given new
//! bytes under its link, and removed.

use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use super::bundle::Parts;
use super::command::{Sealed, parts, receipt, sealed, switched_on};
use super::kept::{self, Shares};
use super::link::Link;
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
fn agreed(call: &Call, id: &str, sealed: &Sealed, store: &str, days: u64) -> Result<bool, Failure> {
    if call.values.given("yes") {
        return Ok(true);
    }
    let leaves = format!(
        "Session {id}, {}\n{}\nTo {store}, for {}. Anyone with the link can read it.",
        sealed.counts(),
        sealed.notes(),
        counted(days as usize, "day")
    );
    if call.json || !std::io::stdin().is_terminal() {
        let mut details = sealed.data();
        details["store"] = json!(store);
        details["days"] = json!(days);
        let message = format!("{leaves}\nNothing was sent: pass --yes to send it");
        return Err(Failure::usage(message).with(details));
    }
    eprintln!("{leaves}");
    Ok(crate::decisions::guardrail_gate::confirm("Share it?"))
}

fn not_shared(call: &Call) -> ExitCode {
    say_data(call.json, &json!({"outcome": "cancelled"}), "Not shared.")
}

/// The session's record with `shared` set or dropped; a record that is gone needs none.
fn mark(call: &Call, session: &str, shared: Option<Value>) {
    let sessions = path_of(call, "sessions");
    crate::sessions::record::store::update(Path::new(&sessions), session, |_| {
        vec![("shared", shared)]
    });
}

/// What the person has once a share is at the store.
fn said(
    call: &Call,
    session: &str,
    sealed: &Sealed,
    link: &Link,
    (did, at, store): (&str, &str, &str),
) -> ExitCode {
    let summary = format!("{did} the share of session {session} at {store}, until {at}");
    let action = receipt(
        call,
        session,
        summary,
        sealed,
        json!({"store": store, "id": link.id}),
    );
    let mut data = sealed.data();
    data["id"] = json!(link.id);
    data["url"] = json!(link.url());
    data["expiresAt"] = json!(at);
    let text = format!(
        "{}\n{did} session {session}: {}\n{}\nUntil {at}. Anyone with the link can read it; mesa share remove {session} takes it back.",
        link.url(),
        sealed.counts(),
        sealed.notes()
    );
    recorded(call.json, data, &text, record_or_warn(call, action))
}

pub(super) fn share(call: &Call) -> Result<ExitCode, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    let id = call.arg("session");
    let days = expires(call).map_err(refuse)?.unwrap_or(DAYS);
    let parts = parts(call).map_err(refuse)?;
    // Before anything is sent, so a Keychain that does not answer leaves no share nobody can remove.
    let already = |kept: &Shares| match kept::find(kept, id) {
        Some(_) => Err(Failure::usage(format!(
            "session {id} is shared already: mesa share update {id} sends it as it is now, and mesa share remove {id} takes it back"
        ))),
        None => Ok(()),
    };
    already(&kept::read(call).map_err(refuse)?).map_err(refuse)?;
    let key = Key::new().map_err(refuse)?;
    let sealed = sealed(call, id, &key, &parts)?;
    let store = crate::sources::fetch::broker();
    if !agreed(call, id, &sealed, &store, days).map_err(refuse)? {
        return Ok(not_shared(call));
    }
    let root = path_of(call, "root");
    let placed = store::send(&store, Path::new(&root), &sealed.bytes, days).map_err(refuse)?;
    let at = now_iso();
    let share = json!({"session": id, "at": at, "expiresAt": placed.expires_at, "store": store,
        "bytes": sealed.bytes.len(), "days": days, "diff": parts.diff, "last": parts.last,
        "key": key.text(), "owner": placed.owner});
    let saved = kept::change(call, |kept| {
        already(kept)?;
        kept.insert(placed.id.clone(), share);
        Ok(())
    });
    if let Err(failure) = saved {
        // A share this Mac cannot remove later must not stay.
        let left = store::remove(&store, &placed.id, &placed.owner).err();
        let left = left.map_or("the share was taken back".to_owned(), |_| {
            format!(
                "the share could not be taken back and expires at {}",
                placed.expires_at
            )
        });
        let message = format!("{}; {left}", failure.message);
        return Err(refuse(Failure::new(failure.code, message)));
    }
    let shared = json!({"id": placed.id, "at": at, "expiresAt": placed.expires_at});
    mark(call, id, Some(shared));
    let link = Link { id: placed.id, key };
    let how = ("Shared", &*placed.expires_at, &*store);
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

fn text<'a>(share: &'a Value, key: &str) -> &'a str {
    share[key].as_str().unwrap_or_default()
}

/// Share `id` of `session` dropped here.
fn forget(call: &Call, id: &str, session: &str) -> Result<(), Failure> {
    kept::change(call, |kept| {
        kept.remove(id);
        Ok(())
    })?;
    mark(call, session, None);
    Ok(())
}

/// `mesa share update`: the session as it is now under the same link, its life counted from now.
pub(super) fn update(call: &Call) -> Result<ExitCode, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    person_only("mesa share update").map_err(refuse)?;
    let session = call.arg("session");
    switched_on(call, session).map_err(refuse)?;
    let given = parts(call).map_err(refuse)?;
    let days = expires(call).map_err(refuse)?;
    let (id, was) = known(call, session).map_err(refuse)?;
    let session = text(&was, "session");
    let days = days.or(was["days"].as_u64()).unwrap_or(DAYS);
    // What the person left out of the share stays out of it.
    let parts = Parts {
        diff: given.diff && was["diff"] != false,
        last: given.last.or(was["last"].as_u64().map(|n| n as usize)),
    };
    let unread = || Failure::internal("the share's key in the Keychain does not read");
    let key = Key::parse(text(&was, "key")).ok_or_else(|| refuse(unread()))?;
    let sealed = sealed(call, session, &key, &parts)?;
    let (store, owner) = (text(&was, "store"), text(&was, "owner"));
    if !agreed(call, session, &sealed, store, days).map_err(refuse)? {
        return Ok(not_shared(call));
    }
    let root = path_of(call, "root");
    let sent = store::replace(store, Path::new(&root), (&id, owner), &sealed.bytes, days);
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
            share["bytes"] = json!(sealed.bytes.len());
            share["days"] = json!(days);
            share["diff"] = json!(parts.diff);
            share["last"] = json!(parts.last);
        }
        Ok(())
    })
    .map_err(refuse)?;
    let shared = json!({"id": id, "at": was["at"], "expiresAt": expires_at});
    mark(call, session, Some(shared));
    let link = Link { id, key };
    let how = ("Updated", &*expires_at, store);
    Ok(said(call, session, &sealed, &link, how))
}

/// `mesa share remove`: deleted at the store, then here.
pub(super) fn remove(call: &Call) -> Result<ExitCode, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    person_only("mesa share remove").map_err(refuse)?;
    let (id, was) = known(call, call.arg("share")).map_err(refuse)?;
    let (session, store) = (text(&was, "session"), text(&was, "store"));
    store::remove(store, &id, text(&was, "owner")).map_err(refuse)?;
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
    let data = json!({"id": id, "session": session, "removed": true});
    let text = format!("Removed the share of session {session}: its link opens nothing now.");
    Ok(recorded(
        call.json,
        data,
        &text,
        record_or_warn(call, action),
    ))
}

/// `mesa share list`: the shares this Mac made that have not expired, newest first, with no key.
pub(super) fn list(call: &Call) -> Result<ExitCode, ExitCode> {
    let kept = kept::read(call).map_err(|failure| failure.answer(call.json))?;
    let row = |(id, share): (&String, &Value)| {
        let mut row = Map::from_iter([("id".to_owned(), json!(id))]);
        for key in ["session", "at", "expiresAt", "store", "bytes"] {
            row.insert(key.to_owned(), share[key].clone());
        }
        Value::Object(row)
    };
    let mut rows: Vec<Value> = kept.iter().map(row).collect();
    rows.sort_by(|a, b| text(b, "at").cmp(text(a, "at")));
    let line = |r: &Value| {
        let (session, id, at) = (text(r, "session"), text(r, "id"), text(r, "expiresAt"));
        format!(
            "{session}  {id}  until {at}  {} bytes  {}",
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
