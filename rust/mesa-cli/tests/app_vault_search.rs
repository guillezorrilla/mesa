//! What `mesa vault search` lists by default, and what it takes to see the rest.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::bots::mesa;
use serde_json::Value;

/// A vault with `notes`, each a path and its text.
fn with(notes: &[(&str, &str)]) -> Live {
    let live = Live::new();
    let vault = mesa(&live, &["vault", "status"], &[])["path"].clone();
    for (path, text) in notes {
        let file = std::path::Path::new(vault.as_str().unwrap()).join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    live
}

fn search(live: &Live, args: &[&str]) -> Value {
    mesa(live, &[&["vault", "search"], args].concat(), &[])
}

fn paths(found: &Value) -> Vec<&str> {
    let items = found["items"].as_array().unwrap().iter();
    let mut paths: Vec<_> = items.map(|i| i["path"].as_str().unwrap()).collect();
    paths.sort_unstable();
    paths
}

#[test]
fn history_is_left_out_and_counted() {
    let live = with(&[
        ("wiki/lantern.md", "The brass lantern.\n"),
        ("raw/lantern.md", "A clipping on the brass lantern.\n"),
        ("Garden/lantern.md", "My brass lantern.\n"),
        ("receipts/2026/01/lantern.md", "Saved the brass lantern.\n"),
        ("archive/lantern.md", "An older brass lantern.\n"),
        ("log.md", "- brass lantern\n"),
        ("index.md", "- brass lantern\n"),
    ]);
    let words = ["brass", "lantern"];
    let found = search(&live, &words);
    let known = ["Garden/lantern.md", "raw/lantern.md", "wiki/lantern.md"];
    assert_eq!(paths(&found), known);
    assert_eq!((&found["total"], &found["leftOut"]), (&3.into(), &4.into()));
    let more = found["more"].as_str().unwrap();
    assert!(
        more.starts_with("4 left out") && more.contains("--all"),
        "{more}"
    );
    let (_, said, _) = live.run(&["vault", "search", "brass", "lantern"], "", &[]);
    assert!(said.contains(more), "{said}");
    // A kind is no category: history stays out.
    let found = search(&live, &["brass", "lantern", "--type", "markdown"]);
    assert_eq!(paths(&found), known);

    let found = search(&live, &["brass", "lantern", "--all"]);
    assert_eq!((&found["total"], &found["leftOut"]), (&7.into(), &0.into()));
    assert_eq!(found["more"], Value::Null);
    for (category, path) in [
        ("receipts", "receipts/2026/01/lantern.md"),
        ("log", "log.md"),
        ("index", "index.md"),
    ] {
        let found = search(&live, &["brass", "lantern", "--type", category]);
        assert_eq!(paths(&found), [path]);
    }
}

#[test]
fn a_phrase_needs_half_its_content_words() {
    let live = with(&[
        ("wiki/half.md", "brass lantern harbour\n"),
        ("wiki/weak.md", "brass lantern\n"),
    ]);
    let phrase = "brass lantern harbour ferry timetable";
    let found = search(&live, &[phrase]);
    assert_eq!(paths(&found), ["wiki/half.md"]);
    assert_eq!(found["leftOut"], 1);
    let found = search(&live, &[phrase, "--all"]);
    assert_eq!(paths(&found), ["wiki/half.md", "wiki/weak.md"]);
    // Of four, two are half.
    let found = search(&live, &["brass lantern ferry timetable"]);
    assert_eq!(paths(&found).len(), 2);
}

#[test]
fn ten_are_listed_unless_a_limit_says_otherwise() {
    let names: Vec<String> = (0..12).map(|n| format!("wiki/buoy-{n}.md")).collect();
    let notes: Vec<_> = names.iter().map(|n| (n.as_str(), "A buoy.\n")).collect();
    let live = with(&notes);
    for (args, listed) in [
        (&["buoy"][..], 10),
        (&["buoy", "--limit", "11"], 11),
        (&["buoy", "--all"], 12),
        (&["buoy", "--all", "--limit", "3"], 3),
    ] {
        let found = search(&live, args);
        assert_eq!((paths(&found).len(), &found["total"]), (listed, &12.into()));
        assert_eq!(found["truncated"], listed < 12);
    }
}
