//! The app cases of `mesa prs create`: the branch pushed under its own name, then the pull request,
//! on GitHub (a fake gh) and on Bitbucket (a fake twg). Origin is a folder: nothing leaves the case.
#![cfg(debug_assertions)]

mod common;

use common::{Live, case, message};
use serde_json::{Value, json};

#[test]
fn prs_create_help() {
    case("prs-create-help", &["prs", "create", "--help"], 0);
}

/// lantern-cove on feat/tide, a commit past the main its origin has. The origin reads as `origin`,
/// and a push to it lands in the bare `home/origin.git`.
fn on(origin: &str) -> Live {
    let live = Live::new();
    let project = live.home.join("code/lantern-cove");
    let bare = live.home.join("origin.git");
    let bare = bare.to_str().unwrap();
    live.git(&live.home, &["init", "-q", "--bare", bare]);
    live.git(&project, &["branch", "-M", "main"]);
    live.git(&project, &["remote", "add", "origin", bare]);
    live.git(&project, &["push", "-q", "origin", "main"]);
    // The branch follows main, as a worktree made from origin/main does.
    live.git(
        &project,
        &[
            "checkout",
            "-q",
            "-b",
            "feat/tide",
            "--track",
            "origin/main",
        ],
    );
    live.git(&project, &["remote", "set-url", "origin", origin]);
    live.git(&project, &["remote", "set-url", "--push", "origin", bare]);
    live
}

fn committed(live: &Live) {
    let project = live.home.join("code/lantern-cove");
    live.write("code/lantern-cove/tide.txt", "high");
    live.git(&project, &["add", "tide.txt"]);
    live.git(&project, &["commit", "-q", "-m", "Tide alarms"]);
}

fn pushed(live: &Live, branch: &str) -> bool {
    live.home
        .join("origin.git/refs/heads")
        .join(branch)
        .exists()
}

const CREATE: [&str; 8] = [
    "prs",
    "create",
    "lantern-cove",
    "--title=-Tide alarms",
    "--body=Rings at high tide.",
    "--base=main",
    "--draft",
    "--json",
];

fn made(said: &Value) -> (&Value, &Value, &Value) {
    let data = &said["data"];
    (&data["number"], &data["url"], &data["branch"])
}

#[test]
fn a_branch_is_pushed_and_its_pull_request_made_on_github() {
    let live = on("https://github.com/acme/lantern-cove.git");
    live.tool(
        "gh",
        "printf '%s\\n' \"$@\" > \"$HOME/gh.args\"\necho https://github.com/acme/lantern-cove/pull/47\n",
    );
    // Nothing to ask for yet: refused before a push.
    let early = live.said(&CREATE, "", &[]);
    assert_eq!(
        message(&early),
        "feat/tide has no commits past main; commit the changes first"
    );
    assert!(!pushed(&live, "feat/tide"));

    committed(&live);
    let said = live.json(&CREATE, &[]);
    let url = json!("https://github.com/acme/lantern-cove/pull/47");
    assert_eq!(
        made(&said),
        (&json!(47), &url, &json!("feat/tide")),
        "{said}"
    );
    assert!(pushed(&live, "feat/tide"));
    let args = live.read("gh.args");
    let args: Vec<&str> = args.lines().collect();
    assert_eq!(
        args,
        [
            "pr",
            "create",
            "--repo",
            "acme/lantern-cove",
            "--head=feat/tide",
            "--base=main",
            "--title=-Tide alarms",
            "--body=Rings at high tide.",
            "--draft"
        ]
    );
}

#[test]
fn a_pull_request_is_made_on_bitbucket() {
    let live = on("https://bitbucket.org/kelp/lantern-cove.git");
    committed(&live);
    live.write(
        "made.json",
        &json!({"id": 31, "links": {"html": {"href": "https://bitbucket.org/kelp/lantern-cove/pull-requests/31"}}})
            .to_string(),
    );
    live.tool(
        "twg",
        r#"case "$*" in
  'bitbucket pull-requests create --title -Tide alarms --source feat/tide --dest main --description Rings at high tide. --repo kelp/lantern-cove --draft '*) cat "$HOME/made.json" ;;
  *) echo "fake twg: refused $*" >&2; exit 97 ;;
esac
"#,
    );
    let said = live.json(&CREATE, &[]);
    let url = json!("https://bitbucket.org/kelp/lantern-cove/pull-requests/31");
    assert_eq!(
        made(&said),
        (&json!(31), &url, &json!("feat/tide")),
        "{said}"
    );
    assert!(pushed(&live, "feat/tide"));
}

#[test]
fn a_guardrail_stop_and_a_branch_into_itself_push_nothing() {
    let live = on("https://github.com/acme/lantern-cove.git");
    committed(&live);
    let body = "--body=git push --force origin main";
    let args = [
        "prs",
        "create",
        "lantern-cove",
        "--title=Tide",
        "--base=main",
        body,
        "--json",
    ];
    let stopped = live.said(&args, "", &[]);
    assert_eq!(stopped["error"]["code"], "guardrail_blocked", "{stopped}");
    assert!(!pushed(&live, "feat/tide"));

    let into = [
        "prs",
        "create",
        "lantern-cove",
        "--title=Tide",
        "--base=feat/tide",
        "--json",
    ];
    let own = live.said(&into, "", &[]);
    assert_eq!(
        message(&own),
        "feat/tide is the base itself; pass another --base, or make a branch for the changes first"
    );
}
