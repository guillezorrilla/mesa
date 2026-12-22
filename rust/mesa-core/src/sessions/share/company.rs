//! What the company says of sharing (ADR-0043): whether a session may be shared, and which store its
//! share may be in.

use serde_json::{Value, json};

use super::bucket::Bucket;
use super::kept;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::managed::{self, rules};

/// Refuses to share a session at all.
pub(super) fn may_share() -> Result<(), Failure> {
    let key = "sharing.audience";
    rules::on("sharing.enabled")?;
    // Until Mesa can seal a share for the company alone, none is made.
    match managed::current()?.is_some_and(|m| m.only(key) == "company") {
        true => Err(rules::blocked(
            key,
            "A share that anyone with its link can read is not allowed",
        )),
        false => Ok(()),
    }
}

/// Refuses the person's `own` bucket, or Mesa's store, when the company chose the other.
pub(super) fn may_use(own: bool) -> Result<(), Failure> {
    let key = "sharing.store";
    let Some(managed) = managed::current()? else {
        return Ok(());
    };
    match (managed.profile(key).and_then(Value::as_str), own) {
        (Some("own"), false) => Err(rules::blocked(key, "Mesa's share store is not allowed")),
        (Some("mesa"), true) => Err(rules::blocked(key, "A bucket of your own is not allowed")),
        _ => Ok(()),
    }
}

/// The company's bucket, when it set one.
pub(super) fn bucket() -> Result<Option<Bucket>, Failure> {
    let managed = managed::current()?;
    let set = managed.as_ref().and_then(|m| m.profile("sharing.bucket"));
    Ok(set.and_then(Bucket::of))
}

/// Refuses to set up a bucket when the company turned sharing off or chose where shares go. Of its own
/// bucket a person makes the key alone: `key_of` names the bucket when nothing else is made.
pub(crate) fn may_set_up(key_of: Option<&str>) -> Result<(), Failure> {
    rules::on("sharing.enabled")?;
    may_use(true)?;
    match bucket()? {
        Some(theirs) if key_of == Some(theirs.name()) => Ok(()),
        Some(theirs) => {
            let what = format!("A bucket other than {} is not allowed", theirs.shown());
            Err(rules::blocked("sharing.bucket", &what))
        }
        None => Ok(()),
    }
}

/// Refuses `given` when the company's bucket is another one, or another folder of it.
pub(super) fn may_fill(given: &Bucket) -> Result<(), Failure> {
    match bucket()?.is_some_and(|theirs| theirs.value() != given.value()) {
        true => {
            let what = format!("The bucket {} is not allowed", given.shown());
            Err(rules::blocked("sharing.bucket", &what))
        }
        false => Ok(()),
    }
}

/// Refuses new bytes for `share`, one already made: the rules came after it.
pub(super) fn may_keep(share: &Value) -> Result<(), Failure> {
    may_share()?;
    may_use(kept::is_own(share))?;
    match Bucket::of(&share["bucket"]) {
        Some(bucket) => may_fill(&bucket),
        None => rules::broker(share["store"].as_str().unwrap_or_default()),
    }
}

/// The shares of this Mac that the rules would refuse now, for `mesa doctor`.
pub(crate) fn refused(call: &Call) -> Vec<Value> {
    let kept = kept::read(call).unwrap_or_default();
    let refused = kept.iter().filter_map(|(id, share)| {
        let why = may_keep(share).err()?;
        Some(json!({"id": id, "session": share["session"], "why": why.message}))
    });
    refused.collect()
}
