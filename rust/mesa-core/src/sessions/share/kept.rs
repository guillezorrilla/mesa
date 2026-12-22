//! The shares this Mac made: one Keychain item per profile, a map of each share's id to what opens,
//! replaces and removes it. Its key and owner token are nowhere else (ADR-0041).

use std::path::Path;

use serde_json::{Map, Value};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::context;
use crate::shared::keychain;

pub(crate) const ACCOUNT: &str = "shares";

/// By id: `{session, at, expiresAt, store, bytes, days, diff, last, key, owner}`.
pub(super) type Shares = Map<String, Value>;

pub(crate) fn service(profile: &str) -> String {
    format!("mesa.{profile}.shares")
}

fn answered<T>(read: Option<Result<T, String>>) -> Result<T, Failure> {
    keychain::answered(read).map_err(Failure::internal)
}

/// Every share kept, expired ones left out.
pub(super) fn read(call: &Call) -> Result<Shares, Failure> {
    let Some(text) = answered(keychain::get(&service(&context::current(call)), ACCOUNT))? else {
        return Ok(Map::new());
    };
    let kept: Option<Shares> = serde_json::from_str(&text).ok();
    let mut kept = kept.ok_or_else(|| {
        Failure::internal("the Keychain item with this profile's shares does not read")
    })?;
    let now = crate::shared::state::now_iso();
    kept.retain(|_, share| share["expiresAt"].as_str().is_some_and(|at| at > &*now));
    Ok(kept)
}

/// `change` made to the shares kept, one command at a time.
pub(super) fn change(
    call: &Call,
    change: impl FnOnce(&mut Shares) -> Result<(), Failure>,
) -> Result<(), Failure> {
    let root = context::path_of(call, "root");
    crate::shared::locked::with_file_lock(&Path::new(&root).join("shares"), || {
        let mut kept = read(call)?;
        change(&mut kept)?;
        let service = service(&context::current(call));
        if kept.is_empty() {
            return answered(keychain::delete(&service, ACCOUNT)).map(drop);
        }
        answered(keychain::set(
            &service,
            ACCOUNT,
            &Value::Object(kept).to_string(),
        ))
    })?
}

/// The one of `kept` that `named` is: a share's id, or its session's.
pub(super) fn find<'a>(kept: &'a Shares, named: &str) -> Option<(&'a String, &'a Value)> {
    kept.iter()
        .find(|(id, share)| *id == named || share["session"] == named)
}

/// The item under profile `to`'s name too, for a rename.
pub(crate) fn copy(from: &str, to: &str) -> Result<(), String> {
    match keychain::answered(keychain::get(&service(from), ACCOUNT))? {
        Some(kept) => keychain::answered(keychain::set(&service(to), ACCOUNT, &kept)),
        None => Ok(()),
    }
}
