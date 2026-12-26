//! `mesa share store connect`: the paste read, the bucket tried, and only one that is safe to use saved
//! and chosen. A bucket that worked before stays until then.

use std::process::ExitCode;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::choice::{Choice, Make};
use super::paste::{self, Pasted};
use super::provider::Provider;
use super::refused::refused;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::profile::config_set::put;
use crate::profile::context::person_only;
use crate::sessions::share::bucket::check::{Check, checks, report};
use crate::sessions::share::bucket::own::said;
use crate::sessions::share::bucket::sigv4::Keys;
use crate::sessions::share::bucket::{self, Bucket};
use crate::sessions::share::company;
use crate::shared::net::http::{mocked, request_within};

/// How long a new key or rule may take to be known everywhere at its provider.
const PATIENCE: Duration = Duration::from_secs(75);

pub(super) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    person_only("mesa share store connect")?;
    let provider = Provider::named(call.arg("provider"))?;
    let pasted = paste::read(provider, &given(provider)?)?;
    let config = crate::profile::config::opened(call)?;
    let (mut value, left) = described(call, provider, &pasted, &config)?;
    // The company's bucket is as the company says, whatever the paste says of it.
    let theirs = company::bucket()?;
    if let Some(theirs) = &theirs {
        value = theirs.value();
    }
    let fresh = pasted.keys.is_some();
    let keys = match pasted.keys {
        Some(keys) => keys,
        None => kept(call, &value, &config)?,
    };
    if provider == Provider::B2 && theirs.is_none() {
        located(&mut value, &keys)?;
    }
    let bucket = Bucket::of(&value).ok_or_else(|| {
        Failure::usage("what was pasted does not name a bucket Mesa can use")
            .with(json!({"reason": "paste"}))
    })?;
    let tried = patiently(fresh, || checks(call, &bucket, &keys))?;
    // A link then opens in Mesa and not in a browser, which is said and is not a refusal.
    let wrong = tried
        .iter()
        .find(|(check, done)| *check != "cors" && done.is_err());
    if let Some((_, Err(why))) = wrong {
        return Err(refused(provider, bucket.name(), why));
    }
    if fresh {
        bucket::keys::keep(call, &bucket, &keys)?;
    }
    if theirs.is_none() {
        put(call, "sharing.bucket", Some(value))?;
    }
    // The company may have chosen it already, and then nobody sets it.
    let config = match config["sharing"]["store"] == "own" {
        true => crate::profile::config::opened(call)?,
        false => put(call, "sharing.store", Some(json!("own")))?,
    };
    let mut tested = report(&bucket, &tried);
    tested["deleteRule"] = json!(left);
    let mut did = vec!["Your bucket works.".to_owned()];
    if tested["passed"] == false {
        did.push(format!(
            "Links open in Mesa, but not yet in a browser: the bucket has browser (CORS) rules of its own, or Mesa's is not there yet. Add this to them:\n{}",
            bucket.cors_rule()
        ));
    }
    did.extend(left);
    said(call, &config, Some(&did.join("\n")), Some(tested))
}

/// The paste: typed at hidden prompts, or piped in. It is never an argument.
fn given(provider: Provider) -> Result<String, Failure> {
    let asks: &[&str] = match provider {
        Provider::Aws | Provider::Gcs => &["The line that starts with mesa-bucket: "],
        Provider::R2 => &[
            "Access Key ID: ",
            "Secret Access Key: ",
            "The address that ends in r2.cloudflarestorage.com: ",
        ],
        Provider::B2 => &["keyID: ", "applicationKey: "],
    };
    crate::cli::ask_secret::given(asks)
        .ok_or_else(|| Failure::internal("the paste could not be read"))
}

/// The bucket for the config, from the paste and what was chosen before it, and what to add by hand.
fn described(
    call: &Call,
    provider: Provider,
    pasted: &Pasted,
    config: &Value,
) -> Result<(Value, Option<String>), Failure> {
    let chosen = call.values.value("bucket");
    let mut left = None;
    // A new key makes no rule, so the one that is known stays known.
    let before = &config["sharing"]["bucket"];
    let known = |name: &str| {
        let made = &before["made"]["days"];
        made.as_u64().filter(|_| before["bucket"] == name)
    };
    let (name, mut place, folder, days, key) = match &pasted.line {
        Some([name, place, folder, days, key]) => {
            if chosen.is_some_and(|chosen| chosen != name) {
                let message = "This line is for another bucket than the one you chose. Copy the command again, run it, and paste its line.";
                return Err(
                    Failure::usage(message).with(json!({"reason": "other_bucket", "step": "make"}))
                );
            }
            if days == "left" {
                left = Some(format!(
                    "The bucket has delete rules of its own, which were left alone. To delete old shares, add a rule to them: files in {folder}/, deleted after 8 days."
                ));
            }
            (
                name.clone(),
                place.clone(),
                folder.clone(),
                match days.as_str() {
                    "kept" => known(name),
                    days => days.parse().ok(),
                },
                key.clone(),
            )
        }
        None if provider.one_command() => {
            return Err(Failure::usage("Paste the line first.").with(json!({"reason": "paste"})));
        }
        None => {
            if chosen.is_none() {
                return Err(Failure::usage("say which bucket: --bucket <name>"));
            }
            let c = Choice::of(call)?;
            let days = match c.make {
                Make::Key => known(&c.bucket),
                _ => c.days,
            };
            // Nothing pasted is the bucket as it is set: what was not said again stays.
            let is_set = pasted.keys.is_none() && before["bucket"] == c.bucket.as_str();
            let stays = |flag: &str, set: &Value, new: String| match set.as_str() {
                Some(set) if is_set && call.values.value(flag).is_none() => set.to_owned(),
                _ => new,
            };
            let folder = stays("folder", &before["prefix"], c.folder);
            let folder = folder.trim_end_matches('/').to_owned();
            let place = stays("place", &before["made"]["place"], c.place);
            let key = stays("key", &before["made"]["key"], c.key);
            (c.bucket, place, folder, days, key)
        }
    };
    let prefix = format!("{folder}/");
    let s3 = |endpoint: String, region: &str| json!({"kind": "s3", "endpoint": endpoint, "bucket": name, "region": region, "prefix": prefix});
    let mut value = match provider {
        Provider::Gcs => Bucket::google(&name, &prefix),
        Provider::Aws => s3(format!("https://s3.{place}.amazonaws.com"), &place),
        Provider::R2 => match &pasted.account {
            Some((account, eu)) => {
                if *eu {
                    place = "eu".to_owned();
                }
                let part = if place == "eu" { ".eu" } else { "" };
                s3(
                    format!("https://{account}{part}.r2.cloudflarestorage.com"),
                    "auto",
                )
            }
            None => same(config, &name, &prefix)?,
        },
        // Where it is comes with the key.
        Provider::B2 => s3(String::new(), ""),
    };
    value["made"] = json!({"place": place, "key": key});
    if let Some(days) = days {
        value["made"]["days"] = json!(days);
    }
    Ok((value, left))
}

fn no_key() -> Failure {
    Failure::usage("Paste the key: Mesa has none for this bucket.").with(json!({"reason": "paste"}))
}

/// The bucket that is set, which must be the one called `name`.
fn same(config: &Value, name: &str, prefix: &str) -> Result<Value, Failure> {
    let mut value = config["sharing"]["bucket"].clone();
    if value["bucket"] != name {
        return Err(no_key());
    }
    value["prefix"] = json!(prefix);
    Ok(value)
}

/// The key in the Keychain, when it is this bucket's.
fn kept(call: &Call, value: &Value, config: &Value) -> Result<Keys, Failure> {
    let before = &config["sharing"]["bucket"];
    let is_it = before["bucket"] == value["bucket"]
        && (value["endpoint"] == "" || before["endpoint"] == value["endpoint"]);
    let keys = match Bucket::of(before).filter(|_| is_it) {
        Some(bucket) => bucket::keys::of(call, &bucket)?,
        None => None,
    };
    keys.ok_or_else(no_key)
}

/// Backblaze says where a key's buckets are, to whoever has the key (b2_authorize_account).
fn located(value: &mut Value, keys: &Keys) -> Result<(), Failure> {
    let pair = format!("{}:{}", keys.access, keys.secret);
    let pair = crate::shared::formats::base64url::standard(pair.as_bytes());
    let url = "https://api.backblazeb2.com/b2api/v3/b2_authorize_account";
    let answer = request_within(
        "GET",
        url,
        &[("authorization", &format!("Basic {pair}"))],
        None,
        Some(30),
    );
    let answer = answer.and_then(Result::ok).ok_or_else(|| {
        Failure::internal("cannot reach Backblaze: check the network")
            .with(json!({"reason": "unreachable"}))
    })?;
    if answer.status == 401 {
        let why = Failure::usage("").with(json!({"reason": "credentials"}));
        return Err(refused(
            Provider::B2,
            value["bucket"].as_str().unwrap_or_default(),
            &why,
        ));
    }
    let said = answer.json().flatten().unwrap_or_default();
    let at = said["apiInfo"]["storageApi"]["s3ApiUrl"]
        .as_str()
        .unwrap_or_default();
    let region = at
        .strip_prefix("https://s3.")
        .and_then(|rest| rest.strip_suffix(".backblazeb2.com"))
        .filter(|region| !region.contains('.'));
    let region = region.ok_or_else(|| {
        Failure::internal("Backblaze did not say where the bucket is: try again later")
    })?;
    value["endpoint"] = json!(at);
    value["region"] = json!(region);
    value["made"]["place"] = json!(region);
    Ok(())
}

/// `tries` again while what is wrong may only be that a new key or rule is not known yet.
fn patiently(
    fresh: bool,
    tries: impl Fn() -> Result<Vec<Check>, Failure>,
) -> Result<Vec<Check>, Failure> {
    let started = Instant::now();
    loop {
        let done = tries()?;
        let waits = ["credentials", "permission", "cors"];
        let new = |f: &Failure| f.reason().is_some_and(|r| waits.contains(&r));
        let mut wrong = done.iter().filter_map(|(_, d)| d.as_ref().err()).peekable();
        if !fresh
            || mocked()
            || wrong.peek().is_none()
            || !wrong.all(new)
            || started.elapsed() > PATIENCE
        {
            return Ok(done);
        }
        std::thread::sleep(Duration::from_secs(5));
    }
}
