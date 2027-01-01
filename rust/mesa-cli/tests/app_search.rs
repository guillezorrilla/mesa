//! The app cases of `mesa search` (tests/cases), each run by tests/common.

use crate::common;

use common::{Live, case};
use serde_json::json;

#[test]
fn search_grid_json() {
    case("search-grid-json", &["search", "grid", "--json"], 0);
}

#[test]
fn search_help() {
    case("search-help", &["search", "--help"], 0);
}

#[test]
fn search_json() {
    case("search-json", &["search", "--json"], 0);
}

#[test]
fn search_lantern_text() {
    case("search-lantern-text", &["search", "lantern"], 0);
}

#[test]
fn search_sessions_json() {
    case(
        "search-sessions-json",
        &["search", "--sessions", "--json"],
        0,
    );
}

#[test]
fn search_finds_a_bot_between_the_projects_and_the_sessions() {
    let live = Live::new();
    common::bots::scout(&live);
    let hits = live.json(&["search", "--json"], &[])["data"].clone();
    let hits = hits.as_array().unwrap();
    let bot = hits.iter().position(|hit| hit["kind"] == "bot").unwrap();
    assert_eq!(
        hits[bot],
        json!({"kind": "bot", "id": "scout", "label": "Scout", "detail": "Bot in lantern-cove"})
    );
    assert_eq!(hits[bot - 1]["kind"], "project");
}
