//! The app cases of `mesa adopt` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn adopt_empty_name_json() {
    case(
        "adopt-empty-name-json",
        &[
            "adopt",
            "11111111-2222-4333-8444-555555555555",
            "--name",
            " ",
            "--json",
        ],
        2,
    );
}

#[test]
fn adopt_help() {
    case("adopt-help", &["adopt", "--help"], 0);
}

#[test]
fn adopt_json() {
    case("adopt-json", &["adopt", "x", "--json"], 2);
}

#[test]
fn adopt_name_empty_json() {
    case(
        "adopt-name-empty-json",
        &[
            "adopt",
            "36c173f2-803e-4845-bd97-a032b37c6d6d",
            "--name",
            " ",
            "--json",
        ],
        2,
    );
}

#[test]
fn adopt_no_resume_text() {
    case(
        "adopt-no-resume-text",
        &[
            "adopt",
            "11111111-2222-4333-8444-555555555555",
            "--no-resume",
            "--project",
            "lantern-cove",
        ],
        3,
    );
}

#[test]
fn adopt_text() {
    case("adopt-text", &["adopt", "NOT-A-UUID"], 2);
}

#[test]
fn adopt_uuid_json() {
    case(
        "adopt-uuid-json",
        &["adopt", "11111111-2222-4333-8444-555555555555", "--json"],
        3,
    );
}

#[test]
fn example_046_adopt() {
    case(
        "example-046-adopt",
        &[
            "adopt",
            "36c173f2-803e-4845-bd97-a032b37c6d6d",
            "--project",
            "lantern-cove",
        ],
        3,
    );
}
