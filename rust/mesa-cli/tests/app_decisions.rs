//! The app cases of `mesa decisions` (tests/cases), each run by tests/common.

use crate::common;

use common::case;

#[test]
fn decisions_advise_help() {
    case(
        "decisions-advise-help",
        &["decisions", "advise", "--help"],
        0,
    );
}

#[test]
fn decisions_advise_json() {
    case(
        "decisions-advise-json",
        &["decisions", "advise", "x", "--json"],
        2,
    );
}

#[test]
fn decisions_context_help() {
    case(
        "decisions-context-help",
        &["decisions", "context", "--help"],
        0,
    );
}

#[test]
fn decisions_context_json() {
    case(
        "decisions-context-json",
        &["decisions", "context", "--json"],
        2,
    );
}

#[test]
fn decisions_evaluate_array_json() {
    case(
        "decisions-evaluate-array-json",
        &["decisions", "evaluate", "--json"],
        2,
    );
}

#[test]
fn decisions_evaluate_help() {
    case(
        "decisions-evaluate-help",
        &["decisions", "evaluate", "--help"],
        0,
    );
}

#[test]
fn decisions_evaluate_json() {
    case(
        "decisions-evaluate-json",
        &["decisions", "evaluate", "--json"],
        2,
    );
}

#[test]
fn decisions_evaluate_no_session_json() {
    case(
        "decisions-evaluate-no-session-json",
        &["decisions", "evaluate", "--json"],
        2,
    );
}

#[test]
fn decisions_evaluate_not_json_text() {
    case(
        "decisions-evaluate-not-json-text",
        &["decisions", "evaluate"],
        2,
    );
}

#[test]
fn decisions_evaluate_string_text() {
    case(
        "decisions-evaluate-string-text",
        &["decisions", "evaluate"],
        2,
    );
}

#[test]
fn decisions_evaluate_unknown_session_json() {
    case(
        "decisions-evaluate-unknown-session-json",
        &["decisions", "evaluate", "--session", "abcd1234", "--json"],
        2,
    );
}

#[test]
fn decisions_key_list_help() {
    case(
        "decisions-key-list-help",
        &["decisions", "key", "list", "--help"],
        0,
    );
}

#[test]
fn decisions_key_list_json() {
    case(
        "decisions-key-list-json",
        &["decisions", "key", "list", "--json"],
        0,
    );
}

#[test]
fn decisions_key_remove_help() {
    case(
        "decisions-key-remove-help",
        &["decisions", "key", "remove", "--help"],
        0,
    );
}

#[test]
fn decisions_key_remove_json() {
    case(
        "decisions-key-remove-json",
        &["decisions", "key", "remove", "x", "--json"],
        2,
    );
}

#[test]
fn decisions_key_remove_text() {
    case(
        "decisions-key-remove-text",
        &["decisions", "key", "remove", "openai"],
        2,
    );
}

#[test]
fn decisions_key_set_help() {
    case(
        "decisions-key-set-help",
        &["decisions", "key", "set", "--help"],
        0,
    );
}

#[test]
fn decisions_key_set_json() {
    case(
        "decisions-key-set-json",
        &["decisions", "key", "set", "x", "--json"],
        2,
    );
}

#[test]
fn decisions_log_bad_days_json() {
    case(
        "decisions-log-bad-days-json",
        &["decisions", "log", "--days", "x", "--json"],
        2,
    );
}

#[test]
fn decisions_log_days_json() {
    case(
        "decisions-log-days-json",
        &["decisions", "log", "--days", "30", "--json"],
        0,
    );
}

#[test]
fn decisions_log_help() {
    case("decisions-log-help", &["decisions", "log", "--help"], 0);
}

#[test]
fn decisions_log_json() {
    case("decisions-log-json", &["decisions", "log", "--json"], 0);
}

#[test]
fn decisions_log_text() {
    case("decisions-log-text", &["decisions", "log"], 0);
}

#[test]
fn decisions_mcp_tools_json() {
    case(
        "decisions-mcp-tools-json",
        &["decisions", "mcp", "--tools", "--json"],
        0,
    );
}

#[test]
fn decisions_mcp_tools_text() {
    case(
        "decisions-mcp-tools-text",
        &["decisions", "mcp", "--tools"],
        0,
    );
}

#[test]
fn decisions_off_help() {
    case("decisions-off-help", &["decisions", "off", "--help"], 0);
}

#[test]
fn decisions_off_json() {
    case("decisions-off-json", &["decisions", "off", "--json"], 2);
}

#[test]
fn decisions_on_help() {
    case("decisions-on-help", &["decisions", "on", "--help"], 0);
}

#[test]
fn decisions_on_json() {
    case("decisions-on-json", &["decisions", "on", "--json"], 2);
}

#[test]
fn decisions_place_help() {
    case("decisions-place-help", &["decisions", "place", "--help"], 0);
}

#[test]
fn decisions_place_json() {
    case("decisions-place-json", &["decisions", "place", "--json"], 0);
}

#[test]
fn decisions_place_text() {
    case("decisions-place-text", &["decisions", "place"], 0);
}

#[test]
fn decisions_prepare_help() {
    case(
        "decisions-prepare-help",
        &["decisions", "prepare", "--help"],
        0,
    );
}

#[test]
fn decisions_prepare_json() {
    case(
        "decisions-prepare-json",
        &["decisions", "prepare", "--json"],
        2,
    );
}

#[test]
fn jev_status_uses_the_new_measurements_and_respects_the_experimental_switch() {
    let live = common::Live::new();
    live.write("keychain/mesa-default-decisions.typesafe", "invented");
    live.json(&["decisions", "use", "jev", "--json"], &[]);
    live.session("tidesess", serde_json::json!({}));
    let status = ["decisions", "status", "--session", "tidesess", "--json"];
    let on = live.json(&status, &[]);
    let sites = &on["data"]["sites"];
    assert_eq!(sites[0]["site"], "relevance");
    assert_eq!(sites[0]["mode"], "automatic");
    assert_eq!(sites[0]["experimental"], true);
    assert_eq!(sites[0]["acceptAt"], 0.813);
    assert_eq!(
        sites[0]["measured"],
        serde_json::json!({"quality": {"n": 30, "accepted": 27, "right": 27}})
    );
    assert_eq!(sites[1]["acceptAt"], 0.6);
    assert_eq!(sites[2]["acceptAt"], 0.8);
    live.json(
        &["config", "set", "decisions.experimental", "false", "--json"],
        &[],
    );
    assert_eq!(
        live.json(&status, &[])["data"]["sites"][0]["mode"],
        "on-demand"
    );
}

#[test]
fn decisions_status_help() {
    case(
        "decisions-status-help",
        &["decisions", "status", "--help"],
        0,
    );
}

#[test]
fn decisions_status_json() {
    case(
        "decisions-status-json",
        &["decisions", "status", "--json"],
        2,
    );
}

#[test]
fn decisions_status_text() {
    case("decisions-status-text", &["decisions", "status"], 2);
}

#[test]
fn decisions_use_clef_text() {
    case("decisions-use-clef-text", &["decisions", "use", "clef"], 2);
}

#[test]
fn decisions_use_help() {
    case("decisions-use-help", &["decisions", "use", "--help"], 0);
}

#[test]
fn decisions_use_jev_json() {
    case(
        "decisions-use-jev-json",
        &["decisions", "use", "jev", "--json"],
        2,
    );
}

#[test]
fn decisions_use_json() {
    case(
        "decisions-use-json",
        &["decisions", "use", "x", "--json"],
        2,
    );
}

#[test]
fn decisions_use_text() {
    case("decisions-use-text", &["decisions", "use", "gpt"], 2);
}

#[test]
fn example_020_decisions() {
    case(
        "example-020-decisions",
        &["decisions", "key", "set", "typesafe"],
        2,
    );
}

#[test]
fn example_021_decisions() {
    case("example-021-decisions", &["decisions", "key", "list"], 0);
}

#[test]
fn example_022_decisions() {
    case("example-022-decisions", &["decisions", "use", "jev"], 2);
}
