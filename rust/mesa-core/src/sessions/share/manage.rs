//! The shares this Mac made: found, listed, their link given again, and removed.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use super::link::Link;
use super::place::Place;
use super::seal::Key;
use super::{audience, kept};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::profile::context::{path_of, person_only};
use crate::receipts::write::{Action, record_or_warn, recorded};
use crate::shared::formats::js_json::str_of;

/// The share `named` is, by its id or its session's.
pub(super) fn known(call: &Call, named: &str) -> Result<(String, Value), Failure> {
    let kept = kept::read(call)?;
    let message = || format!("{named} has no share from this Mac: mesa share list shows them");
    let (id, share) =
        kept::find(&kept, named).ok_or_else(|| Failure::new("not_found", message()))?;
    Ok((id.clone(), share.clone()))
}

/// What a share holds, as `mesa share list` says it.
pub(super) const HOLDS: [&str; 7] = [
    "crewCount",
    "bytes",
    "turns",
    "allTurns",
    "files",
    "added",
    "removed",
];

/// Share `id` of `session` dropped here, and the session's mark when it is of this share.
pub(super) fn forget(call: &Call, id: &str, session: &str) -> Result<(), Failure> {
    let mut own = false;
    kept::change(call, |kept| {
        own = kept.remove(id).is_some_and(|share| kept::is_own(&share));
        Ok(())
    })?;
    if own {
        // A key left behind goes with the next share that does.
        let _ = super::bucket::keys::sweep(call);
    }
    if session.is_empty() {
        return Ok(());
    }
    let sessions = path_of(call, "sessions");
    crate::sessions::record::store::update(Path::new(&sessions), session, |record| {
        let this = record
            .get("shared")
            .is_some_and(|shared| shared["id"] == id);
        this.then_some(("shared", None)).into_iter().collect()
    });
    Ok(())
}

/// The link of `share`, one of this Mac's; none when what is kept of it does not read.
pub(super) fn link_of(id: &str, share: &Value) -> Option<Link> {
    Some(Link {
        at: super::place::at(id, share)?,
        key: Key::parse(str_of(share, "key"))?,
    })
}

/// `mesa share remove`: deleted at the store, then here.
pub(super) fn remove(call: &Call) -> Result<ExitCode, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    person_only("mesa share remove").map_err(refuse)?;
    let (id, was) = known(call, call.arg("share")).map_err(refuse)?;
    let (session, store) = (str_of(&was, "session"), str_of(&was, "store"));
    let gone = Place::of(call, &was).and_then(|place| place.remove(&id, was["owner"].as_str()));
    // A bucket no longer set, or gone, would keep an ended share in the list for good.
    let left = gone.is_err() && kept::is_own(&was) && kept::ended(&was);
    if !left {
        gone.map_err(refuse)?;
    }
    forget(call, &id, session).map_err(refuse)?;
    super::seal::sealing::tell(
        call,
        "share.removed",
        session,
        kept::is_own(&was),
        &json!({"audience": was["audience"]}),
    );
    let subject = if session.is_empty() {
        "an API request".to_owned()
    } else {
        format!("session {session}")
    };
    let action = Action {
        kind_type: "action",
        kind: "share",
        summary: format!("Removed the share of {subject} from {store}"),
        project: super::seal::sealing::project(call, session),
        session: (!session.is_empty()).then(|| session.to_owned()),
        inputs: json!({}),
        outputs: json!({"removed": id, "to": {"store": store, "id": id}}),
        ..Action::default()
    };
    let data = json!({"id": id, "session": session, "removed": true, "left": left});
    let mut text = format!("Removed the share of {subject}: its link opens nothing now.");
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
        let unread = || {
            Failure::internal(crate::shared::keychain::said(
                "the share in the Keychain does not read",
            ))
        };
        Ok(link_of(&id, &was).ok_or_else(unread)?.url())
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
        let server = super::place::own_server(kept::is_own(share), str_of(share, "store"));
        row.insert("ownServer".to_owned(), json!(server));
        row.insert("audience".to_owned(), json!(audience::name_of(share)));
        row.insert("ended".to_owned(), json!(kept::ended(share)));
        if share["kind"] == "apiRequest" {
            row.insert("kind".into(), json!("apiRequest"));
            row.insert("title".into(), json!("API request"));
            row.insert("session".into(), json!(""));
            row.insert("project".into(), Value::Null);
            return Value::Object(row);
        }
        let session = Value::Object(get(sessions, str_of(share, "session")).unwrap_or_default());
        let project = session["project"].as_str().map(project_label);
        let title = project.map(|project| title(&session, project));
        row.insert("title".to_owned(), json!(title));
        row.insert("project".to_owned(), json!(project));
        Value::Object(row)
    };
    let mut rows: Vec<Value> = kept.iter().map(row).collect();
    rows.sort_by(|a, b| str_of(b, "at").cmp(str_of(a, "at")));
    let line = |r: &Value| {
        let (session, id, at) = (
            str_of(r, "session"),
            str_of(r, "id"),
            str_of(r, "expiresAt"),
        );
        let session = if r["kind"] == "apiRequest" {
            "API request"
        } else {
            session
        };
        let until = if r["ended"] == true { "ended" } else { "until" };
        format!(
            "{session}  {id}  {until} {at}  {} bytes  {}",
            r["bytes"],
            str_of(r, "store")
        )
    };
    let lines: Vec<String> = rows.iter().map(line).collect();
    let text = match lines.is_empty() {
        true => "Nothing is shared.".to_owned(),
        false => lines.join("\n"),
    };
    Ok(say_data(call.json, &json!(rows), &text))
}
