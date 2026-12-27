//! The app cases of `mesa merge` (tests/cases), each run by tests/common.

use crate::common;

use common::case;

#[test]
fn merge_help() {
    case("merge-help", &["merge", "--help"], 0);
}

#[test]
fn merge_json() {
    case("merge-json", &["merge", "b2c3d4e5", "--json"], 3);
}

#[test]
fn merge_unknown_text() {
    case("merge-unknown-text", &["merge", "b2c3d4e5"], 3);
}

#[test]
fn preview_keeps_parent_and_workers_intact() {
    use serde_json::json;
    use std::{
        fs,
        process::{Command, Stdio},
    };

    let live = common::Live::new();
    let root = live.home.join("code/lantern-cove");
    let a = live.home.join("north");
    let b = live.home.join("south");
    let commit = |dir: &std::path::Path, path: &str, text: &str| {
        fs::write(dir.join(path), text).unwrap();
        live.git(dir, &["add", path]);
        live.git(dir, &["commit", "-qm", path, "--", path]);
    };
    let routes = "one\ntwo\nthree\nfour\nfive\n";
    commit(&root, "routes", routes);
    commit(&root, "api", "v1\nv2\n");
    commit(&root, "client", "v1\n");
    fs::create_dir(root.join("packages")).unwrap();
    live.session(
        "aaaaaaaa",
        json!({"cwd":root.join("packages"),"agent":"terminal","kind":"terminal"}),
    );
    live.session("eeeeeeee", json!({"parent":"aaaaaaaa","pending":{}}));
    let queued = live.said(
        &[
            "merge",
            "preview",
            "aaaaaaaa",
            "lantern-cove",
            "eeeeeeee",
            "--json",
        ],
        "",
        &[],
    );
    assert!(
        common::message(&queued).contains("no agent checkout"),
        "{queued}"
    );
    live.session("ffffffff", json!({"parent":"aaaaaaaa","kind":"run"}));
    let internal = live.said(
        &[
            "merge",
            "preview",
            "aaaaaaaa",
            "lantern-cove",
            "ffffffff",
            "--json",
        ],
        "",
        &[],
    );
    assert!(
        common::message(&internal).contains("no agent checkout"),
        "{internal}"
    );
    for (id, branch, path) in [("bbbbbbbb", "north", &a), ("cccccccc", "south", &b)] {
        live.git(
            &root,
            &["worktree", "add", "-qb", branch, path.to_str().unwrap()],
        );
        live.session(
            id,
            json!({"parent":"aaaaaaaa","worktree":{"path":path,"branch":branch,"base":"main"}}),
        );
    }
    let approve = |line: &str| {
        live.json(
            &["projects", "set", "lantern-cove", "check", line, "--json"],
            &[],
        );
    };
    approve("grep -Fxq \"$(cat client)\" api || { echo 'error incompatible API'; exit 1; }");
    for dir in [&root, &a, &b] {
        fs::write(dir.join("local"), "staged").unwrap();
        live.git(dir, &["add", "local"]);
        fs::write(dir.join("local"), "unstaged").unwrap();
        fs::write(dir.join("notes"), "draft").unwrap();
    }
    let snapshot = || {
        [&root, &a, &b].map(|dir| {
            let git = |args: &[&str]| {
                let out = Command::new("git")
                    .current_dir(dir)
                    .env_clear()
                    .envs(live.env())
                    .args(args)
                    .output()
                    .unwrap();
                assert!(out.status.success());
                out.stdout
            };
            let index = git(&["rev-parse", "--git-path", "index"]);
            [
                git(&["rev-parse", "HEAD"]),
                git(&["--no-optional-locks", "status", "--porcelain"]),
                fs::read(dir.join(std::str::from_utf8(&index).unwrap().trim())).unwrap(),
                fs::read(dir.join("local")).unwrap(),
                fs::read(dir.join("notes")).unwrap(),
                git(&["worktree", "list", "--porcelain"]),
            ]
        })
    };
    let profile = live.home.join(".mesa/default");
    let clean = || {
        assert!(!fs::read_dir(&profile).unwrap().any(|e| {
            e.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("preview-")
        }))
    };
    let args = [
        "merge",
        "preview",
        "aaaaaaaa",
        "lantern-cove",
        "bbbbbbbb",
        "cccccccc",
        "--json",
    ];
    let preview = |extra: &[&str]| {
        let before = snapshot();
        let result = live.said(&[&args[..], extra].concat(), "", &[]);
        assert_eq!(before, snapshot());
        clean();
        result
    };
    commit(&a, "routes", &routes.replace("one", "first"));
    commit(&b, "routes", &routes.replace("five", "last"));
    let read = preview(&["--inspect"]);
    live.session("aaaaaaaa", json!({"cwd":root.join("packages")}));
    assert_eq!(read["ok"], true, "{read}");
    assert!(
        read["data"]["overlaps"]
            .as_array()
            .unwrap()
            .contains(&json!({"path":"routes","workers":["bbbbbbbb","cccccccc"]}))
    );
    let result = preview(&[]);
    assert_eq!(result["data"]["clean"], true, "{result}");
    assert!(result["data"]["check"].is_null());
    assert_eq!(result["data"]["heads"], read["data"]["heads"]);
    for head in result["data"]["heads"].as_array().unwrap() {
        assert!(
            head["skipped"]
                .as_array()
                .unwrap()
                .contains(&json!("notes"))
        );
    }
    live.git(&b, &["switch", "-qc", "other"]);
    let switched = preview(&[
        "--check",
        "--expect",
        result["data"]["revisions"].as_str().unwrap(),
    ]);
    assert_eq!(switched["data"]["stale"], true);
    assert!(switched["data"]["check"].is_null());
    live.git(&b, &["switch", "-q", "south"]);
    commit(&b, "routes", &routes.replace("one", "start"));
    let conflict = preview(&["--check"]);
    assert_eq!(
        conflict["data"]["conflict"],
        json!({"worker":"cccccccc","against":["main","north"],"paths":["routes"]})
    );
    assert!(conflict["data"]["check"].is_null());
    commit(&a, "routes", routes);
    commit(&b, "routes", routes);
    commit(&a, "api", "v1\n");
    commit(&b, "client", "v2\n");
    for worker in ["bbbbbbbb", "cccccccc"] {
        let single = live.json(
            &[
                "merge",
                "preview",
                "aaaaaaaa",
                "lantern-cove",
                worker,
                "--check",
                "--json",
            ],
            &[],
        );
        assert_eq!(single["data"]["check"]["ok"], true);
    }
    let failed = preview(&["--check"]);
    let check = &failed["data"]["check"];
    assert_eq!(check["ok"], false, "{failed}");
    assert!(
        fs::read_to_string(check["log"].as_str().unwrap())
            .unwrap()
            .contains("incompatible API")
    );
    commit(&a, "api", "v1\nv2\n");
    let stale = preview(&[
        "--check",
        "--expect",
        failed["data"]["revisions"].as_str().unwrap(),
    ]);
    assert_eq!(stale["data"]["stale"], true);
    assert!(stale["data"]["check"].is_null());
    fs::write(
        root.join("mesa.yaml"),
        "name: lantern-cove\ncheck: touch unapproved\n",
    )
    .unwrap();
    assert_eq!(preview(&["--check"])["error"]["code"], "needs_approval");

    approve("echo starting; echo 'error compile failed'; kill -TERM $$");
    let terminated = preview(&["--check"]);
    assert_eq!(
        terminated["data"]["check"]["errors"],
        json!(["starting", "error compile failed"]),
        "{terminated}"
    );

    approve("(sleep 0.2; echo before-stop; touch \"$HOME/checking\"; sleep 60) &");
    let before = snapshot();
    let child = live
        .command(&[&args[..], &["--check", "--id", "slow"]].concat())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    common::until("combined check", || live.home.join("checking").exists());
    let duplicate = live.said(&[&args[..], &["--id", "slow"]].concat(), "", &[]);
    assert!(common::message(&duplicate).contains("already runs"));
    let question = profile.join("asks/preview-slow");
    fs::write(&question, "").unwrap();
    let cancel = live.json(&[&args[..], &["--cancel", "slow"]].concat(), &[]);
    assert_eq!(cancel["data"]["cancelled"], true);
    assert!(question.is_file());
    let out = child.wait_with_output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("Preview cancelled"));
    assert!(fs::read_dir(profile.join("checks")).unwrap().any(|file| {
        fs::read_to_string(file.unwrap().path())
            .unwrap()
            .contains("before-stop")
    }));
    assert_eq!(before, snapshot());
    clean();

    approve("mv \"$PWD\" \"$HOME/moved\" && mkdir \"$PWD\" && touch \"$PWD/keep\"");
    let error = live.said(&[&args[..], &["--check"]].concat(), "", &[]);
    let replacement = fs::read_dir(profile)
        .unwrap()
        .map(|p| p.unwrap().path())
        .find(|p| p.join("keep").exists())
        .unwrap();
    assert!(replacement.join("keep").exists());
    assert!(
        common::message(&error).contains(live.home.join("moved").to_str().unwrap()),
        "{error}"
    );
    assert_eq!(before, snapshot());

    live.session("dddddddd", json!({"startedAt":"2099-01-01T00:00:00.000Z","worktree":{"path":a,"branch":"north","base":"main"}}));
    let taken = live.said(&args, "", &[]);
    assert!(
        common::message(&taken).contains("dddddddd took over"),
        "{taken}"
    );
    assert_eq!(before, snapshot());
}
