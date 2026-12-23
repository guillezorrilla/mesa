//! `mesa share store`: which store new shares go to, and the person's own bucket. Where the bucket is
//! stands in the profile's config; its access key is in the Keychain alone (ADR-0041).

use std::io::IsTerminal;
use std::process::ExitCode;

use serde_json::{Value, json};

use super::bucket::{Bucket, MAX_DAYS, is_endpoint, is_name, is_prefix, is_region};
use super::sigv4::Keys;
use super::{bucket_keys, company};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::profile::config_set::put;
use crate::profile::context::person_only;

pub(super) const PREFIX: &str = "mesa-shares/";
const PAYS: &str =
    "You pay your provider for storing shares and for every download of one; Mesa cannot cap it.";
const EXPIRY: &str = "Mesa deletes nothing there by itself: a link ends after 7 days at most, and the file stays until mesa share remove, or until a lifecycle rule of your bucket deletes it.";

pub(super) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    match call.name.as_str() {
        "share store set" => set(call),
        "share store use" => choose(call),
        "share store test" => super::check::answer(call),
        "share store guide" | "share store name" | "share store connect" => {
            super::setup::answer(call)
        }
        _ => {
            let config = crate::profile::config::opened(call)?;
            said(call, &config, None, None)
        }
    }
}

/// The bucket of `config`, if one is set.
pub(super) fn bucket(config: &Value) -> Option<Bucket> {
    Bucket::of(&config["sharing"]["bucket"])
}

/// Whether the bucket that is set still waits for this person's key.
pub(crate) fn wants_key(call: &Call) -> bool {
    opened(call).is_err()
}

/// The person's bucket and its key, or what to do to have one.
pub(super) fn opened(call: &Call) -> Result<(Bucket, Keys), Failure> {
    let none = |message: &str| {
        let message = format!(
            "{message}: mesa share store guide aws, gcs, r2 or b2 has the steps, mesa share store set is for another store, or Settings > Sharing"
        );
        Failure::usage(message).with(json!({"reason": "no_own_store"}))
    };
    let bucket = bucket(&crate::profile::config::opened(call)?);
    let bucket = bucket.ok_or_else(|| none("no bucket of your own is set"))?;
    let keys = bucket_keys::of(call, &bucket)?;
    let keys = keys.ok_or_else(|| none("your bucket's access key is not in the Keychain"))?;
    Ok((bucket, keys))
}

/// What is set, after `did`, and what a try of the bucket found.
pub(super) fn said(
    call: &Call,
    config: &Value,
    did: Option<&str>,
    tested: Option<Value>,
) -> Result<ExitCode, Failure> {
    let bucket = bucket(config);
    let key = match &bucket {
        Some(bucket) => bucket_keys::of(call, bucket)?.is_some(),
        None => false,
    };
    let store = config["sharing"]["store"].as_str().unwrap_or("mesa");
    let mut data = json!({"store": store, "bucket": bucket.as_ref().map(Bucket::value), "key": key,
        "setup": super::setup::set_up(config), "maxDays": MAX_DAYS,
        "corsRule": bucket.as_ref().map(Bucket::cors_rule)});
    if let Some(tested) = tested {
        data["tested"] = tested;
    }
    let mut lines: Vec<String> = did.map(str::to_owned).into_iter().collect();
    lines.push(match store {
        "own" => "New shares go to your own bucket.".to_owned(),
        _ => "New shares go to Mesa's store.".to_owned(),
    });
    match &bucket {
        Some(bucket) => {
            let key = if key { "in the Keychain" } else { "missing" };
            lines.push(format!(
                "Your bucket: {} (access key {key})",
                bucket.shown()
            ));
            let setup = &data["setup"];
            if let Some(place) = setup["placeName"].as_str() {
                lines.push(format!("Where it is kept: {place}"));
            }
            if let (Some(key), Some(id)) = (setup["key"].as_str(), setup["provider"].as_str()) {
                let days = setup["days"].as_u64();
                lines.push(match days {
                    Some(days) => format!("Its delete rule: files go after {days} days."),
                    None => "Its delete rule: none of Mesa's.".to_owned(),
                });
                lines.push(format!("Its key's name: {key}"));
                lines.push(format!("To change the days or the key: mesa share store guide {id} --only rule, or --only key. Another name, place or folder needs a new setup."));
            }
            lines.extend([PAYS.to_owned(), EXPIRY.to_owned()]);
        }
        None => lines.push("Your bucket: none".to_owned()),
    }
    Ok(say_data(call.json, &data, &lines.join("\n")))
}

/// The access key and its secret, typed at hidden prompts or piped in; none when nothing was piped.
fn given_keys() -> Result<Option<Keys>, Failure> {
    let unread = || Failure::internal("the access key could not be read");
    let given = if std::io::stdin().is_terminal() {
        let ask = crate::cli::ask_secret::ask;
        let access = ask("Access key ID: ").ok_or_else(unread)?;
        format!(
            "{access}\n{}",
            ask("Secret access key: ").ok_or_else(unread)?
        )
    } else {
        let piped = crate::cli::piped::read_stdin().unwrap_or_default();
        String::from_utf8_lossy(&piped).into_owned()
    };
    let words: Vec<&str> = given.split_whitespace().collect();
    // The refusals never repeat what was given.
    let access = |t: &str| {
        t.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    };
    let secret = |t: &str| t.bytes().all(|b| b.is_ascii_graphic());
    match words[..] {
        [] => Ok(None),
        [a, s] if a.len() <= 128 && s.len() <= 256 && access(a) && secret(s) => Ok(Some(Keys {
            access: a.to_owned(),
            secret: s.to_owned(),
        })),
        _ => Err(Failure::usage(
            "give the access key ID, then its secret, and nothing else: type them at the prompts or pipe them in",
        )),
    }
}

/// An access key and its secret as they were given, for a bucket that is not for shares.
pub(crate) fn given_key() -> Result<(String, String), Failure> {
    let keys = given_keys()?.ok_or_else(|| Failure::usage("give the access key and its secret"))?;
    Ok((keys.access, keys.secret))
}

/// Keeps the key given for `bucket`, or the one this Mac has for it.
fn save_key(call: &Call, bucket: &Bucket) -> Result<(), Failure> {
    let keys = match given_keys()? {
        Some(keys) => Some(keys),
        None => bucket_keys::of(call, bucket)?,
    };
    let none = || Failure::usage("this bucket needs its access key and secret");
    bucket_keys::keep(call, bucket, &keys.ok_or_else(none)?)
}

/// `mesa share store set`: the bucket checked and saved, its key in the Keychain. It is not chosen.
fn set(call: &Call) -> Result<ExitCode, Failure> {
    person_only("mesa share store set")?;
    if let Some(theirs) = company::bucket()? {
        return set_theirs(call, &theirs);
    }
    let next = described(call)?;
    // The key first: a bucket without one is no store.
    save_key(call, &next)?;
    let config = put(call, "sharing.bucket", Some(next.value()))?;
    let did = "Saved. mesa share store test checks it, and mesa share store use own sends new shares there.";
    said(call, &config, Some(did), None)
}

/// `set` with the company's bucket: only the key is the person's to give, and what is said of the
/// bucket has to be the company's.
fn set_theirs(call: &Call, theirs: &Bucket) -> Result<ExitCode, Failure> {
    let value = theirs.value();
    let mut given = vec![("kind", call.arg("kind").to_owned())];
    for name in ["endpoint", "bucket", "region", "prefix"] {
        given.extend(call.values.value(name).map(|v| (name, v.to_owned())));
    }
    let slash = |text: &str| text.trim_end_matches('/').to_owned();
    let same =
        |name: &str, given: &str| slash(value[name].as_str().unwrap_or_default()) == slash(given);
    if let Some((name, _)) = given.iter().find(|(name, given)| !same(name, given)) {
        let what = format!(
            "A {name} other than that of {} is not allowed",
            theirs.shown()
        );
        return Err(crate::profile::managed::rules::blocked(
            "sharing.bucket",
            &what,
        ));
    }
    save_key(call, theirs)?;
    let config = crate::profile::config::opened(call)?;
    let did = "Saved the key of your company's bucket. mesa share store test checks it.";
    said(call, &config, Some(did), None)
}

/// The bucket the flags say.
fn described(call: &Call) -> Result<Bucket, Failure> {
    let flag = |name: &str| call.values.value(name);
    let need = |name: &str, right: fn(&str) -> bool, what: &str| {
        let given = flag(name).unwrap_or_default();
        let message = || format!("--{name} must be {what}");
        right(given)
            .then(|| given.to_owned())
            .ok_or_else(|| Failure::usage(message()))
    };
    let mut prefix = flag("prefix").unwrap_or(PREFIX).to_owned();
    if !prefix.ends_with('/') {
        prefix.push('/');
    }
    if !is_prefix(&prefix) {
        let message =
            "--prefix must be a folder such as mesa-shares/, of letters, digits, . _ and -";
        return Err(Failure::usage(message));
    }
    let name = need("bucket", is_name, "the bucket's name")?;
    let value = match call.arg("kind") {
        "gcs" if flag("endpoint").or(flag("region")).is_some() => {
            let message =
                "Google Cloud Storage has one endpoint: leave out --endpoint and --region";
            return Err(Failure::usage(message));
        }
        "gcs" => Bucket::google(&name, &prefix),
        "s3" => json!({"kind": "s3",
            "endpoint": need("endpoint", is_endpoint, "an address such as https://s3.eu-west-1.amazonaws.com, with a name and no path")?,
            "bucket": name,
            "region": need("region", is_region, "the bucket's region, such as eu-west-1, or auto for R2")?,
            "prefix": prefix}),
        _ => return Err(Failure::usage("a store of your own is s3 or gcs")),
    };
    Bucket::of(&value).ok_or_else(|| Failure::usage("that is not a bucket Mesa can use"))
}

/// `mesa share store use`: where new shares go. Those already made stay where they are.
fn choose(call: &Call) -> Result<ExitCode, Failure> {
    person_only("mesa share store use")?;
    let store = call.arg("store");
    match store {
        "mesa" => {}
        "own" => drop(opened(call)?),
        _ => return Err(Failure::usage("the store is mesa or own")),
    }
    let config = put(call, "sharing.store", Some(json!(store)))?;
    said(call, &config, None, None)
}
