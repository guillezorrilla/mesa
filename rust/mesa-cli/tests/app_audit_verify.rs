//! The app cases of `mesa audit verify`: what was done to collected files, and what is no fault.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use std::path::PathBuf;

use common::Live;
use common::audit::{lines, receipt, records, text_in};
use serde_json::{Value, json};

/// A folder with an export of six lines and more, and its only file.
fn exported(live: &Live) -> PathBuf {
    records(live, "default", 'p');
    let out = live.root.join("out");
    live.json(
        &["audit", "export", "--to", out.to_str().unwrap(), "--json"],
        &[],
    );
    let mut files = std::fs::read_dir(out).unwrap().flatten();
    files.next().unwrap().path()
}

fn verified(live: &Live) -> Value {
    let out = live.root.join("out");
    let args = ["audit", "verify", out.to_str().unwrap(), "--json"];
    let (code, said, err) = live.run(&args, "", &[]);
    let said: Value = serde_json::from_str(&said).unwrap_or_else(|_| panic!("{said}{err}"));
    let said = said["data"].clone();
    assert_eq!(code, Some(i32::from(said["intact"] != true)), "{said}");
    said
}

#[test]
fn what_was_done_to_a_line_is_named_with_its_number() {
    let live = Live::new();
    let file = exported(&live);
    let whole = std::fs::read_to_string(&file).unwrap();
    let all: Vec<&str> = whole.lines().collect();
    let good = verified(&live);
    assert_eq!(
        (&good["intact"], &good["first"]),
        (&json!(true), &Value::Null)
    );
    assert_eq!(good["logs"][0]["lines"], all.len());
    let edited = all[2].replace("\"app\":\"", "\"app\":\"9");
    assert_ne!(edited, all[2]);
    let forged = all[3].replace("\"app\":\"", "\"app\":\"9");
    let with = |at: usize, new: &[&str], gone: usize| {
        let mut lines = all.clone();
        lines.splice(at..at + gone, new.iter().copied());
        lines.join("\n") + "\n"
    };
    for (what, seq, text) in [
        ("changed", 3, with(2, &[&edited], 1)),
        ("changed", 3, with(2, &["{\"v\":1, cut"], 1)),
        ("removed", 3, with(2, &[], 1)),
        ("removed", 1, with(0, &[], 1)),
        ("put_in", 4, with(3, &[&forged], 0)),
        ("put_in", 4, with(4, &[&forged], 0)),
    ] {
        std::fs::write(&file, text).unwrap();
        let said = verified(&live);
        assert_eq!(
            (&said["first"]["what"], &said["first"]["seq"]),
            (&json!(what), &json!(seq)),
            "{said}"
        );
        assert_eq!(said["problems"], 1, "{said}");
    }
    std::fs::write(&file, with(2, &["not a line"], 0)).unwrap();
    let said = verified(&live);
    assert_eq!(
        (&said["first"]["what"], &said["first"]["line"]),
        (&json!("put_in"), &json!(3)),
        "{said}"
    );
    // The same batch twice, and lines in another order, are how a collector keeps them.
    let mut turned = all.clone();
    turned.reverse();
    turned.push(all[1]);
    std::fs::write(&file, turned.join("\n")).unwrap();
    let said = verified(&live);
    assert_eq!(
        (&said["intact"], &said["repeated"]),
        (&json!(true), &json!(1)),
        "{said}"
    );
}

#[test]
fn a_log_that_starts_over_vouches_for_the_end_of_the_one_before() {
    let live = Live::new();
    let file = exported(&live);
    let kept = std::fs::read_dir(live.home.join(".mesa/default/audit")).unwrap();
    for entry in kept.flatten() {
        let _ = std::fs::remove_file(entry.path().join("written"));
    }
    receipt(
        &live,
        "01KDXB00000000000000000009",
        "default",
        "kind: share\ncommand: mesa share\n",
    );
    let out = live.root.join("out");
    live.json(
        &["audit", "export", "--to", out.to_str().unwrap(), "--json"],
        &[],
    );
    let said = verified(&live);
    assert_eq!(said["intact"], true, "{said}");
    assert_eq!(said["logs"][1]["started"], "record_lost");
    // The last line of the first log taken out: no line after it in that log would show it.
    let text = std::fs::read_to_string(&file).unwrap();
    let mut all: Vec<&str> = text.lines().collect();
    let second = all.iter().rposition(|l| l.contains("log.started")).unwrap();
    all.remove(second - 1);
    std::fs::write(&file, all.join("\n")).unwrap();
    let said = verified(&live);
    assert_eq!(
        (&said["first"]["what"], &said["first"]["seq"]),
        (&json!("removed"), &json!(second)),
        "{said}"
    );
}

#[test]
fn a_folder_without_a_line_is_no_proof_of_anything() {
    let live = Live::new();
    std::fs::create_dir_all(live.root.join("out")).unwrap();
    let said = live.said(
        &[
            "audit",
            "verify",
            live.root.join("out").to_str().unwrap(),
            "--json",
        ],
        "",
        &[],
    );
    assert_eq!(said["error"]["code"], "not_found");
    assert!(lines(&text_in(&live.root.join("out"))).is_empty());
}
