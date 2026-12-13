//! Whose context a decision call may use (decisions/scope.ts `decisionBinding` over
//! vault/mount/binding.ts `vaultBinding`): inside a Mesa window its own session only, outside one
//! the session named; a stopped, removed or foreign session is refused.

use std::path::Path;

use serde_json::{Map, Value};

use crate::dispatch::Call;

type Record = Map<String, Value>;

/// `resumerOf`: the record that resumed `r`, by its own link or the resume's.
fn resumer(dir: &Path, r: &Record) -> Option<Option<String>> {
    if let Some(by) = r.get("resumedBy").and_then(Value::as_str) {
        return Some(Some(by.to_owned()));
    }
    let id = r.get("id")?;
    let all = crate::records::readable(dir)?;
    Some(
        all.iter()
            .find(|x| x.get("resumedFrom") == Some(id))
            .and_then(|x| x["id"].as_str().map(str::to_owned)),
    )
}

/// `lastResume`: a background Claude process keeps its binding through each resume.
fn last_resume(dir: &Path, r: Record) -> Option<Record> {
    let Some(next) = resumer(dir, &r)? else {
        return Some(r);
    };
    match crate::records::find(dir, &next)?.ok()? {
        Some(resumed) => last_resume(dir, resumed),
        None => Some(r),
    }
}

/// `decisionBinding(ctx, given)`: the live session, or why none (a usage refusal). `None` for
/// a record this port cannot read.
pub fn binding(call: &Call, given: Option<&str>) -> Option<Result<Record, String>> {
    let profile = crate::profile::name(call)?;
    let given = given.filter(|g| !g.is_empty());
    let caller = crate::profile::window_id();
    if let (Some(c), Some(g)) = (&caller, given)
        && g != c
    {
        return Some(Err(format!(
            "session {c} uses only its own context, not session {g}'s"
        )));
    }
    let Some(id) = caller.clone().or(given.map(str::to_owned)) else {
        return Some(Err(
            "not in a Mesa session: name one with --session <id>".into()
        ));
    };
    let window_profile = if caller.is_some() {
        std::env::var("MESA_PROFILE").ok().filter(|p| !p.is_empty())
    } else {
        Some(profile.clone())
    };
    let other = window_profile.filter(|p| *p != profile);
    let dir = std::path::PathBuf::from(crate::profile::path(call, "sessions")?);
    let session = match &other {
        Some(_) => None,
        None => crate::records::find(&dir, &id)?.ok()?,
    };
    let Some(session) = session else {
        return Some(Err(match other {
            Some(p) => format!("session {id} is profile {p}'s, not {profile}'s"),
            None => format!("profile {profile} has no session {id}: it is unknown or was removed"),
        }));
    };
    let served = if session.get("background") == Some(&Value::Bool(true))
        && session.get("endedAt").is_some_and(|e| !e.is_null())
    {
        last_resume(&dir, session)?
    } else {
        session
    };
    if let Some(ended) = served.get("endedAt").and_then(Value::as_str) {
        let id = served["id"].as_str().unwrap_or_default();
        return Some(Err(format!("session {id} ended at {ended}")));
    }
    Some(Ok(served))
}
