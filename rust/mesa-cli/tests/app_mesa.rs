//! The app cases of `mesa mesa` (tests/cases), each run by tests/common.

use crate::common;

use common::case;

#[test]
fn version() {
    case("version", &["--version"], 0);
}
