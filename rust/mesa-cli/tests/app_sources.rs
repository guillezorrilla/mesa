//! The app cases of `mesa sources` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::{Live, case};

#[test]
fn sources_browse_help() {
    case("sources-browse-help", &["sources", "browse", "--help"], 0);
}

#[test]
fn sources_browse_json() {
    case(
        "sources-browse-json",
        &["sources", "browse", "x", "--json"],
        2,
    );
}

#[test]
fn sources_browse_text() {
    case("sources-browse-text", &["sources", "browse", "jira"], 2);
}

#[test]
fn sources_connect_json() {
    case(
        "sources-connect-json",
        &["sources", "connect", "x", "--json"],
        2,
    );
}

#[test]
fn sources_disconnect_help() {
    case(
        "sources-disconnect-help",
        &["sources", "disconnect", "--help"],
        0,
    );
}

#[test]
fn sources_disconnect_json() {
    case(
        "sources-disconnect-json",
        &["sources", "disconnect", "x", "--json"],
        2,
    );
}

#[test]
fn sources_list_help() {
    case("sources-list-help", &["sources", "list", "--help"], 0);
}

#[test]
fn sources_list_json() {
    case("sources-list-json", &["sources", "list", "--json"], 0);
}

#[test]
fn sources_list_text() {
    case("sources-list-text", &["sources", "list"], 0);
}

/// A company's own Broker may have no app for a source: that is said, and no browser opens.
#[test]
fn a_source_the_broker_in_use_does_not_have_is_said_before_the_browser() {
    let live = Live::new();
    let base = common::http::serve(&live, |request| {
        let about = r#"{"broker":"mesa","sources":["linear"]}"#;
        let asked = request.line.contains("/about ");
        Some((if asked { 200 } else { 404 }, String::new(), about.into()))
    });
    let env = [("MESA_BROKER_URL", &*base)];
    let said = live.said(&["sources", "connect", "github", "--json"], "", &env);
    let message = said["error"]["message"].as_str().unwrap();
    assert!(message.starts_with("GitHub is not set up at "), "{said}");
}
