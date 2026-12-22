//! The access keys of the person's buckets, in one Keychain item per profile: the key of the bucket
//! that is set, and of each bucket before it while a share of this Mac is still in it. A key goes to
//! the bucket it was given for and no other.

use std::path::Path;

use serde_json::{Map, Value, json};

use super::bucket::Bucket;
use super::kept::{self, service};
use super::sigv4::Keys;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::context::{current, path_of};
use crate::shared::keychain::{self, asked};

/// Its item: `{access, secret, of}`, `of` being the bucket's place, and `before`, by place the
/// `{access, secret}` of the others.
pub(crate) const ACCOUNT: &str = "bucket";

fn unread() -> Failure {
    Failure::internal("the bucket's key in the Keychain does not read")
}

fn read(call: &Call) -> Result<Option<Value>, Failure> {
    let Some(text) = asked(keychain::get(&service(&current(call)), ACCOUNT))? else {
        return Ok(None);
    };
    let mut item: Value = serde_json::from_str(&text).map_err(|_| unread())?;
    if !item.is_object() {
        return Err(unread());
    }
    // An item from before Mesa wrote whose key it is: the bucket in the profile's own config.
    if item["of"].is_null() {
        let own = crate::profile::config::opened_own(call)?;
        item["of"] = json!(super::own::bucket(&own).map(|b| b.place()));
    }
    Ok(Some(item))
}

/// The key of `bucket`, if this Mac has it.
pub(super) fn of(call: &Call, bucket: &Bucket) -> Result<Option<Keys>, Failure> {
    let Some(item) = read(call)? else {
        return Ok(None);
    };
    let place = bucket.place();
    let key = match item["of"] == place {
        true => &item,
        false => &item["before"][&place],
    };
    if key.is_null() {
        return Ok(None);
    }
    let text = |name: &str| key[name].as_str().map(str::to_owned);
    let both = text("access").zip(text("secret"));
    let (access, secret) = both.ok_or_else(unread)?;
    Ok(Some(Keys { access, secret }))
}

/// Keeps `keys` as the ones of `bucket`, which is the one set now.
pub(super) fn keep(call: &Call, bucket: &Bucket, keys: &Keys) -> Result<(), Failure> {
    alone(call, || {
        let was = read(call)?.unwrap_or_default();
        let mut before = was["before"].as_object().cloned().unwrap_or_default();
        if let Some(place) = was["of"].as_str() {
            let key = json!({"access": was["access"], "secret": was["secret"]});
            before.insert(place.to_owned(), key);
        }
        before.remove(&bucket.place());
        let item = json!({"access": keys.access, "secret": keys.secret, "of": bucket.place()});
        write(call, item, before)
    })
}

/// Drops the key of each bucket before the one set now that no share is in any more.
pub(super) fn sweep(call: &Call) -> Result<(), Failure> {
    alone(call, || {
        let Some(mut item) = read(call)? else {
            return Ok(());
        };
        match item["before"].take() {
            Value::Object(before) if !before.is_empty() => write(call, item, before),
            _ => Ok(()),
        }
    })
}

/// `item` written with those of `before` that still have a share.
fn write(call: &Call, mut item: Value, mut before: Map<String, Value>) -> Result<(), Failure> {
    let shares = kept::read(call)?;
    let places = shares.values().filter_map(|s| Bucket::of(&s["bucket"]));
    let places: Vec<String> = places.map(|b| b.place()).collect();
    before.retain(|place, _| places.contains(place));
    item["before"] = Value::Object(before);
    let service = service(&current(call));
    asked(keychain::set(&service, ACCOUNT, &item.to_string())).map(drop)
}

fn alone<T>(call: &Call, f: impl FnOnce() -> Result<T, Failure>) -> Result<T, Failure> {
    let root = path_of(call, "root");
    crate::shared::locked::with_file_lock(&Path::new(&root).join("shares"), f)?
}
