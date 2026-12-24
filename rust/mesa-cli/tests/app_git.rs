//! The app cases of `mesa git` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use std::path::PathBuf;

use common::{Live, case, message};
use serde_json::Value;

#[test]
fn git_blame_help() {
    case("git-blame-help", &["git", "blame", "--help"], 0);
}

#[test]
fn git_branch_checkout_help() {
    case(
        "git-branch-checkout-help",
        &["git", "branch", "checkout", "--help"],
        0,
    );
}

#[test]
fn git_branch_checkout_json() {
    case(
        "git-branch-checkout-json",
        &["git", "branch", "checkout", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn git_branch_checkout_main_json() {
    case(
        "git-branch-checkout-main-json",
        &[
            "git",
            "branch",
            "checkout",
            "lantern-cove",
            "main",
            "--json",
        ],
        0,
    );
}

#[test]
fn git_branch_create_bad_base_json() {
    case(
        "git-branch-create-bad-base-json",
        &[
            "git",
            "branch",
            "create",
            "lantern-cove",
            "x",
            "--base",
            "nope",
            "--json",
        ],
        2,
    );
}

#[test]
fn git_branch_create_bad_name_json() {
    case(
        "git-branch-create-bad-name-json",
        &[
            "git",
            "branch",
            "create",
            "lantern-cove",
            "bad..name",
            "--json",
        ],
        2,
    );
}

#[test]
fn git_branch_create_help() {
    case(
        "git-branch-create-help",
        &["git", "branch", "create", "--help"],
        0,
    );
}

#[test]
fn git_branch_create_json() {
    case(
        "git-branch-create-json",
        &["git", "branch", "create", "lantern-cove", "x", "--json"],
        0,
    );
}

#[test]
fn git_branch_create_text() {
    case(
        "git-branch-create-text",
        &["git", "branch", "create", "lantern-cove", "feature/readme"],
        0,
    );
}

#[test]
fn git_branch_delete_help() {
    case(
        "git-branch-delete-help",
        &["git", "branch", "delete", "--help"],
        0,
    );
}

#[test]
fn git_branch_delete_json() {
    case(
        "git-branch-delete-json",
        &["git", "branch", "delete", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn git_branch_delete_text() {
    case(
        "git-branch-delete-text",
        &["git", "branch", "delete", "lantern-cove", "x"],
        2,
    );
}

#[test]
fn git_branches_help() {
    case("git-branches-help", &["git", "branches", "--help"], 0);
}

#[test]
fn git_branches_json() {
    case(
        "git-branches-json",
        &["git", "branches", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn git_branches_text() {
    case("git-branches-text", &["git", "branches", "lantern-cove"], 0);
}

#[test]
fn git_checkout_help() {
    case("git-checkout-help", &["git", "checkout", "--help"], 0);
}

#[test]
fn git_cherry_pick_help() {
    case("git-cherry-pick-help", &["git", "cherry-pick", "--help"], 0);
}

#[test]
fn git_commit_blank_json() {
    case(
        "git-commit-blank-json",
        &["git", "commit", "lantern-cove", "--message", "  ", "--json"],
        2,
    );
}

#[test]
fn git_commit_help() {
    case("git-commit-help", &["git", "commit", "--help"], 0);
}

#[test]
fn git_commit_json() {
    case(
        "git-commit-json",
        &["git", "commit", "lantern-cove", "--message", "x", "--json"],
        2,
    );
}

#[test]
fn git_commit_text() {
    case(
        "git-commit-text",
        &["git", "commit", "lantern-cove", "--message", "x"],
        2,
    );
}

#[test]
fn git_compare_help() {
    case("git-compare-help", &["git", "compare", "--help"], 0);
}

#[test]
fn git_compare_json() {
    case(
        "git-compare-json",
        &["git", "compare", "lantern-cove", "x", "x", "--json"],
        2,
    );
}

#[test]
fn git_compare_same_json() {
    case(
        "git-compare-same-json",
        &["git", "compare", "lantern-cove", "main", "main", "--json"],
        0,
    );
}

#[test]
fn git_diff_help() {
    case("git-diff-help", &["git", "diff", "--help"], 0);
}

#[test]
fn git_diff_json() {
    case(
        "git-diff-json",
        &["git", "diff", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn git_discard_both_json() {
    case(
        "git-discard-both-json",
        &[
            "git",
            "discard",
            "lantern-cove",
            "README.md",
            "--all",
            "--json",
        ],
        2,
    );
}

#[test]
fn git_discard_help() {
    case("git-discard-help", &["git", "discard", "--help"], 0);
}

#[test]
fn git_discard_json() {
    case(
        "git-discard-json",
        &["git", "discard", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn git_fix_help() {
    case("git-fix-help", &["git", "fix", "--help"], 0);
}

#[test]
fn git_fix_json() {
    case("git-fix-json", &["git", "fix", "lantern-cove", "--json"], 0);
}

#[test]
fn git_graph_branch_json() {
    case(
        "git-graph-branch-json",
        &["git", "graph", "lantern-cove", "--branch", "main", "--json"],
        0,
    );
}

#[test]
fn git_graph_help() {
    case("git-graph-help", &["git", "graph", "--help"], 0);
}

#[test]
fn git_graph_json() {
    case(
        "git-graph-json",
        &["git", "graph", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn git_insight_help() {
    case("git-insight-help", &["git", "insight", "--help"], 0);
}

#[test]
fn git_insight_json() {
    case(
        "git-insight-json",
        &["git", "insight", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn git_insight_unknown_json() {
    case(
        "git-insight-unknown-json",
        &["git", "insight", "nope", "--json"],
        3,
    );
}

#[test]
fn git_log_help() {
    case("git-log-help", &["git", "log", "--help"], 0);
}

#[test]
fn git_message_help() {
    case("git-message-help", &["git", "message", "--help"], 0);
}

#[test]
fn git_message_json() {
    case(
        "git-message-json",
        &["git", "message", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn git_message_nothing_json() {
    case(
        "git-message-nothing-json",
        &["git", "message", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn git_message_nothing_text() {
    case(
        "git-message-nothing-text",
        &["git", "message", "lantern-cove"],
        2,
    );
}

#[test]
fn git_pr_text_help() {
    case("git-pr-text-help", &["git", "pr-text", "--help"], 0);
}

#[test]
fn git_pr_text_json() {
    case(
        "git-pr-text-json",
        &["git", "pr-text", "lantern-cove", "--json"],
        7,
    );
}

#[test]
fn git_pull_help() {
    case("git-pull-help", &["git", "pull", "--help"], 0);
}

#[test]
fn git_pull_json() {
    case(
        "git-pull-json",
        &["git", "pull", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn git_pull_text() {
    case("git-pull-text", &["git", "pull", "lantern-cove"], 2);
}

#[test]
fn git_push_checkout_missing_json() {
    case(
        "git-push-checkout-missing-json",
        &[
            "git",
            "push",
            "lantern-cove",
            "--checkout",
            "/nowhere",
            "--json",
        ],
        3,
    );
}

#[test]
fn git_push_help() {
    case("git-push-help", &["git", "push", "--help"], 0);
}

#[test]
fn git_push_json() {
    case(
        "git-push-json",
        &["git", "push", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn git_push_text() {
    case("git-push-text", &["git", "push", "lantern-cove"], 2);
}

#[test]
fn git_resolve_help() {
    case("git-resolve-help", &["git", "resolve", "--help"], 0);
}

#[test]
fn git_resolve_json() {
    case(
        "git-resolve-json",
        &["git", "resolve", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn git_resolve_none_json() {
    case(
        "git-resolve-none-json",
        &["git", "resolve", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn git_revert_help() {
    case("git-revert-help", &["git", "revert", "--help"], 0);
}

#[test]
fn git_stage_bad_path_json() {
    case(
        "git-stage-bad-path-json",
        &["git", "stage", "lantern-cove", "../x", "--json"],
        2,
    );
}

#[test]
fn git_stage_expect_json() {
    case(
        "git-stage-expect-json",
        &[
            "git",
            "stage",
            "lantern-cove",
            "README.md",
            "--expect=-1,1 +1,1",
            "--json",
        ],
        2,
    );
}

#[test]
fn git_stage_help() {
    case("git-stage-help", &["git", "stage", "--help"], 0);
}

#[test]
fn git_stage_json() {
    case(
        "git-stage-json",
        &["git", "stage", "lantern-cove", "README.md", "--json"],
        0,
    );
}

#[test]
fn git_stage_text() {
    case(
        "git-stage-text",
        &["git", "stage", "lantern-cove", "README.md"],
        0,
    );
}

#[test]
fn git_stash_apply_help() {
    case(
        "git-stash-apply-help",
        &["git", "stash", "apply", "--help"],
        0,
    );
}

#[test]
fn git_stash_apply_json() {
    case(
        "git-stash-apply-json",
        &["git", "stash", "apply", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn git_stash_create_help() {
    case(
        "git-stash-create-help",
        &["git", "stash", "create", "--help"],
        0,
    );
}

#[test]
fn git_stash_create_json() {
    case(
        "git-stash-create-json",
        &["git", "stash", "create", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn git_stash_create_text() {
    case(
        "git-stash-create-text",
        &["git", "stash", "create", "lantern-cove", "--message", "wip"],
        0,
    );
}

#[test]
fn git_stash_drop_help() {
    case(
        "git-stash-drop-help",
        &["git", "stash", "drop", "--help"],
        0,
    );
}

#[test]
fn git_stash_drop_json() {
    case(
        "git-stash-drop-json",
        &["git", "stash", "drop", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn git_stash_pop_help() {
    case("git-stash-pop-help", &["git", "stash", "pop", "--help"], 0);
}

#[test]
fn git_stash_pop_json() {
    case(
        "git-stash-pop-json",
        &["git", "stash", "pop", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn git_stash_pop_text() {
    case(
        "git-stash-pop-text",
        &["git", "stash", "pop", "lantern-cove", "stash@{x}"],
        2,
    );
}

#[test]
fn git_stashes_help() {
    case("git-stashes-help", &["git", "stashes", "--help"], 0);
}

#[test]
fn git_stashes_json() {
    case(
        "git-stashes-json",
        &["git", "stashes", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn git_stashes_text() {
    case("git-stashes-text", &["git", "stashes", "lantern-cove"], 0);
}

#[test]
fn git_status_help() {
    case("git-status-help", &["git", "status", "--help"], 0);
}

#[test]
fn git_status_json() {
    case(
        "git-status-json",
        &["git", "status", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn git_status_no_profile_text() {
    case(
        "git-status-no-profile-text",
        &["--profile", "work", "git", "status", "lantern-cove"],
        3,
    );
}

#[test]
fn git_status_text() {
    case("git-status-text", &["git", "status", "lantern-cove"], 0);
}

#[test]
fn git_status_unknown_json() {
    case(
        "git-status-unknown-json",
        &["git", "status", "nope", "--json"],
        3,
    );
}

#[test]
fn git_tracking_help() {
    case("git-tracking-help", &["git", "tracking", "--help"], 0);
}

#[test]
fn git_tracking_json() {
    case(
        "git-tracking-json",
        &["git", "tracking", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn git_unstage_help() {
    case("git-unstage-help", &["git", "unstage", "--help"], 0);
}

#[test]
fn git_unstage_json() {
    case(
        "git-unstage-json",
        &["git", "unstage", "lantern-cove", "README.md", "--json"],
        0,
    );
}

#[test]
fn git_unstage_text() {
    case(
        "git-unstage-text",
        &["git", "unstage", "lantern-cove", "README.md"],
        0,
    );
}

/// lantern-cove with an author of its own, and a way to write and commit in it.
struct Cove {
    live: Live,
    root: PathBuf,
}

impl Cove {
    fn new() -> Cove {
        let live = Live::new();
        let root = live.home.join("code/lantern-cove");
        live.git(&root, &["config", "user.name", "Ada"]);
        live.git(&root, &["config", "user.email", "ada@lantern.example"]);
        Cove { live, root }
    }

    fn put(&self, path: &str, text: &str) {
        let at = self.root.join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }

    fn commit(&self, message: &str) {
        self.live.git(&self.root, &["add", "-A"]);
        self.live.git(&self.root, &["commit", "-qm", message]);
    }

    /// `mesa git <action> lantern-cove <rest> --json`, a refusal too.
    fn git(&self, action: &str, rest: &[&str]) -> Value {
        let args = [&["git", action, "lantern-cove"], rest, &["--json"]].concat();
        self.live.said(&args, "", &[])
    }
}

fn subjects(said: &Value) -> Vec<&str> {
    let commits = said["data"]["commits"].as_array();
    let commits = commits.unwrap_or_else(|| panic!("{said}"));
    commits
        .iter()
        .filter_map(|c| c["subject"].as_str())
        .collect()
}

#[test]
fn a_files_history_follows_its_rename_and_blame_names_each_lines_commit() {
    let cove = Cove::new();
    cove.put("src/tides.ts", "high\nlow\nslack\n");
    cove.commit("Add the tides");
    cove.live
        .git(&cove.root, &["mv", "src/tides.ts", "src/tide table.ts"]);
    cove.commit("Rename the tides");
    cove.put("src/tide table.ts", "high\nlow\nslack\nneap\n");
    cove.commit("Add the neap tide");
    cove.put("src/tide table.ts", "high\nlow\nslack\nneap\nspring\n");

    let log = cove.git("log", &["--path", "src/tide table.ts"]);
    let newest_first = ["Add the neap tide", "Rename the tides", "Add the tides"];
    assert_eq!(subjects(&log), newest_first);
    assert_eq!(log["data"]["commits"][2]["path"], "src/tides.ts");

    let blame = cove.git("blame", &["src/tide table.ts"]);
    let ranges = blame["data"]["ranges"].as_array().unwrap();
    let said: Vec<_> = ranges
        .iter()
        .map(|r| (r["line"].as_u64(), r["commit"]["subject"].as_str()))
        .collect();
    let by_line = [
        (Some(1), Some("Add the tides")),
        (Some(4), Some("Add the neap tide")),
        (Some(5), None),
    ];
    assert_eq!(said, by_line);
    let one = cove.git("blame", &["src/tide table.ts", "--line", "4"]);
    assert_eq!(one["data"]["ranges"][0]["commit"]["author"], "Ada");
    // What a diff of the commit starts from: the one before it.
    let before = &log["data"]["commits"][1]["oid"];
    assert_eq!(ranges[1]["commit"]["parents"], serde_json::json!([before]));
    // A file no commit has is told apart, as the app shows nothing for it.
    cove.put("new.ts", "calm\n");
    cove.live.git(&cove.root, &["add", "new.ts"]);
    let new = cove.git("blame", &["new.ts"]);
    assert!(message(&new).starts_with("cannot blame new.ts"), "{new}");
    assert_eq!(new["error"]["code"], "not_found");
    let past = cove.git("blame", &["src/tide table.ts", "--line", "99"]);
    assert_eq!(past["error"]["code"], "usage");
}

#[test]
fn a_search_finds_commits_by_message_author_or_path_and_runs_nothing() {
    let cove = Cove::new();
    cove.put("harbour/[lamp].ts", "lit\n");
    cove.commit("Light it");
    cove.put("notes.md", "calm\n");
    cove.commit("A LAMP note");
    let found = cove.git("log", &["--search", "lamp"]);
    let mut both = subjects(&found);
    both.sort_unstable();
    assert_eq!(both, ["A LAMP note", "Light it"]);
    assert_eq!(
        subjects(&cove.git("log", &["--search", "[lamp]"])),
        ["Light it"]
    );
    assert_eq!(subjects(&cove.git("log", &["--search", "ada"])).len(), 2);
    let shell = cove.git("log", &["--search=--output=x $(touch y)"]);
    assert!(subjects(&shell).is_empty());
    assert!(!cove.root.join("x").exists() && !cove.root.join("y").exists());
}

#[test]
fn the_graph_gives_a_hundred_commits_at_a_time() {
    let cove = Cove::new();
    for n in 0..100 {
        let subject = format!("Wave {n}");
        cove.live.git(
            &cove.root,
            &["commit", "-q", "--allow-empty", "-m", &subject],
        );
    }
    let first = cove.git("graph", &[]);
    assert_eq!(first["data"]["commits"], 100);
    assert_eq!(first["data"]["more"], true);
    let rest = cove.git("graph", &["--skip", "100"]);
    assert_eq!(rest["data"]["more"], false);
    assert_eq!(rest["data"]["rows"][0]["commit"]["subject"], "init");
}

#[test]
fn a_commit_is_reverted_picked_and_checked_out_on_a_clean_checkout_alone() {
    let cove = Cove::new();
    cove.put("a.txt", "one\n");
    cove.commit("Add one");
    cove.put("a.txt", "one\ntwo\n");
    cove.commit("Add two");

    cove.put("a.txt", "mine\n");
    for action in ["revert", "cherry-pick", "checkout"] {
        let dirty = cove.git(action, &["HEAD"]);
        assert!(
            message(&dirty).contains("has uncommitted changes"),
            "{dirty}"
        );
    }
    cove.live
        .git(&cove.root, &["checkout", "-q", "--", "a.txt"]);

    let reverted = cove.git("revert", &["HEAD"]);
    assert_eq!(reverted["data"]["conflicts"], false, "{reverted}");
    let read = || std::fs::read_to_string(cove.root.join("a.txt")).unwrap();
    assert_eq!(read(), "one\n");
    let picked = cove.git("cherry-pick", &["HEAD~1"]);
    assert_eq!(picked["data"]["conflicts"], false, "{picked}");
    assert_eq!(read(), "one\ntwo\n");
    // The branch has it already: nothing is left half done.
    let again = cove.git("cherry-pick", &["HEAD"]);
    assert!(message(&again).contains("changes nothing here"), "{again}");
    assert!(cove.git("status", &[])["data"]["operation"].is_null());

    let detached = cove.git("checkout", &["HEAD~1"]);
    assert_eq!(detached["data"]["head"], detached["data"]["commit"]);
    assert!(cove.git("status", &[])["data"]["branch"].is_null());
}

#[test]
fn a_revert_that_conflicts_is_left_for_the_conflict_banner() {
    let cove = Cove::new();
    cove.put("a.txt", "one\n");
    cove.commit("Add one");
    cove.put("a.txt", "two\n");
    cove.commit("Say two");
    cove.put("a.txt", "three\n");
    cove.commit("Say three");
    let stopped = cove.git("revert", &["HEAD~1"]);
    assert_eq!(stopped["data"]["conflicts"], true, "{stopped}");
    assert_eq!(cove.git("status", &[])["data"]["operation"], "revert");
    // Its lines against our side, in one column of signs like any other file's.
    let shown = cove.git("diff", &[]);
    let patch = shown["data"]["patch"].as_str().unwrap();
    assert!(patch.contains("diff --git a/a.txt b/a.txt"), "{patch}");
    assert!(patch.contains("\n+=======\n"), "{patch}");
    let busy = cove.git("cherry-pick", &["HEAD"]);
    assert!(message(&busy).contains("a revert is in progress"), "{busy}");
}

#[test]
fn a_review_sessions_checkout_takes_no_commit_action() {
    let cove = Cove::new();
    let tree = cove.live.home.join("review-tree");
    let path = tree.to_str().unwrap();
    cove.live
        .git(&cove.root, &["worktree", "add", "-q", "--detach", path]);
    cove.live.session(
        "rev1ew00",
        serde_json::json!({
            "review": {"pr": 4, "round": 1, "mode": "post", "head": "0".repeat(40)},
            "worktree": {"path": path, "branch": "review", "base": "main"},
        }),
    );
    for action in ["revert", "cherry-pick", "checkout"] {
        let refused = cove.git(action, &["HEAD", "--checkout", path]);
        assert!(message(&refused).contains("review session"), "{refused}");
    }
    let graph = cove.git("graph", &["--checkout", path]);
    assert_eq!(graph["data"]["reviewed"], true);
    let first = cove.git("compare", &[":root", "HEAD"]);
    assert_eq!(first["data"]["ahead"], 1, "{first}");
}

#[test]
fn a_diff_since_a_base_holds_new_files_and_can_leave_out_white_space() {
    let cove = Cove::new();
    cove.put("a.txt", "one\n");
    cove.commit("Add one");
    cove.put("a.txt", "  one\n");
    cove.put("new.txt", "new\n");
    let patch = |rest: &[&str]| {
        let said = cove.git("diff", rest);
        let patch = said["data"]["patch"].as_str();
        patch.unwrap_or_else(|| panic!("{said}")).to_owned()
    };
    let all = patch(&["--base", "HEAD"]);
    assert!(all.contains("+  one") && all.contains("+new"), "{all}");
    let words = patch(&["--base", "HEAD", "--ignore-whitespace"]);
    assert!(
        !words.contains("+  one") && words.contains("+new"),
        "{words}"
    );
    assert!(!patch(&[]).contains("+new"));
    assert!(patch(&["--untracked"]).contains("+new"));
    cove.put("long.txt", &"a line\n".repeat(20_000));
    assert!(patch(&["--untracked"]).contains("@@ -0,0 +1,20000 @@"));
    assert!(!patch(&["new.txt", "--untracked"]).contains("one"));
}

#[test]
fn an_image_is_read_as_a_commit_or_the_index_has_it() {
    let cove = Cove::new();
    let png = |text: &str| format!("<svg xmlns=\"http://www.w3.org/2000/svg\">{text}</svg>");
    cove.put("logo.svg", &png("a"));
    cove.commit("Add a logo");
    cove.put("logo.svg", &png("bb"));
    cove.live.git(&cove.root, &["add", "logo.svg"]);
    cove.put("logo.svg", &png("ccc"));
    let size = |rev: &[&str]| {
        let args = [
            &["files", "show", "lantern-cove", "logo.svg", "--json"],
            rev,
        ]
        .concat();
        let shown = cove.live.said(&args, "", &[]);
        assert_eq!(shown["data"]["kind"], "image", "{shown}");
        shown["data"]["size"].as_u64().unwrap()
    };
    let (now, staged, then) = (
        size(&[]),
        size(&["--rev", ":index"]),
        size(&["--rev", "HEAD"]),
    );
    assert_eq!((now - then, staged - then), (2, 1));
}

#[test]
fn a_files_history_and_a_detached_commit_are_read_to_the_end() {
    let cove = Cove::new();
    // More than a page of the file's own, with others between them.
    for at in 0..104 {
        cove.put("a.txt", &format!("{at}\n"));
        cove.commit(&format!("Say {at}"));
        if at % 20 == 0 {
            cove.put("b.txt", &format!("{at}\n"));
            cove.commit(&format!("Other {at}"));
        }
    }
    let first = cove.git("log", &["--path", "a.txt"]);
    assert_eq!(first["data"]["more"], true);
    let next = cove.git("log", &["--path", "a.txt", "--skip", "100"]);
    let subjects: Vec<&str> = next["data"]["commits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["subject"].as_str().unwrap())
        .collect();
    assert_eq!(subjects, ["Say 3", "Say 2", "Say 1", "Say 0"]);

    cove.git("checkout", &["HEAD~1"]);
    let reverted = cove.git("revert", &["HEAD"]);
    let head = reverted["data"]["head"].as_str().unwrap();
    for read in [
        cove.git("graph", &[]),
        cove.git("log", &["--search", "Revert"]),
    ] {
        assert!(
            read.to_string().contains(&format!("\"oid\":\"{head}\"")),
            "{read}"
        );
    }
}
