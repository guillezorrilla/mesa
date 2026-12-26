//! vault/mount/binding.ts `vaultBinding`: the one live Mesa session a vault server serves (and a
//! decision call, decisions/scope.ts), from the MESA_SESSION_ID and MESA_PROFILE its window
//! passed on, read anew on every request: unknown, another profile's, or ended is refused.

use std::path::Path;

use serde_json::{Map, Value};

use crate::cli::dispatch::Call;

type Record = Map<String, Value>;

/// Why no session is served: a refusal, or the store's failure (what `vaultBinding` throws).
pub enum Unbound {
    Refused(String),
    Threw(String),
}

/// `vaultBinding` for session `id` with MESA_PROFILE `window_profile` (`None`: unset): the
/// session served, or why none. `None` for a record this port cannot read.
pub fn binding(
    call: &Call,
    id: &str,
    window_profile: Option<&str>,
) -> Option<Result<Record, Unbound>> {
    let profile = crate::profile::context::current(call);
    let dir = crate::profile::context::path_of(call, "sessions");
    let dir = Path::new(&dir);
    // callerOf: the window's profile, else this one.
    let session = if window_profile.unwrap_or(&profile) == profile {
        crate::sessions::record::store::find(dir, id)?.ok()?
    } else {
        None
    };
    let Some(session) = session else {
        let other = window_profile.filter(|p| !p.is_empty() && *p != profile);
        return Some(Err(Unbound::Refused(match other {
            Some(p) => format!("session {id} is profile {p}'s, not {profile}'s"),
            None => format!("profile {profile} has no session {id}: it is unknown or was removed"),
        })));
    };
    let ended = |r: &Record| {
        r.get("endedAt")
            .is_some_and(crate::shared::formats::js_json::truthy)
    };
    let served = if session.get("background") == Some(&Value::Bool(true)) && ended(&session) {
        match last_resume(dir, session)? {
            Ok(r) => r,
            Err(message) => return Some(Err(Unbound::Threw(message))),
        }
    } else {
        session
    };
    if ended(&served) {
        let at = served
            .get("endedAt")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let id = served["id"].as_str().unwrap_or_default();
        return Some(Err(Unbound::Refused(format!("session {id} ended at {at}"))));
    }
    Some(Ok(served))
}

/// `lastResume`: a background Claude process keeps the binding it was started with, also once a
/// Mesa resume attaches to it under a new record: the last record resuming it (holders.ts
/// `resumerOf`: its `resumedBy`, else the first record in the store resumed from it). `Err` is
/// the store's failure to list.
fn last_resume(dir: &Path, record: Record) -> Option<Result<Record, String>> {
    let next = match record.get("resumedBy").and_then(Value::as_str) {
        Some(id) => Some(id.to_owned()),
        None => {
            let all = match crate::sessions::record::store::listed(dir) {
                Ok(all) => all,
                Err(failed) => return Some(Err(failed.message)),
            };
            all.iter()
                .find(|x| {
                    x.get("resumedFrom").is_some() && x.get("resumedFrom") == record.get("id")
                })
                .and_then(|x| Some(x.get("id")?.as_str()?.to_owned()))
        }
    };
    let resumed = match next {
        None => None,
        Some(id) => crate::sessions::record::store::find(dir, &id)?.ok()?,
    };
    match resumed {
        Some(r) => last_resume(dir, r),
        None => Some(Ok(record)),
    }
}
