//! The app cases of `mesa files` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::{Live, case, message};
use serde_json::{Value, json};

#[test]
fn files_create_help() {
    case("files-create-help", &["files", "create", "--help"], 0);
}

#[test]
fn files_create_json() {
    case(
        "files-create-json",
        &["files", "create", "lantern-cove", "README.md", "--json"],
        2,
    );
}

#[test]
fn files_create_missing_parent_json() {
    case(
        "files-create-missing-parent-json",
        &["files", "create", "lantern-cove", "nope/x.md", "--json"],
        3,
    );
}

#[test]
fn files_delete_help() {
    case("files-delete-help", &["files", "delete", "--help"], 0);
}

#[test]
fn files_delete_json() {
    case(
        "files-delete-json",
        &[
            "files",
            "delete",
            "lantern-cove",
            "README.md",
            "--revision",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn files_delete_missing_json() {
    case(
        "files-delete-missing-json",
        &[
            "files",
            "delete",
            "lantern-cove",
            "nope.md",
            "--revision",
            "x",
            "--json",
        ],
        3,
    );
}

#[test]
fn files_editors_help() {
    case("files-editors-help", &["files", "editors", "--help"], 0);
}

#[test]
fn files_link_help() {
    case("files-link-help", &["files", "link", "--help"], 0);
}

#[test]
fn files_link_json() {
    case(
        "files-link-json",
        &["files", "link", "b2c3d4e5", "x", "--json"],
        3,
    );
}

#[test]
fn files_open_help() {
    case("files-open-help", &["files", "open", "--help"], 0);
}

#[test]
fn files_open_line_json() {
    case(
        "files-open-line-json",
        &[
            "files",
            "open",
            "lantern-cove",
            "README.md",
            "--line",
            "0",
            "--json",
        ],
        2,
    );
}

#[test]
fn files_preview_help() {
    case("files-preview-help", &["files", "preview", "--help"], 0);
}

#[test]
fn files_read_help() {
    case("files-read-help", &["files", "read", "--help"], 0);
}

#[test]
fn files_read_json() {
    case(
        "files-read-json",
        &["files", "read", "lantern-cove", "README.md", "--json"],
        0,
    );
}

#[test]
fn files_read_line_json() {
    case(
        "files-read-line-json",
        &[
            "files",
            "read",
            "lantern-cove",
            "README.md",
            "--line",
            "1",
            "--json",
        ],
        0,
    );
}

#[test]
fn files_read_line_past_text() {
    case(
        "files-read-line-past-text",
        &["files", "read", "lantern-cove", "README.md", "--line", "3"],
        2,
    );
}

#[test]
fn files_read_line_zero_json() {
    case(
        "files-read-line-zero-json",
        &[
            "files",
            "read",
            "lantern-cove",
            "README.md",
            "--line",
            "0",
            "--json",
        ],
        2,
    );
}

#[test]
fn files_read_missing_text() {
    case(
        "files-read-missing-text",
        &["files", "read", "lantern-cove", "docs/tides.md"],
        3,
    );
}

#[test]
fn files_read_text() {
    case(
        "files-read-text",
        &["files", "read", "lantern-cove", "README.md"],
        0,
    );
}

#[test]
fn files_read_traversal_json() {
    case(
        "files-read-traversal-json",
        &["files", "read", "lantern-cove", "../x", "--json"],
        2,
    );
}

#[test]
fn files_read_unknown_json() {
    case(
        "files-read-unknown-json",
        &["files", "read", "nope", "README.md", "--json"],
        3,
    );
}

#[test]
fn files_rename_help() {
    case("files-rename-help", &["files", "rename", "--help"], 0);
}

#[test]
fn files_rename_json() {
    case(
        "files-rename-json",
        &[
            "files",
            "rename",
            "lantern-cove",
            "x",
            "README.md",
            "--revision",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn files_search_blank_json() {
    case(
        "files-search-blank-json",
        &["files", "search", "lantern-cove", " ", "--json"],
        2,
    );
}

#[test]
fn files_search_help() {
    case("files-search-help", &["files", "search", "--help"], 0);
}

#[test]
fn files_search_json() {
    case(
        "files-search-json",
        &["files", "search", "lantern-cove", "hello", "--json"],
        0,
    );
}

#[test]
fn files_search_text() {
    case(
        "files-search-text",
        &["files", "search", "lantern-cove", "lantern"],
        0,
    );
}

#[test]
fn files_find_help() {
    case("files-find-help", &["files", "find", "--help"], 0);
}

#[test]
fn files_tree_help() {
    case("files-tree-help", &["files", "tree", "--help"], 0);
}

#[test]
fn files_tree_json() {
    case(
        "files-tree-json",
        &["files", "tree", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn files_tree_no_profile_text() {
    case(
        "files-tree-no-profile-text",
        &["--profile", "work", "files", "tree", "lantern-cove"],
        3,
    );
}

#[test]
fn files_tree_text() {
    case("files-tree-text", &["files", "tree", "lantern-cove"], 0);
}

#[test]
fn files_write_help() {
    case("files-write-help", &["files", "write", "--help"], 0);
}

#[test]
fn files_write_json() {
    case(
        "files-write-json",
        &[
            "files",
            "write",
            "lantern-cove",
            "README.md",
            "--text",
            "x",
            "--revision",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn files_write_revision_text() {
    case(
        "files-write-revision-text",
        &[
            "files",
            "write",
            "lantern-cove",
            "README.md",
            "--text",
            "x",
            "--revision",
            "abc",
        ],
        2,
    );
}

#[test]
fn files_copy_help() {
    case("files-copy-help", &["files", "copy", "--help"], 0);
}

#[test]
fn files_import_help() {
    case("files-import-help", &["files", "import", "--help"], 0);
}

#[test]
fn files_launch_help() {
    case("files-launch-help", &["files", "launch", "--help"], 0);
}

#[test]
fn files_list_help() {
    case("files-list-help", &["files", "list", "--help"], 0);
}

#[test]
fn files_reveal_help() {
    case("files-reveal-help", &["files", "reveal", "--help"], 0);
}

#[test]
fn files_show_help() {
    case("files-show-help", &["files", "show", "--help"], 0);
}

/// A repository with one file of each status, and folders that are only a way to another.
fn tree() -> Live {
    let live = Live::new();
    let root = live.home.join("code/lantern-cove");
    let put = |path: &str, text: &str| {
        let at = root.join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    };
    put(".gitignore", "dist/\n*.log\n");
    for path in [
        "docs/100.md",
        "docs/99.md",
        "docs/9.md",
        "src/tides.ts",
        "src/both.ts",
    ] {
        put(path, "one\n");
    }
    put("reports/2026/may/rain.csv", "a,b\n");
    put("old/gone.md", "bye\n");
    let git = |args: &[&str]| live.git(&root, args);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "start"]);
    git(&["checkout", "-qb", "other"]);
    put("src/both.ts", "theirs\n");
    git(&["commit", "-qam", "theirs"]);
    git(&["checkout", "-q", "-"]);
    put("src/both.ts", "ours\n");
    git(&["commit", "-qam", "ours"]);
    // Not `live.git`, which wants success. With no name of its own git would refuse to merge at all.
    let merge = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=Ada",
            "-c",
            "user.email=ada@lantern.example",
        ])
        .args(["-C", root.to_str().unwrap(), "merge", "other"])
        .env("HOME", &live.home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&merge.stdout);
    assert!(said.contains("CONFLICT"), "{merge:?}");
    put("src/tides.ts", "two\n");
    put("src/added.ts", "new\n");
    git(&["add", "src/added.ts"]);
    put("notes.txt", "mine\n");
    put("dist/deep/out.js", "x\n");
    std::fs::remove_dir_all(root.join("old")).unwrap();
    live
}

fn json(live: &Live, args: &[&str], env: &[(&str, &str)]) -> Value {
    live.said(&[args, &["--json"]].concat(), "", env)
}

/// Each entry of a listing as `<path> <status or changed> <joined>`.
fn rows(entries: &Value) -> Vec<String> {
    let word = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let list = entries.as_array().unwrap();
    list.iter()
        .map(|e| {
            let marks = match e["changed"] == true {
                true => "changed".to_owned(),
                false => word(&e["status"]),
            };
            let row = format!("{} {marks} {}", word(&e["path"]), word(&e["joined"]));
            row.trim_end().to_owned()
        })
        .collect()
}

#[test]
fn a_folder_lists_its_entries_in_natural_order_with_their_git_status() {
    let live = tree();
    let top = json(&live, &["files", "list", "lantern-cove"], &[]);
    assert_eq!(top["data"]["folders"][0]["path"], "");
    let top = rows(&top["data"]["folders"][0]["entries"]);
    for row in [
        "dist ignored",
        "docs",
        "old changed",
        "reports  reports/2026/may",
        "src changed",
        "notes.txt untracked",
    ] {
        assert!(top.contains(&row.to_owned()), "{row} in {top:?}");
    }
    let args = [
        "files",
        "list",
        "lantern-cove",
        "docs",
        "src",
        "old",
        "dist/deep",
        "nope",
    ];
    let some = json(&live, &args, &[]);
    let folders = &some["data"]["folders"];
    assert_eq!(
        rows(&folders[0]["entries"]),
        ["docs/9.md", "docs/99.md", "docs/100.md"]
    );
    assert_eq!(
        rows(&folders[1]["entries"]),
        [
            "src/added.ts added",
            "src/both.ts conflicted",
            "src/tides.ts modified"
        ]
    );
    assert_eq!(folders[1]["entries"][2]["change"]["workingTree"], "M");
    assert_eq!(rows(&folders[2]["entries"]), ["old/gone.md deleted"]);
    assert_eq!(rows(&folders[3]["entries"]), ["dist/deep/out.js ignored"]);
    assert!(folders[4].is_null(), "a folder that is gone is left out");
    let gone = json(&live, &["files", "list", "lantern-cove", "nope"], &[]);
    assert_eq!(gone["error"]["code"], "not_found");
}

#[test]
fn a_folder_that_became_a_file_does_not_stop_the_others() {
    let live = tree();
    let args = ["files", "list", "lantern-cove", "docs", "notes.txt"];
    let listed = json(&live, &args, &[]);
    let folders = listed["data"]["folders"].as_array().unwrap();
    assert_eq!(folders.len(), 1, "{listed}");
    assert_eq!(folders[0]["path"], "docs");
}

#[test]
fn a_filter_finds_files_in_folders_never_opened() {
    let live = tree();
    let args = ["files", "list", "lantern-cove", "--filter", "d9"];
    let found = json(&live, &args, &[]);
    let entry = &found["data"]["entries"][0];
    assert_eq!(
        (&entry["path"], &entry["ranges"]),
        (&json!("docs/9.md"), &json!([[0, 1], [5, 6]]))
    );
    // What git ignores is left out.
    let args = ["files", "list", "lantern-cove", "--filter", "dist"];
    assert_eq!(json(&live, &args, &[])["data"]["entries"], json!([]));
}

#[test]
fn a_file_is_found_by_a_few_letters_with_its_line_and_the_ignored_ones_last() {
    let live = tree();
    let root = live.home.join("code/lantern-cove");
    std::fs::create_dir_all(root.join("src")).unwrap();
    for name in [
        "src/LampEditor.ts",
        "src/LampEditorView.ts",
        "dist/LampEditor.ts",
    ] {
        std::fs::write(root.join(name), "lamp\n").unwrap();
    }
    let find = |args: &[&str]| {
        let args = [&["files", "find", "lantern-cove"], args].concat();
        json(&live, &args, &[])["data"].clone()
    };
    let paths = |found: &Value| -> Vec<String> {
        let hits = found["hits"].as_array().unwrap();
        hits.iter()
            .map(|hit| hit["path"].as_str().unwrap().to_owned())
            .collect()
    };
    let found = find(&["lmpedtr:42"]);
    assert_eq!(
        paths(&found),
        [
            "src/LampEditor.ts",
            "src/LampEditorView.ts",
            "dist/LampEditor.ts"
        ]
    );
    assert_eq!(
        (&found["line"], &found["hits"][2]["status"]),
        (&json!(42), &json!("ignored"))
    );
    assert_eq!(
        find(&["lampeditor", "--skip-ignored"])["hits"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    // Opened, it comes first of what fits as well, and before a word is typed.
    let open = [
        "files",
        "open",
        "lantern-cove",
        "src/LampEditorView.ts",
        "--decide",
    ];
    json(&live, &open, &[]);
    assert_eq!(paths(&find(&["lmpedtr"]))[0], "src/LampEditorView.ts");
    assert_eq!(paths(&find(&[""]))[0], "src/LampEditorView.ts");
}

#[test]
fn a_search_reads_big_files_takes_any_query_and_stays_in_its_scope() {
    let live = tree();
    let root = live.home.join("code/lantern-cove");
    let long = "harbor\n".repeat(20_000);
    std::fs::write(root.join("big.txt"), format!("{long}--oak Oak(1)\n")).unwrap();
    std::fs::write(root.join("docs/oak.md"), "an oaken --oak\n").unwrap();
    std::fs::write(root.join("oak.bin"), b"--oak\0").unwrap();
    let search = |args: &[&str]| -> Value {
        let args = [&["files", "search", "--json"], args].concat();
        let (_, out, err) = live.run(&args, "", &[]);
        serde_json::from_str(&out).unwrap_or_else(|_| panic!("{out}{err}"))
    };
    let places = |said: &Value| -> Vec<String> {
        let files = said["data"]["files"]
            .as_array()
            .unwrap_or_else(|| panic!("{said}"));
        let place = |file: &Value| {
            let hit = &file["hits"][0];
            format!(
                "{}:{}:{}",
                file["path"].as_str().unwrap(),
                hit["line"],
                hit["column"]
            )
        };
        files.iter().map(place).collect()
    };
    let dashed = search(&["--case", "--", "lantern-cove", "--oak"]);
    assert_eq!(places(&dashed), ["big.txt:20001:1", "docs/oak.md:1:10"]);
    let hit = &dashed["data"]["files"][1]["hits"][0];
    assert_eq!(
        (&hit["text"], &hit["ranges"]),
        (&json!("an oaken --oak"), &json!([[9, 14]]))
    );
    assert_eq!(
        places(&search(&["lantern-cove", "Oak\\(", "--regex", "--case"])),
        ["big.txt:20001:7"]
    );
    assert_eq!(
        places(&search(&["lantern-cove", "oak", "--word", "--in", "docs"])),
        ["docs/oak.md:1:12"]
    );
    assert_eq!(
        places(&search(&["lantern-cove", "oak", "--not", "*.md"])),
        ["big.txt:20001:3"]
    );
    let many = search(&["lantern-cove", "harbor"]);
    assert_eq!(
        (&many["data"]["total"], &many["data"]["cut"]),
        (&json!(20_000), &json!(18_000))
    );
    let wrong = search(&["lantern-cove", "oak(", "--regex"]);
    assert!(
        message(&wrong).starts_with("invalid regular expression: "),
        "{wrong}"
    );
}

#[test]
fn a_folder_is_made_renamed_and_moved_to_the_trash() {
    let live = tree();
    let linux = [("MESA_TEST_SYSTEM", "linux"), ("XDG_DATA_HOME", "")];
    let run = |args: &[&str]| json(&live, &[&["files"], args].concat(), &linux);
    let root = live.home.join("code/lantern-cove");
    let made = run(&["create", "lantern-cove", "plans", "--folder"]);
    assert_eq!(made["data"]["action"], "create", "{made}");
    let moved = run(&["rename", "lantern-cove", "docs", "plans"]);
    assert_eq!(message(&moved), "file plans already exists");
    let into = run(&["rename", "lantern-cove", "docs", "docs/more"]);
    assert_eq!(message(&into), "docs cannot be moved into itself");
    let moved = run(&["rename", "lantern-cove", "docs", "plans/docs"]);
    assert_eq!(moved["data"]["from"], "docs", "{moved}");
    // A file git calls binary has no revision to give.
    std::fs::write(root.join("a.bin"), [0, 159]).unwrap();
    let moved = run(&["rename", "lantern-cove", "a.bin", "b.bin"]);
    assert_eq!(moved["ok"], true, "{moved}");
    for path in ["plans", "b.bin"] {
        let gone = run(&["delete", "lantern-cove", path]);
        assert_eq!(gone["data"]["action"], "delete", "{gone}");
    }
    assert!(!root.join("plans").exists());
    let trash = live.home.join(".local/share/Trash");
    assert!(trash.join("files/plans/docs/9.md").exists());
    let info = std::fs::read_to_string(trash.join("info/b.bin.trashinfo")).unwrap();
    assert!(
        info.contains("/code/lantern-cove/b.bin\nDeletionDate="),
        "{info}"
    );
}

#[test]
fn files_are_copied_in_whole_or_not_at_all() {
    let live = tree();
    let from = live.home.join("Desktop/charts");
    std::fs::create_dir_all(&from).unwrap();
    std::fs::write(from.join("tide.csv"), "1\n").unwrap();
    let from = from.to_str().unwrap();
    let args = ["files", "import", "lantern-cove", from, "--folder", "docs"];
    let copied = json(&live, &args, &[]);
    assert_eq!(copied["data"]["paths"], json!(["docs/charts"]), "{copied}");
    let root = live.home.join("code/lantern-cove");
    assert!(root.join("docs/charts/tide.csv").exists());
    let readme = root.join("README.md");
    let again = json(
        &live,
        &[
            "files",
            "import",
            "lantern-cove",
            readme.to_str().unwrap(),
            from,
            "--folder",
            "docs",
        ],
        &[],
    );
    assert_eq!(message(&again), "file docs/charts already exists");
    assert!(!root.join("docs/README.md").exists());
}

#[test]
fn a_file_says_its_kind_and_an_image_gives_its_bytes() {
    let live = tree();
    let root = live.home.join("code/lantern-cove");
    std::fs::write(root.join("chart.png"), [0x89, b'P', b'N', b'G', 0]).unwrap();
    std::fs::write(root.join("rules.pdf"), b"%PDF\0").unwrap();
    std::fs::File::create(root.join("huge.gif"))
        .unwrap()
        .set_len(51 << 20)
        .unwrap();
    let show =
        |path: &str| json(&live, &["files", "show", "lantern-cove", path], &[])["data"].take();
    let image = show("chart.png");
    assert_eq!(
        (&image["kind"], &image["type"]),
        (&json!("image"), &json!("image/png"))
    );
    assert_eq!(
        (&image["size"], &image["bytes"]),
        (&json!(5), &json!("iVBORwA="))
    );
    let look = |known: &Value| {
        let args = ["files", "show", "lantern-cove", "chart.png", "--known"];
        json(
            &live,
            &[&args[..], &[known.as_str().unwrap()]].concat(),
            &[],
        )["data"]
            .take()
    };
    let same = look(&image["revision"]);
    assert_eq!(
        (&same["unchanged"], &same["bytes"]),
        (&json!(true), &Value::Null)
    );
    std::fs::write(root.join("chart.png"), [0x89, b'P', b'N', b'G', 0, 1]).unwrap();
    let drawn = look(&image["revision"]);
    assert_eq!(
        (&drawn["unchanged"], &drawn["bytes"]),
        (&Value::Null, &json!("iVBORwAB"))
    );
    let pdf = show("rules.pdf");
    assert_eq!(
        (&pdf["kind"], &pdf["type"]),
        (&json!("pdf"), &json!("application/pdf"))
    );
    assert_eq!(pdf["bytes"], "JVBERgA=");
    assert_eq!(show("notes.txt")["kind"], "text");
    let huge = show("huge.gif");
    assert_eq!(
        (&huge["kind"], &huge["bytes"]),
        (&json!("image"), &Value::Null)
    );
}

#[test]
fn the_mac_shows_opens_and_copies_a_file_but_never_runs_one() {
    let live = tree();
    let log = "echo \"$0 $*\" >> \"$HOME/asked.log\"\n";
    live.tool("open", log);
    live.tool("osascript", log);
    let mac = [("MESA_TEST_SYSTEM", "macos")];
    let run = |args: &[&str]| json(&live, &[&["files"], args].concat(), &mac);
    assert_eq!(run(&["reveal", "lantern-cove", "docs"])["ok"], true);
    assert_eq!(run(&["launch", "lantern-cove", "notes.txt"])["ok"], true);
    assert_eq!(run(&["copy", "lantern-cove", "notes.txt"])["ok"], true);
    let asked = live.read("asked.log");
    assert!(asked.contains("open -R "), "{asked}");
    assert!(
        asked.contains("file ") && asked.ends_with("/lantern-cove/notes.txt\n"),
        "{asked}"
    );
    std::fs::write(live.home.join("code/lantern-cove/run.terminal"), "x").unwrap();
    let refused = run(&["launch", "lantern-cove", "run.terminal"]);
    assert_eq!(
        message(&refused),
        "run.terminal is a program: opening it would run it"
    );
    let script = live.home.join("code/lantern-cove/run.command");
    std::fs::write(&script, "#!/bin/sh\n").unwrap();
    common::chmod(&script, 0o755);
    let refused = run(&["launch", "lantern-cove", "run.command"]);
    assert_eq!(
        message(&refused),
        "run.command is a program: opening it would run it"
    );
    let away = json(
        &live,
        &["files", "reveal", "lantern-cove", "docs"],
        &[("MESA_TEST_SYSTEM", "linux")],
    );
    assert_eq!(away["error"]["code"], "needs_mac");
}
