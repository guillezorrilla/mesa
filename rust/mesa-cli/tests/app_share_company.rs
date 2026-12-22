//! A share for the people of one company (ADR-0041): what the store, the record and each Mac get of it.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::bucket::{ACCESS, HOST, S3};
use common::share::{ID, Store, conversation, nowhere_but_the_keychain};
use serde_json::{Value, json};

const SHARES: &str = "keychain/mesa.default.shares.shares";

/// An invented company key, 32 bytes in base64.
fn key(letter: &str) -> String {
    format!("{}=", letter.repeat(43))
}

/// The company of a Mac whose keys are `letters`, the first one first, with `sharing` over it.
fn company(live: &Live, letters: &[&str], sharing: Value) {
    let keys: Vec<String> = letters.iter().map(|l| key(l)).collect();
    let mut settings = json!({"org": {"name": "Lantern Cove"}, "sharing": {"companyKeys": keys}});
    for (name, value) in sharing.as_object().unwrap() {
        settings["sharing"][name] = value.clone();
    }
    live.managed(settings);
}

fn forced() -> Value {
    json!({"audience": "company"})
}

/// A sharer's Mac with the company keys `letters`, and its store.
fn sharer(letters: &[&str], sharing: Value) -> (Live, Store) {
    let live = Live::new();
    conversation(&live);
    let store = Store::new(&live);
    company(&live, letters, sharing);
    (live, store)
}

fn say(live: &Live, store: &Store, args: &[&str], stdin: &str) -> Value {
    live.said(&[args, &["--json"]].concat(), stdin, &store.managed_env())
}

fn made(live: &Live, store: &Store, flags: &[&str]) -> Value {
    let said = say(live, store, &[&["share", ID, "--yes"], flags].concat(), "");
    assert_eq!(said["ok"], true, "{said}");
    said["data"].clone()
}

/// What `url` gives on a Mac with the company keys `letters`, none for a Mac without a company.
fn read_on(store: &Store, letters: &[&str], url: &str) -> Value {
    let live = Live::new();
    live.local_network();
    if letters.is_empty() {
        return live.said(&["share", "read", "-", "--json"], url, &store.env());
    }
    company(&live, letters, json!({}));
    say(&live, store, &["share", "read", "-"], url)
}

fn refused_for(said: &Value) -> &Value {
    assert_eq!(said["ok"], false, "{said}");
    &said["error"]["details"]
}

fn blocked(said: &Value) {
    assert_eq!(said["error"]["code"], "managed_blocked", "{said}");
    assert_eq!(said["error"]["details"]["key"], "sharing.audience");
}

#[test]
fn it_opens_on_a_company_mac_and_says_whose_it_is_on_another() {
    let (live, store) = sharer(&["A"], json!({}));
    let share = made(&live, &store, &[]);
    assert_eq!(share["audience"], "company");
    let url = share["url"].as_str().unwrap();
    // The link has the form every share's has.
    let (page, link_key) = url.split_once('#').unwrap();
    let id = share["id"].as_str().unwrap();
    assert_eq!(page, format!("https://mesa-hq.pages.dev/s/{id}"));
    assert_eq!(link_key.len(), 43);

    let read = read_on(&store, &["A"], url);
    assert_eq!(read["data"]["turns"], 3, "{read}");
    let without = read_on(&store, &[], url);
    let whose = |other: bool| json!({"reason": "company_only", "company": "Lantern Cove", "otherKey": other});
    assert_eq!(refused_for(&without), &whose(false));
    let message = without["error"]["message"].as_str().unwrap();
    assert!(message.contains("people at Lantern Cove"), "{message}");
    assert!(message.contains("work Mac"), "{message}");
    assert_eq!(
        refused_for(&read_on(&store, &["B", "C"], url)),
        &whose(true)
    );
    // Nor does a session start from it there.
    let other = Live::new();
    other.local_network();
    let args = ["open", "lantern-cove", "--from-share", "-", "--json"];
    let open = other.said(&args, url, &store.env());
    assert_eq!(refused_for(&open)["reason"], "company_only");

    // The store got only sealed bytes, which name nobody.
    let bytes = store.state.lock().unwrap().shares[id].clone();
    let seen = String::from_utf8_lossy(&bytes);
    assert!(!seen.contains("Lantern Cove") && !seen.contains("company"));
}

#[test]
fn the_company_key_goes_nowhere() {
    let (live, store) = sharer(&["A"], forced());
    let share = made(&live, &store, &[]);
    let said = [
        share.to_string(),
        say(&live, &store, &["share", "update", ID, "--yes"], "").to_string(),
        say(&live, &store, &["share", "list"], "").to_string(),
        say(&live, &store, &["config"], "").to_string(),
        say(&live, &store, &["doctor"], "").to_string(),
        say(&live, &store, &["receipts", "--kind", "share"], "").to_string(),
        live.read(SHARES),
    ];
    let key = key("A");
    let bare = key.trim_end_matches('=');
    assert!(said.iter().all(|text| !text.contains(bare)));
    nowhere_but_the_keychain(&live, bare);
    let state = store.state.lock().unwrap();
    assert!(state.heard.len() >= 2);
    for (line, body) in &state.heard {
        assert!(!line.contains(bare));
        // As text, and as its bytes.
        assert!(!String::from_utf8_lossy(body).contains(bare));
        assert!(!body.windows(32).any(|w| w == [0u8; 32]));
    }
}

#[test]
fn a_company_can_allow_no_other_share() {
    let (live, store) = sharer(&["A"], json!({}));
    // One from before the rule, open to who has its link.
    let open = made(&live, &store, &["--audience", "link"]);
    assert_eq!(open["audience"], "link");
    let url = open["url"].as_str().unwrap();
    assert_eq!(read_on(&store, &[], url)["ok"], true);
    company(&live, &["A"], forced());
    let sent = store.state.lock().unwrap().heard.len();
    blocked(&say(&live, &store, &["share", "update", ID, "--yes"], ""));
    let doctor = say(&live, &store, &["doctor"], "");
    let checks = doctor["data"]["checks"].as_array().unwrap();
    let check = checks.iter().find(|c| c["name"] == "managed").unwrap();
    assert_eq!(check["shares"][0]["session"], ID, "{check}");
    assert_eq!(store.state.lock().unwrap().heard.len(), sent);
    let removed = say(&live, &store, &["share", "remove", ID], "");
    assert_eq!(removed["data"]["removed"], true, "{removed}");
    assert!(store.state.lock().unwrap().shares.is_empty());

    let sent = store.state.lock().unwrap().heard.len();
    let file = live.root.join("tide.mesashare");
    let file = file.to_str().unwrap();
    for flags in [&["--yes"][..], &["--out", file]] {
        let args = [&["share", ID, "--audience", "link"], flags].concat();
        blocked(&say(&live, &store, &args, ""));
    }
    assert!(!std::path::Path::new(file).exists());
    assert_eq!(store.state.lock().unwrap().heard.len(), sent);
    assert_eq!(made(&live, &store, &[])["audience"], "company");
    let sealed = say(&live, &store, &["share", ID, "--out", file], "");
    let read = [
        "share",
        "read",
        file,
        "--key",
        sealed["data"]["key"].as_str().unwrap(),
    ];
    assert_eq!(say(&live, &store, &read, "")["ok"], true);
    let outside = Live::new().said(&[&read[..], &["--json"]].concat(), "", &[]);
    assert_eq!(refused_for(&outside)["reason"], "company_only");
}

#[test]
fn a_change_of_key_cuts_nobody_off() {
    let (live, store) = sharer(&["A", "B"], forced());
    let old = made(&live, &store, &[]);
    let old = old["url"].as_str().unwrap();
    // Every Mac has both before the new one seals.
    company(&live, &["B", "A"], forced());
    for letters in [&["A", "B"][..], &["B", "A"], &["A"]] {
        assert_eq!(read_on(&store, letters, old)["ok"], true, "{letters:?}");
    }
    let gone = read_on(&store, &["B"], old);
    assert_eq!(refused_for(&gone)["otherKey"], true, "{gone}");
    // New bytes under the same link are sealed with the new key.
    let updated = say(&live, &store, &["share", "update", ID, "--yes"], "");
    assert_eq!(updated["data"]["url"], old, "{updated}");
    assert_eq!(read_on(&store, &["B"], old)["ok"], true);
    assert_eq!(read_on(&store, &["A"], old)["ok"], false);
}

#[test]
fn what_cannot_be_sealed_for_the_company_is_not_shared_at_all() {
    let live = Live::new();
    conversation(&live);
    let store = Store::new(&live);
    let asked = |audience: &str| {
        let args = ["share", ID, "--yes", "--audience", audience, "--json"];
        live.said(&args, "", &store.env())
    };
    for audience in ["company", "everyone", ""] {
        let said = asked(audience);
        assert_eq!(said["error"]["code"], "usage", "{said}");
    }
    assert!(store.state.lock().unwrap().heard.is_empty());

    company(&live, &["A"], json!({}));
    let share = made(&live, &store, &[]);
    let id = share["id"].as_str().unwrap();
    let before = store.state.lock().unwrap().shares[id].clone();
    // The company left this Mac, or its file broke: the share is never sealed again as an open one.
    live.managed(json!({"org": {"name": "Lantern Cove"}}));
    let update = ["share", "update", ID, "--yes"];
    let said = say(&live, &store, &update, "");
    let message = said["error"]["message"].as_str().unwrap();
    assert!(message.contains("no company key"), "{said}");
    live.managed(json!({"sharing": {"audience": "company"}}));
    for args in [&update[..], &["share", ID, "--yes", "--audience", "link"]] {
        let said = say(&live, &store, args, "");
        assert_eq!(said["error"]["code"], "managed_invalid", "{said}");
    }
    assert_eq!(store.state.lock().unwrap().shares[id], before);
}

#[test]
fn it_works_in_a_bucket_too() {
    let live = Live::new();
    conversation(&live);
    let s3 = S3::new(&live);
    s3.set(&live, "lantern", ACCESS);
    company(&live, &["A"], forced());
    let made = s3.say(&live, &["share", ID, "--yes", "--store", "own"], "");
    assert_eq!(made["data"]["audience"], "company", "{made}");
    let url = made["data"]["url"].as_str().unwrap();
    assert!(url.starts_with("https://mesa-hq.pages.dev/b#"), "{url}");
    let read = ["share", "read", "-", "--from-host", HOST];
    assert_eq!(s3.say(&live, &read, url)["data"]["turns"], 3);
    company(&live, &["B"], forced());
    let other = s3.say(&live, &read, url);
    assert_eq!(refused_for(&other)["reason"], "company_only");
}

#[test]
fn a_shares_id_that_starts_with_a_dash_is_no_option() {
    let live = Live::new();
    conversation(&live);
    let store = Store::new(&live);
    let made = store.shared(&live, &[]);
    let id = made["id"].as_str().unwrap();
    for start in ["-", "--"] {
        let dashed = format!("{start}{}", &id[start.len()..]);
        live.write(SHARES, &live.read(SHARES).replace(id, &dashed));
        let args = ["share", "link", &dashed, "--json"];
        let link = live.said(&args, "", &store.env());
        let url = link["data"]["url"].as_str().unwrap_or_default();
        assert!(url.contains(&dashed), "{link}");
        live.write(SHARES, &live.read(SHARES).replace(&dashed, id));
    }
    let dashed = format!("-{}", &id[1..]);
    live.write(SHARES, &live.read(SHARES).replace(id, &dashed));
    let args = ["share", "remove", "--json", &dashed];
    let removed = live.said(&args, "", &store.env());
    assert_eq!(removed["data"]["id"], *dashed, "{removed}");
    // What is no share's id is still an option Mesa does not know.
    let said = live.said(&["share", "remove", "-x", "--json"], "", &store.env());
    let message = said["error"]["message"].as_str().unwrap();
    assert!(message.contains("Unknown option"), "{said}");
}
