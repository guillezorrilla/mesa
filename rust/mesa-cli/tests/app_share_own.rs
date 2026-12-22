//! `mesa share` with a bucket of the person's own.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::bucket::{ACCESS, HOST, S3, SECRET};
use common::share::{ID, Store, conversation, no_key_in, nowhere_but_the_keychain};
use serde_json::{Value, json};

const BUCKET_KEYS: &str = "keychain/mesa.default.shares.bucket";

fn message(said: &Value) -> &str {
    said["error"]["message"]
        .as_str()
        .unwrap_or_else(|| panic!("{said}"))
}

/// A case whose own bucket is set and chosen.
fn chosen() -> (Live, S3) {
    let live = Live::new();
    conversation(&live);
    let s3 = S3::new(&live);
    assert_eq!(s3.set(&live, "lantern", ACCESS)["ok"], true);
    let used = s3.say(&live, &["share", "store", "use", "own"], "");
    assert_eq!(used["data"]["store"], "own", "{used}");
    (live, s3)
}

#[test]
fn a_bucket_is_set_with_its_key_in_the_keychain_alone() {
    let live = Live::new();
    let s3 = S3::new(&live);
    let none = s3.say(&live, &["share", "store", "use", "own"], "");
    assert!(message(&none).contains("mesa share store set"), "{none}");
    let endpoint = format!("https://{HOST}");
    let set = [
        "share",
        "store",
        "set",
        "s3",
        "--bucket",
        "lantern",
        "--region",
        "auto",
        "--endpoint",
    ];
    for bad in [
        "http://s3.cove.example",
        "https://10.0.0.1",
        "https://s3.cove.example/x",
    ] {
        let said = s3.say(&live, &[&set[..], &[bad]].concat(), "a b");
        assert!(message(&said).contains("--endpoint"), "{said}");
    }
    for keys in ["", "one", "a b c", "a/b tide-secret"] {
        let said = s3.say(&live, &[&set[..], &[&endpoint]].concat(), keys);
        assert_eq!(said["ok"], false);
        assert!(!said.to_string().contains("tide-secret"), "{said}");
    }

    let said = s3.set(&live, "lantern", ACCESS);
    let bucket = json!({"kind": "s3", "endpoint": endpoint, "bucket": "lantern", "region": "auto", "prefix": "mesa-shares/"});
    let data = &said["data"];
    assert_eq!(
        (&data["bucket"], &data["key"], &data["store"]),
        (&bucket, &json!(true), &json!("mesa"))
    );
    for secret in [SECRET, ACCESS] {
        assert!(!said.to_string().contains(secret));
        nowhere_but_the_keychain(&live, secret);
    }
    // The same bucket again keeps its key; another one needs its own.
    let again = s3.say(
        &live,
        &[&set[..], &[&endpoint, "--prefix", "tides"]].concat(),
        "",
    );
    assert_eq!(again["data"]["bucket"]["prefix"], "tides/", "{again}");
    let mut other = set;
    other[5] = "lantern-two";
    let other = s3.say(&live, &[&other[..], &[&endpoint]].concat(), "");
    assert!(message(&other).contains("access key"), "{other}");
    let (_, shown, _) = live.run(&["share", "store", "show"], "", &[]);
    assert!(
        shown.contains("You pay your provider") && shown.contains("lifecycle rule"),
        "{shown}"
    );

    let google = s3.say(
        &live,
        &["share", "store", "set", "gcs", "--bucket", "lantern"],
        "GOOG1E tide",
    );
    assert_eq!(
        google["data"]["bucket"]["endpoint"],
        "https://storage.googleapis.com"
    );
    assert!(
        google["data"]["corsRule"]
            .as_str()
            .unwrap()
            .contains("responseHeader")
    );
    assert!(s3.state.lock().unwrap().heard.is_empty());
}

#[test]
fn a_session_is_shared_from_the_persons_bucket_updated_and_removed() {
    let (live, s3) = chosen();
    let mesa = Store::new(&live);
    let env = [s3.env()[0], mesa.env()[0]];
    let asked = s3.say(&live, &["share", ID], "");
    assert_eq!(asked["error"]["details"]["own"], true, "{asked}");
    assert!(message(&asked).contains("You pay your provider"), "{asked}");
    let long = s3.say(&live, &["share", ID, "--yes", "--expires", "8"], "");
    assert!(message(&long).contains("7 days"), "{long}");
    assert!(s3.state.lock().unwrap().heard.is_empty());

    let made = live.json(&["share", ID, "--yes", "--json"], &env)["data"].clone();
    let (id, url) = (made["id"].as_str().unwrap(), made["url"].as_str().unwrap());
    let rest = url.strip_prefix("https://mesaai.dev/b#").unwrap();
    let (key, address) = rest.split_once('.').unwrap();
    let object = format!("lantern/mesa-shares/{id}");
    let first = {
        let state = s3.state.lock().unwrap();
        assert_eq!(made["bytes"], state.objects[&object].len());
        assert!(!String::from_utf8_lossy(&state.objects[&object]).contains("lantern"));
        state.objects[&object].clone()
    };
    for secret in [key, address, SECRET] {
        nowhere_but_the_keychain(&live, secret);
    }

    // Nothing is asked of the host before the person agreed to it.
    let app = format!("mesa://bucket#{rest}");
    let heard = s3.state.lock().unwrap().heard.len();
    for flags in [&[][..], &["--from-host", "evil.example"]] {
        let said = s3.say(&live, &[&["share", "read", "-"], flags].concat(), &app);
        assert_eq!(
            said["error"]["details"],
            json!({"reason": "own_bucket", "host": HOST})
        );
    }
    let open = ["open", "lantern-cove", "--from-share", "-"];
    let said = s3.say(&live, &open, &app);
    assert_eq!(said["error"]["details"]["host"], HOST, "{said}");
    assert_eq!(s3.state.lock().unwrap().heard.len(), heard);
    for link in [url, &app] {
        let read = s3.say(&live, &["share", "read", "-", "--from-host", HOST], link);
        assert_eq!(read["data"]["turns"], 3, "{read}");
        no_key_in("the bundle", &read.to_string());
    }

    let moved = s3.say(
        &live,
        &["share", "update", ID, "--yes", "--expires", "2"],
        "",
    );
    assert!(message(&moved).contains("share it again"), "{moved}");
    let updated = s3.say(&live, &["share", "update", ID, "--yes"], "");
    assert_eq!(
        (&updated["data"]["url"], &updated["data"]["expiresAt"]),
        (&json!(url), &made["expiresAt"])
    );
    assert!(s3.state.lock().unwrap().objects[&object] != first);
    assert_eq!(
        s3.say(&live, &["share", "link", ID], "")["data"]["url"],
        url
    );
    let list = s3.say(&live, &["share", "list"], "");
    let row = &list["data"][0];
    assert_eq!(
        (&row["own"], &row["ended"], &row["title"], &row["project"]),
        (
            &json!(true),
            &json!(false),
            &json!("Light the cove"),
            &json!("lantern-cove")
        )
    );
    assert!(!list.to_string().contains(key) && !list.to_string().contains("X-Amz"));

    // Its bucket's key stays with it once another bucket is set, and goes to no other.
    s3.set(&live, "lantern-two", "AKCOVE2");
    let bucket = live.read(BUCKET_KEYS);
    live.write(
        BUCKET_KEYS,
        &json!({"access": ACCESS, "secret": SECRET, "of": "elsewhere"}).to_string(),
    );
    let other = s3.say(&live, &["share", "remove", ID], "");
    assert!(message(&other).contains("not in the Keychain"), "{other}");
    live.write(BUCKET_KEYS, &bucket);
    assert_eq!(
        s3.say(&live, &["share", "remove", ID], "")["data"]["removed"],
        true
    );
    assert!(s3.state.lock().unwrap().objects.is_empty());
    let gone = s3.say(&live, &["share", "read", "-", "--from-host", HOST], url);
    assert!(message(&gone).contains("not at its bucket"), "{gone}");
    let receipts = live
        .json(&["receipts", "--kind", "share", "--json"], &[])
        .to_string();
    assert!(!receipts.contains("X-Amz") && !receipts.contains(key) && !receipts.contains(address));
    assert!(
        mesa.state.lock().unwrap().heard.is_empty(),
        "Mesa's store was asked"
    );
}

#[test]
fn a_share_whose_link_ended_stays_to_be_removed_from_the_bucket() {
    let (live, s3) = chosen();
    let made = s3.say(&live, &["share", ID, "--yes"], "");
    let id = made["data"]["id"].as_str().unwrap();
    let kept = live.read("keychain/mesa.default.shares.shares");
    let until = made["data"]["expiresAt"].as_str().unwrap();
    live.write(
        "keychain/mesa.default.shares.shares",
        &kept.replace(until, "2026-01-02T00:00:00.000Z"),
    );
    assert_eq!(
        s3.say(&live, &["share", "list"], "")["data"][0]["ended"],
        true
    );
    let stale = s3.say(&live, &["share", "update", ID, "--yes"], "");
    assert!(message(&stale).contains("ended"), "{stale}");
    let again = s3.say(&live, &["share", ID, "--yes"], "");
    assert_eq!(again["ok"], true, "{again}");
    // Removing the ended one leaves the new one, and its mark, alone.
    assert_eq!(s3.say(&live, &["share", "remove", id], "")["ok"], true);
    let record = live.read(&format!(".mesa/default/sessions/{ID}.json"));
    assert!(record.contains(again["data"]["id"].as_str().unwrap()));
    assert_eq!(s3.state.lock().unwrap().objects.len(), 1);

    // One whose bucket's key is gone leaves the list once it ended, and says what stays.
    let kept = live.read("keychain/mesa.default.shares.shares");
    let until = again["data"]["expiresAt"].as_str().unwrap();
    live.write(
        "keychain/mesa.default.shares.shares",
        &kept.replace(until, "2026-01-02T00:00:00.000Z"),
    );
    live.write(BUCKET_KEYS, "{}");
    let id = again["data"]["id"].as_str().unwrap();
    let removed = s3.say(&live, &["share", "remove", id], "");
    assert_eq!(removed["data"]["left"], true, "{removed}");
    assert_eq!(s3.say(&live, &["share", "list"], "")["data"], json!([]));
}

#[test]
fn a_project_can_keep_its_shares_to_the_persons_own_store() {
    let live = Live::new();
    conversation(&live);
    live.write(
        "code/lantern-cove/mesa.yaml",
        "name: lantern-cove\nsharing:\n  store: own\n",
    );
    let s3 = S3::new(&live);
    let none = s3.say(&live, &["share", ID, "--yes"], "");
    assert!(
        message(&none).contains("lantern-cove") && message(&none).contains("mesa share store set"),
        "{none}"
    );
    s3.set(&live, "lantern", ACCESS);
    let mesa = s3.say(&live, &["share", ID, "--yes", "--store", "mesa"], "");
    assert!(message(&mesa).contains("sharing.store: own"), "{mesa}");
    // The profile still says mesa.
    let made = s3.say(&live, &["share", ID, "--yes"], "");
    assert_eq!(made["data"]["own"], true, "{made}");
}

#[test]
fn a_test_of_the_bucket_names_what_is_wrong() {
    let live = Live::new();
    let s3 = S3::new(&live);
    let test = |live: &Live| {
        let said = s3.say(live, &["share", "store", "test"], "")["data"].clone();
        let failed: Vec<(String, String)> = said["checks"]
            .as_array()
            .unwrap_or_else(|| panic!("{said}"))
            .iter()
            .filter(|c| c["ok"] == false)
            .map(|c| {
                (
                    c["check"].as_str().unwrap().into(),
                    c["reason"].as_str().unwrap().into(),
                )
            })
            .collect();
        assert_eq!(said["passed"], failed.is_empty());
        failed
    };
    let one = |check: &str, reason: &str| vec![(check.to_owned(), reason.to_owned())];
    s3.set(&live, "lantern", ACCESS);
    assert_eq!(test(&live), []);
    // One set up before mesaai.dev names the first address alone, where its links still open.
    s3.state.lock().unwrap().cors = Some("https://mesa-hq.pages.dev");
    assert_eq!(test(&live), []);
    s3.state.lock().unwrap().cors = Some("https://mesaai.dev.evil.example");
    assert_eq!(test(&live), one("cors", "cors"));
    s3.state.lock().unwrap().cors = None;
    assert_eq!(test(&live), one("cors", "cors"));
    let (code, text, _) = live.run(&["share", "store", "test"], "", &s3.env());
    assert!(
        code == Some(1)
            && text.contains("\"AllowedOrigins\": [\n      \"https://mesaai.dev\",\n      \"https://mesa-hq.pages.dev\"\n"),
        "{text}"
    );
    s3.state.lock().unwrap().cors = Some("*");
    s3.state.lock().unwrap().public = true;
    assert_eq!(test(&live), one("private", "public"));
    s3.state.lock().unwrap().public = false;
    s3.set(&live, "lantern", "AKWRONG");
    assert_eq!(test(&live), one("upload", "credentials"));
    s3.set(&live, "tidepool", ACCESS);
    assert_eq!(test(&live), one("upload", "bucket"));
    assert!(s3.state.lock().unwrap().objects.is_empty());
}
