//! The app cases of `mesa mesa` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn version() {
    case("version", &["--version"], 0);
}
