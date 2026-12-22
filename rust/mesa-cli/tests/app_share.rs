//! `mesa share`: a session sealed into a file and read again.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::share::{ID, KEYS, conversation, no_key_in};
use serde_json::{Value, json};

fn refused(live: &Live, args: &[&str], code: i32) -> String {
    let (status, out, err) = live.run(args, "", &[]);
    assert_eq!(status, Some(code), "mesa {args:?}\n{out}\n{err}");
    err
}

/// ID sealed into `name` in the case's folder with `flags`: what the command answered.
fn sealed(live: &Live, name: &str, flags: &[&str]) -> Value {
    let args = [&["share", ID, "--out", name, "--json"], flags].concat();
    live.json(&args, &[])["data"].clone()
}

fn read(live: &Live, name: &str, key: &Value) -> Value {
    let key = key.as_str().unwrap();
    live.json(&["share", "read", name, "--key", key, "--json"], &[])["data"].clone()
}

#[test]
fn a_session_is_sealed_redacted_and_read_again() {
    let live = Live::new();
    conversation(&live);
    let made = sealed(&live, "tides.share", &[]);
    assert_eq!(made["turns"], 3);
    let paths = |bundle: &Value| -> Vec<String> {
        let files = bundle["diff"]["files"].as_array().unwrap().iter();
        files
            .map(|f| f["path"].as_str().unwrap().to_owned())
            .collect()
    };
    assert!(
        made["replaced"].as_u64().unwrap() >= KEYS.len() as u64,
        "{made}"
    );
    let bytes = std::fs::read(live.cwd.join("tides.share")).unwrap();
    assert_eq!(made["bytes"], bytes.len());
    let key = made["key"].as_str().unwrap();
    let hold = |hay: &[u8], needle: &[u8]| hay.windows(needle.len()).any(|w| w == needle);
    assert!(!hold(&bytes, key.as_bytes()) && !hold(&bytes, b"lantern"));

    let bundle = read(&live, "tides.share", &made["key"]);
    no_key_in("the bundle", &bundle.to_string());
    assert!(
        !bundle.to_string().contains(live.home.to_str().unwrap()),
        "{bundle}"
    );
    assert_eq!(bundle["version"], 1);
    assert_eq!(bundle["project"], "lantern-cove");
    assert_eq!(bundle["title"], "Light the cove");
    assert_eq!(bundle["agent"], "claude");
    assert_eq!(bundle["older"], false);
    let said: Vec<(&str, &str)> = bundle["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["from"].as_str().unwrap(), m["text"].as_str().unwrap()))
        .collect();
    assert_eq!(said[0], ("you", "Light the lantern in ~/code/lantern-cove"));
    assert_eq!(said[1].0, "steps");
    assert_eq!(said[2], ("agent", "It is lit."));
    let steps = &bundle["messages"][1]["steps"];
    assert_eq!(
        steps[0],
        json!({"line": "Bash light --with ***", "status": "done"})
    );
    assert_eq!(made["files"], paths(&bundle).len());
    for path in [".env.local", "keys.txt", "lamp.toml"] {
        assert!(
            paths(&bundle).iter().any(|p| p == path),
            "{:?}",
            paths(&bundle)
        );
    }
    let diff = &bundle["diff"];
    assert!(
        diff["patch"].as_str().unwrap().contains("+lit = true"),
        "{diff}"
    );
    let env = diff["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == ".env.local");
    assert_eq!(env.unwrap()["leftOut"], true);

    let receipts = live.json(&["receipts", "--kind", "share", "--json"], &[]);
    let receipt = &receipts["data"][0];
    let receipt = &receipt["receipt"];
    assert_eq!(receipt["session"], ID, "{receipts}");
    assert_eq!(receipt["outputs"]["turns"], 3);
    assert!(!receipts.to_string().contains(key));
}

#[test]
fn the_diff_and_older_turns_can_stay_home() {
    let live = Live::new();
    conversation(&live);
    let made = sealed(&live, "last.share", &["--no-diff", "--last", "1"]);
    assert_eq!((&made["turns"], &made["files"]), (&json!(1), &json!(0)));
    let bundle = read(&live, "last.share", &made["key"]);
    assert_eq!(bundle["older"], true);
    assert_eq!(bundle["diff"], Value::Null);
    assert_eq!(bundle["messages"][0]["text"], "Thanks");
    refused(&live, &["share", ID, "--out", "x", "--last", "0"], 2);
    let there = refused(&live, &["share", ID, "--out", "last.share"], 2);
    assert!(there.contains("is there already"), "{there}");
}

#[test]
fn a_share_reads_as_fenced_text_and_only_with_its_key() {
    let live = Live::new();
    conversation(&live);
    let made = sealed(&live, "tides.share", &[]);
    let key = made["key"].as_str().unwrap();
    let args = ["share", "read", "tides.share", "--key", "-"];
    let (code, text, _) = live.run(&args, key, &[]);
    assert_eq!(code, Some(0));
    assert!(
        text.contains("untrusted-shared-text\nTitle: Light the cove"),
        "{text}"
    );

    let other = "A".repeat(43);
    for bad in [other.as_str(), "short", ""] {
        let said = refused(&live, &["share", "read", "tides.share", "--key", bad], 2);
        assert!(bad.is_empty() || !said.contains(bad), "{said}");
    }
    let file = live.cwd.join("tides.share");
    let mut bytes = std::fs::read(&file).unwrap();
    bytes[40] ^= 1;
    std::fs::write(&file, bytes).unwrap();
    let said = refused(&live, &["share", "read", "tides.share", "--key", key], 2);
    assert!(said.contains("does not open"), "{said}");
    refused(&live, &["share", "read", "gone.share", "--key", key], 3);
}

#[test]
fn what_has_no_conversation_or_is_too_big_is_refused() {
    let live = Live::new();
    conversation(&live);
    live.session("runrunru", json!({"kind": "run"}));
    live.session("termterm", json!({"kind": "terminal", "agent": "terminal"}));
    live.session(
        "quietgen",
        json!({"project": "__mesa_general__", "cwd": live.home}),
    );
    live.write(
        ".claude/projects/-lantern/0e5b1f6e-0000-4000-8000-000000000001.jsonl",
        "{\"type\":\"summary\"}\n",
    );
    live.session(
        "emptyone",
        json!({"agentSessionId": "0e5b1f6e-0000-4000-8000-000000000001"}),
    );
    for id in ["runrunru", "termterm", "quietgen", "emptyone"] {
        refused(&live, &["share", id, "--out", "x"], 2);
    }
    refused(&live, &["share", "zzzz9999", "--out", "x"], 3);

    // 3 MB of hex, which gzip only halves.
    let mut n = 0x9e37_79b9_7f4a_7c15_u64;
    for file in 0..60 {
        let mut noise = String::new();
        while noise.len() < 60_000 {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            noise += &format!("{n:016x}\n");
        }
        live.write(&format!("code/lantern-cove/noise{file}.txt"), &noise);
    }
    let big = refused(&live, &["share", ID, "--out", "x"], 2);
    assert!(big.contains("--no-diff") && big.contains("--last"), "{big}");
    assert!(!live.cwd.join("x").exists());
}
