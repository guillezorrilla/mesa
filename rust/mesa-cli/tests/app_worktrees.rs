//! The app cases of `mesa worktrees` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::{Live, case};

#[test]
fn worktrees_apply_help() {
    case("worktrees-apply-help", &["worktrees", "apply", "--help"], 0);
}

#[test]
fn worktrees_apply_json() {
    case(
        "worktrees-apply-json",
        &[
            "worktrees",
            "apply",
            "lantern-cove",
            "--action",
            "x",
            "--token",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn worktrees_create_bad_branch_json() {
    case(
        "worktrees-create-bad-branch-json",
        &["worktrees", "create", "lantern-cove", "a..b", "--json"],
        2,
    );
}

#[test]
fn worktrees_create_base_json() {
    case(
        "worktrees-create-base-json",
        &[
            "worktrees",
            "create",
            "lantern-cove",
            "feat/one",
            "--base",
            "main",
            "--json",
        ],
        0,
    );
}

#[test]
fn worktrees_create_help() {
    case(
        "worktrees-create-help",
        &["worktrees", "create", "--help"],
        0,
    );
}

#[test]
fn worktrees_create_json() {
    case(
        "worktrees-create-json",
        &["worktrees", "create", "lantern-cove", "x", "--json"],
        0,
    );
}

#[test]
fn worktrees_create_unknown_json() {
    case(
        "worktrees-create-unknown-json",
        &["worktrees", "create", "nope", "x", "--json"],
        3,
    );
}

#[test]
fn worktrees_list_bad_state_json() {
    case(
        "worktrees-list-bad-state-json",
        &[
            "worktrees",
            "list",
            "lantern-cove",
            "--state",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn worktrees_list_branch_json() {
    case(
        "worktrees-list-branch-json",
        &[
            "worktrees",
            "list",
            "lantern-cove",
            "--branch",
            "nope",
            "--json",
        ],
        0,
    );
}

#[test]
fn worktrees_list_help() {
    case("worktrees-list-help", &["worktrees", "list", "--help"], 0);
}

#[test]
fn worktrees_list_json() {
    case(
        "worktrees-list-json",
        &["worktrees", "list", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn worktrees_list_ready_json() {
    case(
        "worktrees-list-ready-json",
        &[
            "worktrees",
            "list",
            "lantern-cove",
            "--state",
            "ready",
            "--json",
        ],
        0,
    );
}

#[test]
fn worktrees_list_refresh_json() {
    case(
        "worktrees-list-refresh-json",
        &["worktrees", "list", "lantern-cove", "--refresh", "--json"],
        2,
    );
}

#[test]
fn worktrees_list_text() {
    case(
        "worktrees-list-text",
        &["worktrees", "list", "lantern-cove"],
        0,
    );
}

#[test]
fn worktrees_preview_help() {
    case(
        "worktrees-preview-help",
        &["worktrees", "preview", "--help"],
        0,
    );
}

#[test]
fn worktrees_preview_json() {
    case(
        "worktrees-preview-json",
        &[
            "worktrees",
            "preview",
            "lantern-cove",
            "--action",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn worktrees_rerun_help() {
    case("worktrees-rerun-help", &["worktrees", "rerun", "--help"], 0);
}

#[test]
fn worktrees_rerun_json() {
    case(
        "worktrees-rerun-json",
        &["worktrees", "rerun", "lantern-cove", "x", "--json"],
        3,
    );
}

#[test]
fn worktrees_rerun_missing_text() {
    case(
        "worktrees-rerun-missing-text",
        &["worktrees", "rerun", "lantern-cove", "/nowhere/x"],
        3,
    );
}

#[test]
fn worktrees_rerun_unknown_json() {
    case(
        "worktrees-rerun-unknown-json",
        &["worktrees", "rerun", "nowhere", "x", "--json"],
        3,
    );
}

/// `worktrees apply` on a worktree a running session holds: the preview names the holder and
/// is not forceable, so apply refuses even with --force, and the worktree stays.
#[test]
fn worktrees_apply_refuses_while_a_session_holds_it() {
    let live = Live::new();
    let made = live.json(
        &["worktrees", "create", "lantern-cove", "feat/tide", "--json"],
        &[],
    );
    let path = made["data"]["path"].as_str().unwrap();
    let working = serde_json::json!({"state": "working", "confidence": 1, "at": "2026-01-01T10:00:00.000Z", "source": "hook"});
    live.session(
        "ee000005",
        serde_json::json!({"worktree": {"path": path, "branch": "feat/tide", "base": "main"}, "lastState": working}),
    );
    let held = "session ee000005 runs in this worktree; stop it first";
    let preview = live.json(
        &[
            "worktrees",
            "preview",
            "lantern-cove",
            path,
            "--action",
            "trash",
            "--json",
        ],
        &[],
    );
    let data = &preview["data"];
    assert_eq!(
        data["holders"],
        serde_json::json!(["ee000005"]),
        "{preview}"
    );
    assert_eq!(data["reasons"], serde_json::json!([held]));
    assert_eq!(
        (&data["allowed"], &data["forceable"]),
        (&false.into(), &false.into())
    );
    let token = data["token"].as_str().unwrap();
    for force in [&[][..], &["--force"]] {
        let args = [
            &[
                "worktrees",
                "apply",
                "lantern-cove",
                path,
                "--action",
                "trash",
                "--token",
                token,
                "--json",
            ][..],
            force,
        ]
        .concat();
        let (status, out, _) = live.run(&args, "", &[]);
        assert_eq!(status, Some(2), "{args:?}: {out}");
        let refused: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(refused["error"]["message"], held);
    }
    assert!(std::path::Path::new(path).join("README.md").exists());
    assert!(!live.home.join(".mesa/default/recycle").exists());
}
