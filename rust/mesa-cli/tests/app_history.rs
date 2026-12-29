//! The app cases of `mesa history` (tests/cases), each run by tests/common.

use crate::common;

use common::case;

#[test]
fn history_help() {
    case("history-help", &["history", "--help"], 0);
}

#[test]
fn history_json() {
    case("history-json", &["history", "lantern-cove", "--json"], 0);
}

#[test]
fn history_labels_an_unnamed_conversation_with_its_first_request() {
    let live = common::Live::new();
    let project = live.home.join("code/lantern-cove");
    let sid = "7d1e2f30-2222-4c2d-9e8f-0a1b2c3d4e5f";
    live.write(
        &format!(".claude/projects/lantern-cove/{sid}.jsonl"),
        &format!(
            "{}\n",
            serde_json::json!({"type":"user","sessionId":sid,"cwd":project,
            "message":{"role":"user","content":"Chart the cove"}})
        ),
    );
    let result = live.json(&["history", "lantern-cove", "--json"], &[]);
    assert_eq!(result["data"]["rows"][0]["prompt"], "Chart the cove");

    live.write(".mesa/work/sessions/abcdefgh.json", "{}");
    let result = live.json(&["history", "lantern-cove", "--json"], &[]);
    let row = &result["data"]["rows"][0];
    assert_eq!(row["id"], sid);
    assert!(row.get("prompt").is_none());
}

#[test]
fn history_search_a_json() {
    case(
        "history-search-a-json",
        &["history", "search", "lantern-cove", "a", "--json"],
        2,
    );
}

#[test]
fn history_search_empty_json() {
    case(
        "history-search-empty-json",
        &["history", "search", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn history_search_help() {
    case("history-search-help", &["history", "search", "--help"], 0);
}

#[test]
fn history_search_json() {
    case(
        "history-search-json",
        &["history", "search", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn history_search_no_profile_text() {
    case(
        "history-search-no-profile-text",
        &["--profile", "work", "history", "search", "lantern-cove"],
        3,
    );
}

#[test]
fn history_search_tide_json() {
    case(
        "history-search-tide-json",
        &["history", "search", "lantern-cove", "tide", "--json"],
        0,
    );
}

#[test]
fn history_text() {
    case("history-text", &["history", "lantern-cove"], 0);
}

#[test]
fn history_unknown_json() {
    case("history-unknown-json", &["history", "nope", "--json"], 3);
}
