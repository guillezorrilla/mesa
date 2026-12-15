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

/// A linked worktree of lantern-cove on `branch` with one commit, every file and the commit dated
/// `days` back; its path. Merged into main when `merged`.
fn worktree(live: &Live, branch: &str, days: u64, merged: bool) -> String {
    let made = live.json(
        &["worktrees", "create", "lantern-cove", branch, "--json"],
        &[],
    );
    let path = made["data"]["path"].as_str().unwrap().to_owned();
    let dir = std::path::Path::new(&path);
    std::fs::write(dir.join("tide.txt"), branch).unwrap();
    live.git(dir, &["add", "."]);
    let then = std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86_400);
    let at = then
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let done = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["commit", "-qm", branch])
        .current_dir(dir)
        .envs(["GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"].map(|k| (k, format!("@{at} +0000"))))
        .status()
        .unwrap();
    assert!(done.success());
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        if entry.file_type().unwrap().is_file() && entry.file_name() != ".git" {
            let file = std::fs::File::options().append(true).open(entry.path());
            file.unwrap().set_modified(then).unwrap();
        }
    }
    if merged {
        let root = live.home.join("code/lantern-cove");
        live.git(&root, &["merge", "-q", "--no-edit", branch]);
    }
    path
}

fn branches(rows: &serde_json::Value) -> Vec<&str> {
    let rows = rows.as_array().unwrap();
    rows.iter().map(|r| r["branch"].as_str().unwrap()).collect()
}

const STALE: [&str; 4] = ["worktrees", "stale", "lantern-cove", "--json"];
const PREVIEW: [&str; 7] = [
    "worktrees",
    "preview",
    "lantern-cove",
    "--action",
    "remove",
    "--stale",
    "--json",
];

fn apply(live: &Live, token: &serde_json::Value) -> serde_json::Value {
    let token = format!("--token={}", token.as_str().unwrap());
    let args = [
        "worktrees",
        "apply",
        "lantern-cove",
        "--action=remove",
        "--stale",
        &token,
        "--json",
    ];
    live.json(&args, &[])["data"].clone()
}

/// `worktrees stale` lists the merged, clean, idle and unpinned worktree only.
#[test]
fn worktrees_stale_lists_only_the_finished_ones() {
    let live = Live::new();
    let merged = worktree(&live, "feat/merged", 9, true);
    worktree(&live, "feat/unmerged", 9, false);
    worktree(&live, "feat/recent", 2, true);
    let dirty = worktree(&live, "feat/dirty", 9, true);
    std::fs::write(format!("{dirty}/note.txt"), "x").unwrap();
    let held = worktree(&live, "feat/held", 9, true);
    live.session(
        "ee000006",
        serde_json::json!({"worktree": {"path": held, "branch": "feat/held"}}),
    );
    let pinned = worktree(&live, "feat/pinned", 9, true);
    let pin = |verb| live.json(&["worktrees", verb, "lantern-cove", &pinned, "--json"], &[]);
    pin("pin");

    let data = live.json(&STALE, &[])["data"].clone();
    assert_eq!(branches(&data["rows"]), ["feat/merged"], "{data}");
    let row = &data["rows"][0];
    assert_eq!(row["path"], merged.as_str());
    assert_eq!(row["reason"], "merged");
    assert!(row["lastActivity"].is_string());
    assert!(row["sizeBytes"].as_f64().unwrap() > 0.0);
    assert_eq!(data["totalBytes"], row["sizeBytes"]);
    assert_eq!(data["unknown"], 0);

    let listed = live.json(&["worktrees", "list", "lantern-cove", "--json"], &[]);
    let of = |path: &str| {
        let rows = listed["data"].as_array().unwrap();
        rows.iter().find(|r| r["path"] == path).unwrap()["pinned"].clone()
    };
    assert_eq!((of(&pinned), of(&merged)), (true.into(), ().into()));
    pin("unpin");
    let args = [&STALE[..], &["--idle", "1"]].concat();
    let data = live.json(&args, &[])["data"].clone();
    let mut found = branches(&data["rows"]);
    found.sort_unstable();
    assert_eq!(found, ["feat/merged", "feat/pinned", "feat/recent"]);
}

/// A squash merge is finished by its pull request, when that took every commit; a gh that does
/// not answer leaves the worktree out and counts it.
#[test]
fn worktrees_stale_reads_squash_merges_from_gh() {
    let live = Live::new();
    let root = live.home.join("code/lantern-cove");
    live.git(
        &root,
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/lantern-cove.git",
        ],
    );
    let squashed = worktree(&live, "feat/squashed", 9, false);
    worktree(&live, "feat/more-since", 9, false);
    let data = live.json(&STALE, &[])["data"].clone();
    assert_eq!(
        (branches(&data["rows"]).len(), &data["unknown"]),
        (0, &2.into())
    );

    let head = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(&squashed)
        .output()
        .unwrap();
    let head = String::from_utf8(head.stdout).unwrap();
    let pr = |branch: &str, tip: &str| {
        serde_json::json!({
            "number": 7, "title": "Tides", "url": "https://github.com/acme/lantern-cove/pull/7",
            "state": "MERGED", "isDraft": false, "headRefName": branch, "headRefOid": tip,
            "isCrossRepository": false, "updatedAt": "2026-01-01T00:00:00Z",
            "mergedAt": "2026-01-01T00:00:00Z", "closedAt": "2026-01-01T00:00:00Z",
        })
    };
    let prs = serde_json::json!([
        pr("feat/squashed", head.trim()),
        pr(
            "feat/more-since",
            "0000000000000000000000000000000000000001"
        ),
    ]);
    live.tool("gh", &format!("echo '{prs}'\n"));
    let data = live.json(&STALE, &[])["data"].clone();
    assert_eq!(branches(&data["rows"]), ["feat/squashed"], "{data}");
    assert_eq!(data["rows"][0]["reason"], "pr-merged");
    assert_eq!(data["unknown"], 0);

    // -d would keep it: the branch is merged by the pull request only.
    let preview = live.json(&PREVIEW, &[])["data"].clone();
    let done = apply(&live, &preview["token"]);
    assert_eq!(branches(&done["rows"]), ["feat/squashed"], "{done}");
    assert!(done["rows"][0]["branchKept"].is_null());
}

/// One token removes every finished worktree with its branch, ignored files too, and stops at the
/// first whose facts changed since the preview.
#[test]
fn worktrees_apply_stale_stops_at_the_first_that_changed() {
    let live = Live::new();
    let root = live.home.join("code/lantern-cove");
    std::fs::write(root.join(".git/info/exclude"), "cache/\n").unwrap();
    let paths = ["feat/a", "feat/b", "feat/c"].map(|b| worktree(&live, b, 9, true));
    std::fs::create_dir(format!("{}/cache", paths[0])).unwrap();
    std::fs::write(format!("{}/cache/x", paths[0]), "x").unwrap();
    let preview = live.json(&[&PREVIEW[..], &["--idle", "0"]].concat(), &[])["data"].clone();
    assert_eq!(branches(&preview["rows"]), ["feat/a", "feat/b", "feat/c"]);
    std::fs::write(format!("{}/new.txt", paths[1]), "x").unwrap();

    let done = apply(&live, &preview["token"]);
    assert_eq!(branches(&done["rows"]), ["feat/a"], "{done}");
    assert_eq!(done["freedBytes"], done["rows"][0]["sizeBytes"]);
    assert_eq!(done["failed"]["path"], paths[1].as_str());
    assert_eq!(done["failed"]["message"], "1 file changed since the scan");
    assert_eq!(done["left"], serde_json::json!([paths[2]]));
    let there = paths.each_ref().map(|p| std::path::Path::new(p).exists());
    assert_eq!(there, [false, true, true]);
    let left = std::process::Command::new("git")
        .args(["branch", "--format=%(refname:short)"])
        .current_dir(&root)
        .output()
        .unwrap();
    let left = String::from_utf8(left.stdout).unwrap();
    assert_eq!(
        left.split_whitespace().collect::<Vec<_>>(),
        ["feat/b", "feat/c", "main"]
    );
    let progress = live.json(&["worktrees", "progress", "lantern-cove", "--json"], &[]);
    assert_eq!(
        progress["data"],
        serde_json::json!({"scan": null, "remove": null})
    );

    // The rest in a new run; the changed one is left out, with why.
    let only = [&PREVIEW[..], &["--only", &paths[1], "--only", &paths[2]]].concat();
    let preview = live.json(&only, &[])["data"].clone();
    assert_eq!(branches(&preview["rows"]), ["feat/c"]);
    assert_eq!(
        preview["leftOut"],
        serde_json::json!([{"path": paths[1], "reason": "1 file changed since the scan"}])
    );
    live.session(
        "ee000007",
        serde_json::json!({"worktree": {"path": paths[2], "branch": "feat/c"}}),
    );
    let done = apply(&live, &preview["token"]);
    assert_eq!(branches(&done["rows"]).len(), 0);
    let message = done["failed"]["message"].as_str().unwrap();
    assert!(message.contains("ee000007"), "{message}");
}

/// An ignored file edited after the preview keeps its worktree: git's status never shows it.
#[test]
fn worktrees_apply_stale_keeps_one_used_since_the_preview() {
    let live = Live::new();
    let root = live.home.join("code/lantern-cove");
    std::fs::write(root.join(".git/info/exclude"), ".env\n").unwrap();
    let path = worktree(&live, "feat/a", 9, true);
    std::fs::write(format!("{path}/.env"), "A=1").unwrap();
    let preview = live.json(&[&PREVIEW[..], &["--idle", "0"]].concat(), &[])["data"].clone();
    assert_eq!(branches(&preview["rows"]), ["feat/a"], "{preview}");
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(format!("{path}/.env"), "A=2").unwrap();

    let done = apply(&live, &preview["token"]);
    assert_eq!(done["failed"]["message"], "it was active since the scan");
    assert!(std::path::Path::new(&path).exists());
}

/// A commit that lands after the scan found the worktree merged, and before its token is made, keeps
/// it: the token would otherwise cover the new commit. `du` runs between the two.
#[test]
fn worktrees_preview_stale_leaves_out_one_committed_to_since_the_scan() {
    let live = Live::new();
    let path = worktree(&live, "feat/a", 9, true);
    live.tool(
        "du",
        "git -C \"$2\" commit -q --allow-empty -m since && echo \"12 $2\"\n",
    );
    let preview = live.json(&[&PREVIEW[..], &["--idle", "0"]].concat(), &[])["data"].clone();
    assert_eq!(
        preview["leftOut"],
        serde_json::json!([{"path": path, "reason": "it has new commits"}]),
        "{preview}"
    );
    let done = apply(&live, &preview["token"]);
    assert_eq!(branches(&done["rows"]).len(), 0, "{done}");
    assert!(std::path::Path::new(&path).exists());
}

/// `worktrees sweep` removes what is idle for the setting's days, with a receipt and one Inbox
/// notice, at most once an hour; one pinned or opened within a day stays, and so does a project
/// whose mesa.yaml turns it off.
#[test]
fn worktrees_sweep_cleans_once_an_hour_and_says_so() {
    let live = Live::new();
    let sweep = |args: &[&str]| {
        let args = [&["worktrees", "sweep", "--json"], args].concat();
        live.json(&args, &[])["data"].clone()
    };
    let due_again = || live.write(".mesa/default/worktree-sweep.json", "{}");
    let [gone, opened, pinned] =
        ["feat/gone", "feat/opened", "feat/pinned"].map(|branch| worktree(&live, branch, 8, true));
    worktree(&live, "feat/recent", 5, true);
    live.json(
        &["worktrees", "visit", "lantern-cove", &opened, "--json"],
        &[],
    );
    live.json(
        &["worktrees", "pin", "lantern-cove", &pinned, "--json"],
        &[],
    );

    let off = sweep(&[]);
    assert_eq!((&off["swept"], &off["nextAt"]), (&false.into(), &().into()));
    let preview = sweep(&["--preview", "--after", "7"]);
    assert_eq!(
        preview["projects"][0]["project"], "lantern-cove",
        "{preview}"
    );
    assert_eq!(branches(&preview["projects"][0]["rows"]), ["feat/gone"]);
    assert!(std::path::Path::new(&gone).exists());

    let set = |args: &[&str]| live.json(&[args, &["--json"]].concat(), &[]);
    set(&["config", "set", "worktrees.cleanupAfterDays", "7"]);
    let own = [
        "projects",
        "set",
        "lantern-cove",
        "worktrees.cleanupAfterDays",
    ];
    set(&[&own[..], &["0"]].concat());
    let others = sweep(&[]);
    let names = others["projects"].as_array().unwrap();
    assert!(
        names.iter().all(|p| p["project"] != "lantern-cove"),
        "{others}"
    );
    due_again();
    set(&[&own[..], &["--unset"]].concat());

    let done = sweep(&[]);
    assert_eq!(done["swept"], true, "{done}");
    let project = &done["projects"][0];
    assert_eq!(branches(&project["rows"]), ["feat/gone"]);
    assert_eq!(project["failed"], serde_json::json!([]));
    assert!(project["receipt"]["path"].is_string(), "{done}");
    let there = [&gone, &opened, &pinned].map(|p| std::path::Path::new(p).exists());
    assert_eq!(there, [false, true, true]);

    let inbox = live.json(&["notifications", "--json"], &[])["data"].clone();
    let notices: Vec<_> = inbox
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["kind"] == "cleanup")
        .collect();
    assert_eq!(notices.len(), 1, "{inbox}");
    let title = notices[0]["title"].as_str().unwrap();
    assert!(
        title.starts_with("Cleaned 1 worktree in lantern-cove, freed "),
        "{title}"
    );
    assert_eq!(notices[0]["detail"], "feat/gone");
    let receipts =
        live.json(&["receipts", "--kind", "worktree-cleanup", "--json"], &[])["data"].clone();
    assert_eq!(receipts.as_array().unwrap().len(), 1, "{receipts}");

    // The hour is not over, then it is and nothing is left to clean: no second notice.
    worktree(&live, "feat/later", 8, true);
    let early = sweep(&[]);
    assert_eq!(early["swept"], false);
    assert!(early["nextAt"].is_string());
    due_again();
    assert_eq!(branches(&sweep(&[])["projects"][0]["rows"]), ["feat/later"]);
    due_again();
    assert_eq!(branches(&sweep(&[])["projects"][0]["rows"]).len(), 0);
    let inbox = live.json(&["notifications", "--json"], &[])["data"].clone();
    let cleaned = inbox
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["kind"] == "cleanup");
    assert_eq!(cleaned.count(), 2);
}

/// A worktree the sweep cannot remove does not hold the others up, and is left alone for a day.
#[test]
fn worktrees_sweep_goes_past_one_that_fails() {
    let live = Live::new();
    let paths = ["feat/a", "feat/b"].map(|branch| worktree(&live, branch, 8, true));
    let set = |key: &str, value: &str| live.json(&["config", "set", key, value, "--json"], &[]);
    set("worktrees.cleanupAfterDays", "7");
    set(
        "worktrees.teardown",
        r#"["/bin/sh", "-c", "case $PWD in */*a) echo stuck >&2; exit 1;; esac"]"#,
    );
    let sweep = || {
        live.write(".mesa/default/worktree-sweep.json", "{}");
        let done = live.json(&["worktrees", "sweep", "--json"], &[])["data"].clone();
        let projects = done["projects"].as_array().unwrap().clone();
        let found = projects
            .into_iter()
            .find(|p| p["project"] == "lantern-cove");
        found.unwrap()
    };
    let done = sweep();
    assert_eq!(branches(&done["rows"]), ["feat/b"], "{done}");
    assert_eq!(done["failed"][0]["path"], paths[0].as_str(), "{done}");
    assert!(std::path::Path::new(&paths[0]).exists());
    let again = sweep();
    assert_eq!(again["failed"], serde_json::json!([]), "{again}");
    assert!(again["receipt"].is_null());
}
