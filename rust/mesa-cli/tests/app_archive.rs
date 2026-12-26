//! The app cases of `mesa archive` (tests/cases), each run by tests/common.

use crate::common;

use common::case;

#[test]
fn archive_help() {
    case("archive-help", &["archive", "--help"], 0);
}

#[test]
fn archive_json() {
    case("archive-json", &["archive", "b2c3d4e5", "--json"], 3);
}
