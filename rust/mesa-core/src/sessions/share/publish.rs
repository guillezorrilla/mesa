//! `mesa share <session>` and `mesa share update`: a sealed share sent to its store, and given new
//! bytes under its link.

use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use super::audience::Audience;
use super::kept::{self, Shares};
use super::link::Link;
use super::manage::{HOLDS, forget, known, link_of};
use super::place::Place;
use super::seal::Key;
use super::seal::bundle::Parts;
use super::seal::scope::{Scope, scope};
use super::seal::sealing::{Sealed, parts, receipt, sealed, tell};
use super::{company, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::impact::report::counted;
use crate::profile::context::{path_of, person_only};
use crate::receipts::write::{record_or_warn, recorded};
use crate::shared::formats::js_json::str_of;
use crate::shared::state::now_iso;

/// How long a share lasts, and the longest it may (apps/broker/src/shares/limits.ts).
pub(super) const DAYS: u64 = 7;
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
    (sealed, audience): (&Sealed, &Audience),
    place: &Place,
    days: u64,
) -> Result<bool, Failure> {
    if call.values.given("yes") && (sealed.expected.is_empty() || call.values.given("expect")) {
        return Ok(true);
    }
    let store = place.name();
    let pays = match place.is_own() {
        true => " You pay your provider for each download.",
        false => "",
    };
    let leaves = format!(
        "Session {id}, {}\n{}\nTo {store}, for {}. {}.{pays}",
        sealed.counts(),
        sealed.notes(),
        counted(days as usize, "day"),
        audience.reads("the link")
    );
    if call.json || !std::io::stdin().is_terminal() {
        let mut details = sealed.data();
        details["store"] = json!(store);
        details["own"] = json!(place.is_own());
        details["ownServer"] = json!(place.is_own_server());
        details["days"] = json!(days);
        details["reason"] = json!("not_agreed");
        let confirm = if sealed.expected.is_empty() {
            String::new()
        } else {
            details["expect"] = json!(sealed.expected);
            format!(" --expect={}", sealed.expected)
        };
        let message = format!("{leaves}\nNothing was sent: pass --yes{confirm} to send it");
        return Err(Failure::usage(message).with(details));
    }
    eprintln!("{leaves}");
    Ok(crate::decisions::guardrail::gate::confirm("Share it?"))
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
    (sealed, audience): (&Sealed, &Audience),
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
    data["ownServer"] = json!(place.is_own_server());
    data["url"] = json!(link.url());
    data["expiresAt"] = json!(at);
    let action_of = match did {
        "Shared" => "share.made",
        _ => "share.updated",
    };
    tell(call, action_of, session, place.is_own(), &data);
    let stays = match place.is_own() {
        true => {
            " The file stays in your bucket after that, until you remove the share or a lifecycle rule of the bucket deletes it. You pay your provider for each download."
        }
        false if place.is_own_server() => " The link opens in Mesa, not in a browser.",
        false => "",
    };
    let text = format!(
        "{}\n{did} session {session}: {}\n{}\nUntil {at}. {}; mesa share remove {session} takes it back.{stays}",
        link.url(),
        sealed.counts(),
        sealed.notes(),
        audience.reads("the link")
    );
    recorded(call.json, data, &text, record_or_warn(call, action))
}

pub(super) fn share(call: &Call, scope: &Scope) -> Result<ExitCode, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    let id = call.arg("session");
    let days = expires(call).map_err(refuse)?.unwrap_or(DAYS);
    let audience = Audience::chosen(call.values.value("audience")).map_err(refuse)?;
    let place = Place::chosen(call, scope.pinned.as_deref()).map_err(refuse)?;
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
    let sealed = sealed(call, scope, (&key, &audience), &parts, Some(&place))?;
    if !agreed(call, id, (&sealed, &audience), &place, days).map_err(refuse)? {
        return Ok(not_shared(call));
    }
    let mut share =
        json!({"session":id,"diff":parts.diff,"last":parts.last,"audience":audience.name()});
    holds(&mut share, &sealed);
    let (link, at, expires_at) =
        upload(call, &place, key, &sealed.bytes, days, share, already).map_err(refuse)?;
    let shared = json!({"id":link.id(),"at":at,"expiresAt":expires_at});
    mark(call, id, shared);
    Ok(said(
        call,
        id,
        (&sealed, &audience),
        &link,
        ("Shared", &expires_at, &place),
    ))
}

/// Keep ownership in the Keychain, or take back the upload before returning an error.
pub(super) fn upload(
    call: &Call,
    place: &Place,
    key: Key,
    bytes: &[u8],
    days: u64,
    mut share: Value,
    check: impl FnOnce(&Shares) -> Result<(), Failure>,
) -> Result<(Link, String, String), Failure> {
    let root = path_of(call, "root");
    let placed = place.send(Path::new(&root), bytes, days)?;
    let at = now_iso();
    share["at"] = json!(at);
    share["expiresAt"] = json!(placed.expires_at);
    share["days"] = json!(days);
    share["key"] = json!(key.text());
    for (name, value) in place.kept(&placed).as_object().into_iter().flatten() {
        share[name] = value.clone();
    }
    let link = Link { at: placed.at, key };
    let saved = kept::change(call, |kept| {
        check(kept)?;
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
        return Err(Failure::new(failure.code, message));
    }
    Ok((link, at, placed.expires_at))
}

fn holds(share: &mut Value, sealed: &Sealed) {
    let data = sealed.data();
    for key in HOLDS {
        share[key] = data[key].clone();
    }
}

/// `mesa share update`: the session as it is now under the same link, its life counted from now.
pub(super) fn update(call: &Call) -> Result<ExitCode, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    person_only("mesa share update").map_err(refuse)?;
    let session = call.arg("session");
    let given = parts(call).map_err(refuse)?;
    let days = expires(call).map_err(refuse)?;
    let (id, was) = known(call, session).map_err(refuse)?;
    if was["kind"] == "apiRequest" {
        return Err(refuse(Failure::usage(
            "Review and share the request again to make a new link.",
        )));
    }
    let session = str_of(&was, "session");
    let scope = scope(call, session).map_err(refuse)?;
    company::may_keep(&was).map_err(|failure| {
        let message = format!(
            "{}: mesa share remove {id}, then make a new one",
            failure.message
        );
        refuse(Failure { message, ..failure })
    })?;
    let audience = Audience::of(&was).map_err(refuse)?;
    let place = Place::of(call, &was).map_err(refuse)?;
    let again = |message: &str| {
        let message = format!("{message}: mesa share remove {id}, then share it again");
        Err(refuse(Failure::usage(message)))
    };
    if let Some(project) = scope.pinned.as_ref().filter(|_| !place.is_own()) {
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
    let unread = || {
        Failure::internal(crate::shared::keychain::said(
            "the share's key in the Keychain does not read",
        ))
    };
    let link = link_of(&id, &was).ok_or_else(|| refuse(unread()))?;
    let sealed = sealed(call, &scope, (&link.key, &audience), &parts, Some(&place))?;
    if !agreed(call, session, (&sealed, &audience), &place, days).map_err(refuse)? {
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
    let how = ("Updated", &*expires_at, &place);
    Ok(said(call, session, (&sealed, &audience), &link, how))
}
