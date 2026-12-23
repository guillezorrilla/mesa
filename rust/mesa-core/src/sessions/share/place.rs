//! Where a share is kept (CONTEXT.md, Share store): Mesa's own store, or the person's bucket.

use std::path::Path;

use serde_json::{Value, json};

use super::bucket::sigv4::Keys;
use super::bucket::{Bucket, MAX_DAYS};
use super::link::{Address, At};
use super::seal::SEALED_MAX;
use super::{company, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// What a request to a store is for, which its refusals depend on.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum To {
    Send,
    Open,
    Remove,
}

pub(super) enum Place {
    /// The Broker's address.
    Mesa(String),
    Own(Bucket, Keys),
}

/// What sending a share gave.
pub(super) struct Placed {
    pub at: At,
    /// What replacing and removing it takes at Mesa's store.
    pub owner: Option<String>,
    pub expires_at: String,
}

impl Place {
    /// Where a new share goes: `--store`, else the profile's choice, but always the person's bucket
    /// when a project is `pinned` to it.
    pub(super) fn chosen(call: &Call, pinned: Option<&str>) -> Result<Place, Failure> {
        let given = call.values.value("store");
        if let Some(other) = given.filter(|s| !["mesa", "own"].contains(s)) {
            let message = format!("--store is mesa or own, not {other}");
            return Err(Failure::usage(message));
        }
        let own = |failed: &dyn Fn(Failure) -> Failure| {
            company::may_use(true)?;
            let (bucket, keys) = super::bucket::own::opened(call).map_err(failed)?;
            company::may_fill(&bucket)?;
            Ok(Place::Own(bucket, keys))
        };
        if let Some(project) = pinned {
            if given == Some("mesa") {
                let message = format!(
                    "project {project} shares to your own store alone: its mesa.yaml says sharing.store: own"
                );
                return Err(Failure::usage(message));
            }
            return own(&|failure| {
                let message = format!(
                    "project {project} shares to your own store alone, and {}",
                    failure.message
                );
                Failure { message, ..failure }
            });
        }
        let config = crate::profile::config::opened(call)?;
        let store = given.or(config["sharing"]["store"].as_str());
        if store == Some("own") {
            return own(&|failure| failure);
        }
        company::may_use(false)?;
        Ok(Place::Mesa(crate::sources::fetch::broker()))
    }

    /// Where `share`, one of this Mac's, is.
    pub(super) fn of(call: &Call, share: &Value) -> Result<Place, Failure> {
        if !super::kept::is_own(share) {
            let store = share["store"].as_str().unwrap_or_default();
            return Ok(Place::Mesa(store.to_owned()));
        }
        let bucket = Bucket::of(&share["bucket"])
            .ok_or_else(|| Failure::internal("this share's bucket does not read"))?;
        let none = || {
            Failure::usage(crate::shared::keychain::said(&format!(
                "this share is in {}, whose access key is not in the Keychain: set that bucket again to change it, or remove it once its link has ended and delete the file there yourself",
                bucket.shown()
            )))
        };
        let keys = super::bucket::keys::of(call, &bucket)?.ok_or_else(none)?;
        Ok(Place::Own(bucket, keys))
    }

    pub(super) fn name(&self) -> String {
        match self {
            Place::Mesa(store) => store.clone(),
            Place::Own(bucket, _) => bucket.shown(),
        }
    }

    pub(super) fn is_own(&self) -> bool {
        matches!(self, Place::Own(..))
    }

    /// Whether it is a server other than Mesa's, whose shares the page of a link cannot read.
    pub(super) fn is_own_server(&self) -> bool {
        own_server(self.is_own(), &self.name())
    }

    /// The most bytes a sealed share may have here: a company's own Broker says it itself.
    pub(super) fn most(&self) -> usize {
        let Place::Mesa(store) = self else {
            return SEALED_MAX;
        };
        if crate::sources::fetch::is_mesas(store) {
            return SEALED_MAX;
        }
        let about = crate::sources::about::look(store).ok();
        let most = about.and_then(|about| about["shareMaxBytes"].as_u64());
        most.map_or(SEALED_MAX, |n| n as usize)
    }

    /// What this Mac keeps of a share here, over what every share has.
    pub(super) fn kept(&self, placed: &Placed) -> Value {
        match (self, &placed.at) {
            (Place::Own(bucket, _), At::Bucket(address)) => {
                json!({"store": self.name(), "bucket": bucket.value(), "address": address.url})
            }
            _ => json!({"store": self.name(), "owner": placed.owner}),
        }
    }

    /// `days`, or the refusal of more than a link here lasts.
    pub(super) fn lasts(&self, days: u64) -> Result<u64, Failure> {
        if self.is_own() && days > MAX_DAYS {
            let message = format!("a link into your own bucket ends after {MAX_DAYS} days at most");
            return Err(Failure::usage(message));
        }
        Ok(days)
    }

    /// A new share of `sealed`, whose link ends in `days`.
    pub(super) fn send(&self, root: &Path, sealed: &[u8], days: u64) -> Result<Placed, Failure> {
        match self {
            Place::Mesa(store) => store::send(store, root, sealed, days),
            Place::Own(bucket, keys) => {
                let id = super::seal::new_id()?;
                let (address, expires_at) = bucket.address(keys, &id, days)?;
                with_file(root, sealed, |file| {
                    bucket.call(keys, To::Send, &id, Some(file))
                })?;
                Ok(Placed {
                    at: At::Bucket(address),
                    owner: None,
                    expires_at,
                })
            }
        }
    }

    /// Share `id` holding `sealed` instead: when its link ends, which in a bucket does not move.
    pub(super) fn replace(
        &self,
        root: &Path,
        (id, was): (&str, &Value),
        sealed: &[u8],
        days: u64,
    ) -> Result<String, Failure> {
        let text = |key: &str| was[key].as_str().unwrap_or_default();
        match self {
            Place::Mesa(store) => store::replace(store, root, (id, text("owner")), sealed, days),
            Place::Own(bucket, keys) => {
                with_file(root, sealed, |file| {
                    bucket.call(keys, To::Send, id, Some(file))
                })?;
                Ok(text("expiresAt").to_owned())
            }
        }
    }

    pub(super) fn remove(&self, id: &str, owner: Option<&str>) -> Result<(), Failure> {
        match self {
            Place::Mesa(store) => store::remove(store, id, owner.unwrap_or_default()),
            Place::Own(bucket, keys) => bucket.call(keys, To::Remove, id, None),
        }
    }
}

/// Whether `store`, no bucket of the person's `own`, is a server other than Mesa's.
pub(super) fn own_server(own: bool, store: &str) -> bool {
    !own && !crate::sources::fetch::is_mesas(store)
}

/// Where the bytes of `share`, one of this Mac's, are for its link.
pub(super) fn at(id: &str, share: &Value) -> Option<At> {
    match share["address"].as_str() {
        Some(address) => Address::parse(address).map(At::Bucket),
        None => Some(At::Mesa(id.to_owned())),
    }
}

/// `sealed` in a file of the profile while `f` sends it: curl's options have its stdin.
pub(super) fn with_file<R>(
    root: &Path,
    sealed: &[u8],
    f: impl FnOnce(&Path) -> Result<R, Failure>,
) -> Result<R, Failure> {
    let unwritten = || Failure::internal("the sealed share could not be written to the profile");
    let name = crate::shared::state::uuid().ok_or_else(unwritten)?;
    let file = root.join(format!(".share-{name}.tmp"));
    crate::shared::state::create_atomic(&file, sealed, 0o600).ok_or_else(unwritten)?;
    let done = f(&file);
    let _ = std::fs::remove_file(&file);
    done
}
