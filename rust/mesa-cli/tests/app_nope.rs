//! The app cases of `mesa nope` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn unknown_command() {
    case("unknown-command", &["nope", "--json"], 2);
}
