//! What the company locks of sharing (ADR-0043): off, or in its own bucket alone, and what becomes of
//! the shares made before.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::bucket::{ACCESS, HOST, S3, SECRET};
use common::share::{ID, Store, conversation};
use serde_json::{Value, json};

const KEYS: &str = "keychain/mesa.default.shares.bucket";

/// The company's bucket, all of it, and that shares go there alone.
fn company(name: &str) -> Value {
    json!({"sharing": {"store": "own", "bucket": {"kind": "s3", "endpoint": format!("https://{HOST}"),
        "bucket": name, "region": "auto", "prefix": "mesa-shares/"}}})
}

/// The key that refused `said`, which has to be the company's doing.
fn key(said: &Value) -> &str {
    assert_eq!(said["error"]["code"], "managed_blocked", "{said}");
    said["error"]["details"]["key"].as_str().unwrap()
}

fn managed_check(live: &Live) -> Value {
    let said = live.said(&["doctor", "--json"], "", &[]);
    let checks = said["data"]["checks"].as_array().unwrap().clone();
    checks.into_iter().find(|c| c["name"] == "managed").unwrap()
}

#[test]
fn sharing_off_makes_and_opens_none_and_takes_back_what_was_made() {
    let live = Live::new();
    conversation(&live);
    let store = Store::new(&live);
    let url = store.shared(&live, &[])["url"].as_str().unwrap().to_owned();
    live.managed(json!({"sharing": {"enabled": false}}));
    let heard = store.state.lock().unwrap().heard.len();
    for args in [
        &["share", ID, "--yes"][..],
        &["share", ID, "--out", "tide.mesashare"],
        &["share", "update", ID, "--yes"],
        &["share", "read", &url],
        &["share", "store", "test"],
        &["share", "store", "name", "aws", "lantern-shares"],
        &["share", "store", "connect", "aws"],
        &["open", "lantern-cove", "--from-share", &url],
    ] {
        let said = live.said(&[args, &["--json"]].concat(), "", &store.env());
        assert_eq!(key(&said), "sharing.enabled", "{args:?}");
    }
    assert_eq!(store.state.lock().unwrap().heard.len(), heard);
    let row = managed_check(&live);
    assert_eq!(row["shares"][0]["session"], ID, "{row}");
    // At the broker it was sent to, whatever the environment says now.
    live.json(&["share", "remove", ID, "--json"], &[]);
    assert!(store.state.lock().unwrap().shares.is_empty());
    assert_eq!(managed_check(&live)["shares"], json!([]));
}

#[test]
fn a_share_goes_to_the_companys_bucket_alone_and_an_older_one_can_be_removed() {
    let live = Live::new();
    conversation(&live);
    let s3 = S3::new(&live);
    s3.set(&live, "lantern", ACCESS);
    let made = s3.say(&live, &["share", ID, "--yes", "--store", "own"], "");
    assert_eq!(made["ok"], true, "{made}");
    live.managed(company("lantern-company"));

    // Its key was given for the person's own bucket, and goes nowhere else.
    let heard = s3.state.lock().unwrap().heard.len();
    let shown = s3.say(&live, &["share", "store", "show"], "");
    assert_eq!(shown["data"]["key"], false, "{shown}");
    assert_eq!(shown["data"]["bucket"]["bucket"], "lantern-company");
    let without = s3.say(&live, &["share", "store", "test"], "");
    assert_eq!(without["ok"], false, "{without}");
    let other = s3.set(&live, "lantern", ACCESS);
    assert_eq!(key(&other), "sharing.bucket");
    for steps in [["guide", "aws"], ["connect", "aws"]] {
        let said = s3.say(&live, &[&["share", "store"], &steps[..]].concat(), "");
        assert_eq!(key(&said), "sharing.bucket", "{steps:?}");
    }
    assert_eq!(s3.state.lock().unwrap().heard.len(), heard);

    let config = live.read(".mesa/default/config.yaml");
    let set = s3.set(&live, "lantern-company", ACCESS);
    assert_eq!(set["data"]["key"], true, "{set}");
    assert_eq!(live.read(".mesa/default/config.yaml"), config);
    let kept = live.read(KEYS);
    assert!(kept.contains(&format!("{HOST}/lantern\"")), "{kept}");

    let update = s3.say(&live, &["share", "update", ID, "--yes"], "");
    assert_eq!(key(&update), "sharing.bucket");
    let message = update["error"]["message"].as_str().unwrap();
    assert!(message.contains("make a new one"), "{message}");
    let row = managed_check(&live);
    assert_eq!(row["shares"][0]["id"], made["data"]["id"], "{row}");

    let removed = s3.say(&live, &["share", "remove", ID], "");
    assert_eq!(
        (&removed["data"]["removed"], &removed["data"]["left"]),
        (&json!(true), &json!(false)),
        "{removed}"
    );
    assert!(s3.state.lock().unwrap().objects.is_empty());
    // The last share of the older bucket took its key along.
    let kept: Value = serde_json::from_str(&live.read(KEYS)).unwrap();
    assert_eq!(kept["before"], json!({}));
    assert_eq!(kept["secret"], SECRET);

    let mesa = s3.say(&live, &["share", ID, "--yes", "--store", "mesa"], "");
    assert_eq!(key(&mesa), "sharing.store");
    let new = s3.say(&live, &["share", ID, "--yes"], "");
    assert_eq!(new["data"]["own"], true, "{new}");
    let objects = s3
        .state
        .lock()
        .unwrap()
        .objects
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    assert!(objects[0].starts_with("lantern-company/"), "{objects:?}");
}

#[test]
fn the_steps_make_a_key_for_the_companys_bucket_and_nothing_else() {
    let live = Live::new();
    conversation(&live);
    let s3 = S3::new(&live);
    live.managed(company("lantern-company"));
    let config = live.read(".mesa/default/config.yaml");
    let steps = |step: &str, flags: &[&str], paste: &str| {
        let args = [&["share", "store", step, "aws"], flags].concat();
        s3.say(&live, &args, paste)
    };
    let theirs = ["--only=key", "--bucket=lantern-company"];
    let guide = steps("guide", &theirs, "");
    assert_eq!(guide["data"]["make"], "key", "{guide}");
    for flags in [
        &["--only=rule", "--bucket=lantern-company"][..],
        &["--only=key", "--bucket=lantern"],
        &["--bucket=lantern-company"],
    ] {
        assert_eq!(
            key(&steps("guide", flags, "")),
            "sharing.bucket",
            "{flags:?}"
        );
    }
    // Where the paste says the bucket is does not move the company's.
    let line = |name: &str| {
        format!("mesa-bucket:aws:{name}:eu-west-1:elsewhere:8:mesa-shares:{ACCESS}:{SECRET}:end")
    };
    let other = steps("connect", &theirs, &line("lantern"));
    assert_eq!(
        other["error"]["details"]["reason"], "other_bucket",
        "{other}"
    );
    let done = steps("connect", &theirs, &line("lantern-company"));
    assert_eq!(done["data"]["key"], true, "{done}");
    assert_eq!(
        done["data"]["bucket"]["endpoint"],
        format!("https://{HOST}")
    );
    assert_eq!(done["data"]["bucket"]["prefix"], "mesa-shares/");
    assert_eq!(live.read(".mesa/default/config.yaml"), config);
}

#[test]
fn a_bucket_key_from_an_older_mesa_belongs_to_the_persons_own_bucket() {
    let live = Live::new();
    conversation(&live);
    let s3 = S3::new(&live);
    s3.set(&live, "lantern", ACCESS);
    let old = json!({"access": ACCESS, "secret": SECRET}).to_string();
    live.write(KEYS, &old);
    let shown = s3.say(&live, &["share", "store", "show"], "");
    assert_eq!(shown["data"]["key"], true, "{shown}");
    live.managed(company("lantern-company"));
    let shown = s3.say(&live, &["share", "store", "show"], "");
    assert_eq!(shown["data"]["key"], false, "{shown}");
    let share = s3.say(&live, &["share", ID, "--yes"], "");
    assert_eq!(share["ok"], false, "{share}");
    assert!(s3.state.lock().unwrap().heard.is_empty());
}

#[test]
fn no_flag_or_project_chooses_another_store() {
    let live = Live::new();
    conversation(&live);
    let s3 = S3::new(&live);
    s3.set(&live, "lantern", ACCESS);
    live.managed(json!({"sharing": {"store": "mesa"}}));
    let own = s3.say(&live, &["share", ID, "--yes", "--store", "own"], "");
    assert_eq!(key(&own), "sharing.store");
    live.write(
        "code/lantern-cove/mesa.yaml",
        "name: lantern-cove\nsharing:\n  store: own\n",
    );
    let pinned = s3.say(&live, &["share", ID, "--yes"], "");
    assert_eq!(key(&pinned), "sharing.store");
    // Nobody can seal a share for the company alone yet, so none goes to everyone instead.
    let keys = json!([format!("{}=", "A".repeat(43))]);
    live.managed(json!({"sharing": {"audience": "company", "companyKeys": keys}}));
    let said = s3.say(&live, &["share", ID, "--yes", "--store", "mesa"], "");
    assert_eq!(key(&said), "sharing.audience");
    assert!(s3.state.lock().unwrap().heard.is_empty());
    let config = live.json(&["config", "--json"], &[]);
    assert!(
        config["data"]["sharing"].get("audience").is_none(),
        "{config}"
    );
}
