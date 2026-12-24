//! Where `mesa files open` opens a file, and what the editor reads and saves, driven through the
//! binary in the fixture home.
#![cfg(debug_assertions)]

// Only common::Live: the recorded cases' half of the harness goes unused here.
#[allow(dead_code)]
mod common;

use common::{Live, message};
use serde_json::{Value, json};

const EDITOR: &str = "echo \"$@\" > \"$HOME/opened\"\n";
const FAILS: &str = "echo no display >&2; exit 1\n";
const ARGV: &str = r#"["/usr/local/bin/pretend-editor", "--at", "{file}:{line}"]"#;
const LINE: &[&str] = &["README.md", "--line", "3"];

/// A home with an editor chosen, and `openIn` set to it when `external`.
fn home(editor: &str, external: bool) -> Live {
    let live = Live::new();
    live.tool("pretend-editor", editor);
    live.tool("open", "echo \"$1\" > \"$HOME/asked\"\n");
    live.json(&["config", "set", "editor.external", ARGV, "--json"], &[]);
    if external {
        live.json(
            &["config", "set", "editor.openIn", "external", "--json"],
            &[],
        );
    }
    live
}

fn open(live: &Live, rest: &[&str]) -> Value {
    let args = [&["files", "open", "lantern-cove"], rest, &["--json"]].concat();
    live.json(&args, &[])["data"].clone()
}

fn ran(live: &Live) -> bool {
    live.home.join("opened").exists()
}

fn asked(live: &Live) -> bool {
    live.home.join("asked").exists()
}

#[test]
fn the_setting_opens_the_editor_at_the_line() {
    let live = home(EDITOR, true);
    let said = open(&live, LINE);
    assert_eq!(
        (&said["in"], &said["opened"]),
        (&json!("external"), &json!(true))
    );
    let opened = live.read("opened");
    assert!(opened.starts_with("--at "), "{opened}");
    assert!(
        opened.ends_with("/code/lantern-cove/README.md:3\n"),
        "{opened}"
    );
    assert!(!asked(&live));
}

#[test]
fn in_mesa_asks_the_app_and_never_runs_the_editor() {
    let live = home(EDITOR, true);
    let said = open(&live, &[LINE, &["--in", "mesa"]].concat());
    assert_eq!((&said["in"], &said["line"]), (&json!("mesa"), &json!(3)));
    assert!(!ran(&live));
    let link = live.read("asked");
    assert!(
        link.starts_with("mesa://file/lantern-cove/README.md?checkout="),
        "{link}"
    );
    assert!(link.ends_with("&profile=default&line=3\n"), "{link}");
}

#[test]
fn other_is_the_one_the_setting_does_not_name() {
    let live = home(EDITOR, true);
    assert_eq!(
        open(&live, &["README.md", "--other", "--decide"])["in"],
        "mesa"
    );
    assert!(!ran(&live) && !asked(&live));
    let live = home(EDITOR, false);
    assert_eq!(
        open(&live, &["README.md", "--other", "--decide"])["in"],
        "external"
    );
}

#[test]
fn an_editor_that_fails_leaves_the_file_to_mesa() {
    let live = home(FAILS, true);
    let said = open(&live, &["README.md", "--decide"]);
    assert_eq!(
        (&said["in"], &said["opened"]),
        (&json!("mesa"), &json!(false))
    );
    let why = said["error"].as_str().unwrap();
    assert!(
        why.contains("pretend-editor") && why.contains("no display"),
        "{why}"
    );
}

#[test]
fn an_editor_that_stays_open_is_left_running() {
    let live = home("sleep 4; echo done > \"$HOME/opened\"\n", true);
    assert_eq!(open(&live, &["README.md", "--decide"])["in"], "external");
    assert!(!ran(&live));
    let start = std::time::Instant::now();
    while !ran(&live) && start.elapsed().as_secs() < 20 {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(ran(&live));
}

#[test]
fn an_image_opens_in_mesa_whatever_the_setting() {
    let live = home(EDITOR, true);
    live.write("code/lantern-cove/shot.PNG", "x");
    live.write("code/lantern-cove/blob", "a\0b");
    for file in ["shot.PNG", "blob"] {
        assert_eq!(open(&live, &[file, "--decide"])["in"], "mesa");
    }
    assert!(!ran(&live));
}

#[test]
fn a_project_s_own_choice_stands_over_the_profile_s() {
    let live = home(EDITOR, true);
    let set = [
        "projects",
        "set",
        "lantern-cove",
        "editor.openIn",
        "mesa",
        "--json",
    ];
    live.json(&set, &[]);
    assert_eq!(open(&live, &["README.md", "--decide"])["in"], "mesa");
}

#[test]
fn an_editor_inside_the_checkout_never_runs() {
    let live = Live::new();
    live.write("code/lantern-cove/tool", EDITOR);
    let tool = live.home.join("code/lantern-cove/tool");
    let argv = json!([tool, "{file}"]).to_string();
    live.json(&["config", "set", "editor.external", &argv, "--json"], &[]);
    let said = open(&live, &["README.md", "--in", "external", "--decide"]);
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("inside the checkout"),
        "{said}"
    );
}

#[test]
fn external_needs_an_editor() {
    let live = Live::new();
    let set = ["config", "set", "editor.openIn", "external", "--json"];
    let said = live.said(&set, "", &[]);
    assert!(
        message(&said).contains("set editor.external first"),
        "{said}"
    );
}

#[test]
fn a_save_reads_stdin_and_keeps_the_byte_order_mark() {
    let live = Live::new();
    live.write("code/lantern-cove/marked.txt", "\u{feff}one\r\n");
    let read = live.json(
        &["files", "read", "lantern-cove", "marked.txt", "--json"],
        &[],
    );
    assert_eq!(read["data"]["text"], "one\r\n");
    let revision = read["data"]["revision"].as_str().unwrap();
    let long = "two\r\n".repeat(200_000);
    let write = [
        "files",
        "write",
        "lantern-cove",
        "marked.txt",
        "--revision",
        revision,
        "--json",
    ];
    let said = live.said(&write, &long, &[]);
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(
        live.read("code/lantern-cove/marked.txt"),
        format!("\u{feff}{long}")
    );
    // The same revision again is stale now, and nothing is written.
    let stale = live.said(&write, "three", &[]);
    assert_eq!(stale["error"]["code"], "locked");
    let revision = said["data"]["revision"].as_str().unwrap();
    let known = [
        "files",
        "read",
        "lantern-cove",
        "marked.txt",
        "--known",
        revision,
        "--json",
    ];
    let known = live.json(&known, &[]);
    assert_eq!(known["data"]["unchanged"], true);
    assert_eq!(known["data"]["text"], Value::Null);
}

#[test]
fn a_file_over_two_megabytes_only_reads() {
    let live = Live::new();
    live.write("code/lantern-cove/big.txt", &"x".repeat((2 << 20) + 1));
    let read = live.json(&["files", "read", "lantern-cove", "big.txt", "--json"], &[]);
    assert_eq!(read["data"]["readOnly"], true);
    live.write("code/lantern-cove/huge.txt", &"x".repeat((16 << 20) + 1));
    let said = live.said(
        &["files", "read", "lantern-cove", "huge.txt", "--json"],
        "",
        &[],
    );
    assert!(message(&said).contains("16 MiB"), "{}", message(&said));
}

#[test]
fn head_reads_the_last_commit() {
    let live = Live::new();
    let dir = live.home.join("code/lantern-cove");
    live.write("code/lantern-cove/kept.txt", "before\n");
    for args in [
        &["init", "-q"][..],
        &["add", "kept.txt"],
        &[
            "-c",
            "user.name=Ada",
            "-c",
            "user.email=ada@example.com",
            "commit",
            "-qm",
            "x",
        ],
    ] {
        live.git(&dir, args);
    }
    live.write("code/lantern-cove/kept.txt", "after\n");
    let head = |path: &str| {
        let args = ["files", "read", "lantern-cove", path, "--head", "--json"];
        live.json(&args, &[])["data"].clone()
    };
    assert_eq!(
        (&head("kept.txt")["text"], &head("kept.txt")["tracked"]),
        (&json!("before\n"), &json!(true))
    );
    assert_eq!(
        (&head("new.txt")["text"], &head("new.txt")["tracked"]),
        (&json!(""), &json!(false))
    );
}
