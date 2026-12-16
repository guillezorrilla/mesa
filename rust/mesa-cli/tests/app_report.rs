//! The app cases of `mesa report` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::{Live, case};
use serde_json::json;

#[test]
fn report_help() {
    case("report-help", &["report", "--help"], 0);
}

#[test]
fn report_json() {
    case("report-json", &["report", "x", "hello", "--json"], 2);
}

#[test]
fn report_text() {
    case("report-text", &["report", "finished", "hello"], 2);
}

/// A report of a worker whose profile `blocked` keeps from being written: its exit code and words.
fn refused(live: &Live, env: &[(&str, &str)]) -> String {
    let env = [&[("MESA_SESSION_ID", "work0001")], env].concat();
    let (status, out, err) = live.run(&["report", "done", "Charted"], "", &env);
    assert_ne!(status, Some(0), "{out}");
    let said = format!("{out}{err}");
    assert!(!said.contains("Invalid input"), "{said}");
    said
}

#[test]
fn a_report_that_cannot_be_written_says_so_and_not_that_the_file_is_bad() {
    use std::os::unix::fs::PermissionsExt;
    let live = Live::new();
    live.session("home0001", json!({}));
    live.session("work0001", json!({"parent": "home0001"}));
    let profile = live.home.join(".mesa/default");
    let mode = |mode: u32| {
        std::fs::set_permissions(&profile, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    mode(0o555);
    let plain = refused(&live, &[]);
    let codex = refused(&live, &[("CODEX_SANDBOX", "seatbelt")]);
    mode(0o755);
    assert!(
        plain.contains("permission denied, open '")
            && plain.contains("reports.json")
            && !plain.contains("sandbox"),
        "{plain}"
    );
    assert!(
        codex.contains("asking for escalated permissions"),
        "{codex}"
    );

    let held = format!("{}\n", std::process::id());
    live.write(".mesa/default/reports.json.lock", &held);
    let locked = refused(&live, &[]);
    assert!(locked.contains("reports.json is locked by"), "{locked}");
    std::fs::remove_file(profile.join("reports.json.lock")).unwrap();

    live.json(
        &["report", "done", "Charted", "--json"],
        &[("MESA_SESSION_ID", "work0001")],
    );
    assert!(live.read(".mesa/default/reports.json").contains("Charted"));
}
