//! What an HTML page shown beside a session is given (`mesa files preview`), tried by a page that asks
//! for what is not its own.
#![cfg(debug_assertions)]

// Only common::Live: the recorded cases' half of the harness goes unused here.
#[allow(dead_code)]
mod common;

use common::{Live, message};
use serde_json::{Value, json};

const PAGE: &str = "docs/reports/tides.html";

/// A home whose project has a page, what it uses beside it, and what it has no business with.
fn home() -> Live {
    let live = Live::new();
    let root = live.home.join("code/lantern-cove");
    let write = |path: &str, text: &str| {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    write(PAGE, "<link rel=stylesheet href=css/tides.css>");
    write("docs/reports/css/tides.css", "body{}");
    write("docs/reports/.env", "KEY=harbour");
    write("docs/shared/logo.svg", "<svg/>");
    write("docs/shared/deep/notes.txt", "deep");
    write("docs/reports-old/tides.css", "old");
    std::fs::write(live.home.join("secret.txt"), "secret").unwrap();
    let link = root.join("docs/reports/secret.txt");
    std::os::unix::fs::symlink(live.home.join("secret.txt"), link).unwrap();
    std::os::unix::fs::symlink(&live.home, root.join("docs/reports/home")).unwrap();
    live
}

fn preview(live: &Live, path: &str, rest: &[&str]) -> Value {
    let args = [
        &["files", "preview", "lantern-cove", path],
        rest,
        &["--json"],
    ]
    .concat();
    let (_, said, _) = live.run(&args, "", &[]);
    serde_json::from_str(&said).unwrap()
}

#[test]
fn a_page_has_its_own_folder_and_a_revision_that_follows_its_text() {
    let live = home();
    let page = preview(&live, PAGE, &[])["data"].clone();
    assert_eq!(page["folder"], "docs/reports");
    std::fs::write(live.home.join("code/lantern-cove").join(PAGE), "changed").unwrap();
    let after = preview(&live, PAGE, &[]);
    assert_ne!(after["data"]["revision"], page["revision"]);
    let refused = preview(&live, "README.md", &[]);
    assert_eq!(message(&refused), "README.md is not an HTML file");
}

#[test]
fn its_revision_follows_the_files_beside_it_that_it_names() {
    let live = home();
    let root = live.home.join("code/lantern-cove/docs");
    let page = "<link href='css/tides.css?v=1'><img src=\"a%20boat.png\"><img src=../shared/logo.svg>\
                <a href=other.html>other</a><p style='background: url(sea.png)'>";
    std::fs::write(root.join("reports/tides.html"), page).unwrap();
    let revision = || preview(&live, PAGE, &[])["data"]["revision"].clone();
    let mut last = revision();
    assert_eq!(revision(), last);
    for part in ["css/tides.css", "a boat.png", "sea.png"] {
        std::fs::write(root.join("reports").join(part), "changed now").unwrap();
        let now = revision();
        assert_ne!(now, last, "{part}");
        last = now;
    }
    // Another page, a file the page does not name, and one of another folder are not its own.
    for other in ["reports/other.html", "reports/notes.txt", "shared/logo.svg"] {
        std::fs::write(root.join(other), "changed now").unwrap();
        assert_eq!(revision(), last, "{other}");
    }
}

#[test]
fn it_loads_what_is_below_its_folder() {
    let live = home();
    let css = preview(&live, PAGE, &["--asset", "docs/reports/css/tides.css"]);
    assert_eq!(
        css["data"],
        json!({"path": "docs/reports/css/tides.css", "type": "text/css; charset=utf-8", "bytes": "Ym9keXt9"})
    );
}

#[test]
fn another_folder_is_asked_for_and_gives_its_own_files_alone() {
    let live = home();
    let logo = ["--asset", "docs/shared/logo.svg"];
    let asked = preview(&live, PAGE, &logo);
    assert_eq!(
        asked["data"],
        json!({"path": logo[1], "asks": "docs/shared"})
    );
    let given = preview(
        &live,
        PAGE,
        &[&logo[..], &["--allow", "docs/shared"]].concat(),
    );
    assert_eq!(given["data"]["type"], "image/svg+xml");
    let deep = [
        "--asset",
        "docs/shared/deep/notes.txt",
        "--allow",
        "docs/shared",
    ];
    assert_eq!(
        preview(&live, PAGE, &deep)["data"]["asks"],
        "docs/shared/deep"
    );
    // A folder whose name only starts like the page's is another one.
    let old = preview(&live, PAGE, &["--asset", "docs/reports-old/tides.css"]);
    assert_eq!(old["data"]["asks"], "docs/reports-old");
    let top = preview(&live, PAGE, &["--asset", "README.md"]);
    assert_eq!(top["data"]["asks"], "");
}

#[test]
fn nothing_outside_the_checkout_hidden_or_behind_a_link_is_given_whatever_is_allowed() {
    let live = home();
    let secret = live.home.join("secret.txt");
    for asset in [
        secret.to_str().unwrap(),
        "../../secret.txt",
        "docs/reports/../../../../secret.txt",
        "docs/reports/secret.txt",
        "docs/reports/home/secret.txt",
        "docs/reports/.env",
        ".git/config",
        "docs/reports/missing.css",
    ] {
        let allow = [
            "--allow", "", "--allow", "docs", "--allow", ".git", "--allow", "..",
        ];
        let said = preview(&live, PAGE, &[&["--asset", asset], &allow[..]].concat());
        assert_eq!(said["ok"], false, "{asset}: {said}");
        assert!(!said.to_string().contains("bytes"), "{asset}: {said}");
    }
}
