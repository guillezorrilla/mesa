//! The shares this Mac made: one Keychain item per profile, a map of each share's id to what opens,
//! replaces and removes it. Its key and owner token are nowhere else (ADR-0041).

use std::path::Path;

use serde_json::{Map, Value};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::context;
use crate::shared::keychain::{self, asked};

pub(crate) const ACCOUNT: &str = "shares";

/// By id: `{session, at, expiresAt, store, days, diff, last, key, audience}` and what it holds (`HOLDS`), with
/// `owner` in Mesa's store, or `bucket` and `address` in the person's own.
pub(super) type Shares = Map<String, Value>;

pub(crate) fn service(profile: &str) -> String {
    format!("mesa.{profile}.shares")
}

/// Whether `share`'s link opens nothing any more.
pub(super) fn ended(share: &Value) -> bool {
    let now = crate::shared::state::now_iso();
    share["expiresAt"].as_str().is_none_or(|at| at <= &*now)
}

/// Whether `share` is in the person's own bucket.
pub(super) fn is_own(share: &Value) -> bool {
    !share["bucket"].is_null()
}

/// Every share kept. Mesa's store deletes what expired; in the person's bucket the file stays until
/// they remove it, so it is kept here too.
pub(super) fn read(call: &Call) -> Result<Shares, Failure> {
    let Some(text) = asked(keychain::get(&service(&context::current(call)), ACCOUNT))? else {
        return Ok(Map::new());
    };
    let kept: Option<Shares> = serde_json::from_str(&text).ok();
    let mut kept = kept.ok_or_else(|| {
        Failure::internal(keychain::said(
            "the Keychain item with this profile's shares does not read",
        ))
    })?;
    kept.retain(|_, share| is_own(share) || !ended(share));
    Ok(kept)
}

/// `change` made to the shares kept, one command at a time.
pub(super) fn change(
    call: &Call,
    change: impl FnOnce(&mut Shares) -> Result<(), Failure>,
) -> Result<(), Failure> {
    alone(call, || {
        let mut kept = read(call)?;
        change(&mut kept)?;
        let service = service(&context::current(call));
        if kept.is_empty() {
            return asked(keychain::delete(&service, ACCOUNT)).map(drop);
        }
        asked(keychain::set(
            &service,
            ACCOUNT,
            &Value::Object(kept).to_string(),
        ))
    })
}

/// `f` while no other command changes the shares or the buckets' keys. It is never taken inside itself.
pub(super) fn alone<T>(call: &Call, f: impl FnOnce() -> Result<T, Failure>) -> Result<T, Failure> {
    let root = context::path_of(call, "root");
    crate::shared::locked::with_file_lock(&Path::new(&root).join("shares"), f)?
}

/// The one of `kept` that `named` is: a share's id, or its session's, the one still open first.
pub(super) fn find<'a>(kept: &'a Shares, named: &str) -> Option<(&'a String, &'a Value)> {
    let mut found = kept
        .iter()
        .filter(|(id, share)| *id == named || share["session"] == named);
    let first = found.clone().next();
    found.find(|(_, share)| !ended(share)).or(first)
}

/// The shares and the bucket's key under profile `to`'s name too, for a rename.
pub(crate) fn copy(from: &str, to: &str) -> Result<(), String> {
    for account in [ACCOUNT, super::bucket::keys::ACCOUNT] {
        if let Some(kept) = keychain::answered(keychain::get(&service(from), account))? {
            keychain::answered(keychain::set(&service(to), account, &kept))?;
        }
    }
    Ok(())
}
