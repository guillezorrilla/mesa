//! The app cases of `mesa gates` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn example_040_gates() {
    case(
        "example-040-gates",
        &[
            "gates",
            "create",
            "--task",
            "t-a1",
            "Store tide heights in metres or feet?",
            "--options",
            "metres,feet",
            "--json",
        ],
        3,
    );
}

#[test]
fn gates_advise_help() {
    case("gates-advise-help", &["gates", "advise", "--help"], 0);
}

#[test]
fn gates_advise_json() {
    case("gates-advise-json", &["gates", "advise", "x", "--json"], 3);
}

#[test]
fn gates_advise_resolved_json() {
    case(
        "gates-advise-resolved-json",
        &["gates", "advise", "g-tide0002", "--json"],
        3,
    );
}

#[test]
fn gates_create_blank_json() {
    case(
        "gates-create-blank-json",
        &[
            "gates",
            "create",
            " ",
            "--task",
            "t",
            "--options",
            "a,b",
            "--json",
        ],
        2,
    );
}

#[test]
fn gates_create_help() {
    case("gates-create-help", &["gates", "create", "--help"], 0);
}

#[test]
fn gates_create_json() {
    case(
        "gates-create-json",
        &[
            "gates",
            "create",
            "x",
            "--task",
            "x",
            "--options",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn gates_create_live_json() {
    case(
        "gates-create-live-json",
        &[
            "gates",
            "create",
            "--task",
            "t-tide0003",
            "Which colour?",
            "--options",
            "blue, red",
            "--json",
        ],
        0,
    );
}

#[test]
fn gates_create_live_text() {
    case(
        "gates-create-live-text",
        &[
            "gates",
            "create",
            "--task",
            "t-tide0002",
            "Metric?",
            "--options",
            "yes,no",
        ],
        0,
    );
}

#[test]
fn gates_create_same_json() {
    case(
        "gates-create-same-json",
        &[
            "gates",
            "create",
            "Q?",
            "--task",
            "t",
            "--options",
            "a, a",
            "--json",
        ],
        2,
    );
}

#[test]
fn gates_create_settled_json() {
    case(
        "gates-create-settled-json",
        &[
            "gates",
            "create",
            "--task",
            "t-tide0001",
            "Which?",
            "--options",
            "a,b",
            "--json",
        ],
        2,
    );
}

#[test]
fn gates_create_unknown_json() {
    case(
        "gates-create-unknown-json",
        &[
            "gates",
            "create",
            "--task",
            "t-zzz",
            "Which?",
            "--options",
            "a,b",
            "--json",
        ],
        3,
    );
}

#[test]
fn gates_help() {
    case("gates-help", &["gates", "--help"], 0);
}

#[test]
fn gates_json() {
    case("gates-json", &["gates", "--json"], 0);
}

#[test]
fn gates_open_json() {
    case("gates-open-json", &["gates", "--json"], 0);
}

#[test]
fn gates_open_text() {
    case("gates-open-text", &["gates"], 0);
}

#[test]
fn gates_resolve_help() {
    case("gates-resolve-help", &["gates", "resolve", "--help"], 0);
}

#[test]
fn gates_resolve_json() {
    case(
        "gates-resolve-json",
        &["gates", "resolve", "x", "x", "--json"],
        3,
    );
}

#[test]
fn gates_resolve_unknown_text() {
    case(
        "gates-resolve-unknown-text",
        &["gates", "resolve", "g-nope", "metres"],
        3,
    );
}

#[test]
fn gates_task_json() {
    case(
        "gates-task-json",
        &["gates", "--task", "t-tide0004", "--json"],
        0,
    );
}
