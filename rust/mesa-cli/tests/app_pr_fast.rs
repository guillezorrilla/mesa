//! The app cases of how `mesa prs` and `mesa prs show` wait: who I am is asked once, projects and the parts of
//! one pull request are read side by side, one that fails holds back no other, and what was last read
//! shows at once, but is never acted on.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::prs::{HEAD, also, on_bitbucket};
use serde_json::{Value, json};

/// Each call takes a set time, and logs when it begins and ends; `broken` has the words of those that fail.
const TWG: &str = r#"echo "begin $*" >> "$HOME/calls"
case "$*" in '--version'*) ;; *) sleep 0.4 ;; esac
echo "end $*" >> "$HOME/calls"
if [ -e "$HOME/broken" ] && echo "$*" | grep -qf "$HOME/broken"; then echo 'Error: it broke' >&2; exit 1; fi
case "$*" in
  '--version'*) echo '1.6.0' ;;
  'whoami'*) echo '{"data": {"accountId": "me1"}}' ;;
  'bitbucket pull-requests query '*'/lantern-cove '*'--state OPEN '*|'bitbucket pull-requests query '*'--state OPEN '*'/lantern-cove '*)
    echo "[$(cat "$HOME/pr.json")]" ;;
  'bitbucket pull-requests get '*) cat "$HOME/pr.json" ;;
  'bitbucket repo query '*) echo '[{"full_name": "kelp/lantern-cove"}]' ;;
  *) echo '[]' ;;
esac
"#;

/// lantern-cove, with one pull request that asks for my review, and my-app, both on Bitbucket.
fn two_projects() -> Live {
    let live = Live::new();
    for name in ["lantern-cove", "my-app"] {
        let origin = format!("https://bitbucket.org/kelp/{name}.git");
        let project = live.home.join("code").join(name);
        live.git(&project, &["remote", "add", "origin", &origin]);
    }
    let person =
        |id: &str| json!({"uuid": format!("{{{id}}}"), "account_id": id, "display_name": id});
    let pr = json!({"id": 1, "title": "Tide alarms", "description": "", "state": "OPEN", "draft": false,
        "updated_on": "2026-01-02T09:00:00Z", "comment_count": 0,
        "links": {"html": {"href": "https://bitbucket.org/kelp/lantern-cove/pull-requests/1"}},
        "source": {"branch": {"name": "feat/tide"}, "commit": {"hash": "aaaa1"}},
        "destination": {"branch": {"name": "main"}}, "author": person("rosa"),
        "reviewers": [person("me1")], "participants": [{"user": person("me1"), "approved": true,
            "state": "approved", "participated_on": "2026-01-01T10:00:00Z"}],
        "_commits": [{"date": "2026-01-02T08:00:00Z"}], "_statuses": [], "_comments": []});
    live.write("pr.json", &pr.to_string());
    live.tool("twg", TWG);
    live
}

/// What was asked since the last look, and the most calls that ran at one time.
fn calls(live: &Live) -> (Vec<String>, usize) {
    let log = live.read("calls");
    live.write("calls", "");
    let (mut asked, mut now, mut most) = (Vec::new(), 0, 0);
    for line in log.lines() {
        match line.strip_prefix("begin ") {
            Some(call) => {
                asked.push(call.to_owned());
                now += 1;
                most = most.max(now);
            }
            None => now -= 1,
        }
    }
    (asked, most)
}

fn count(asked: &[String], what: &str) -> usize {
    asked.iter().filter(|call| call.starts_with(what)).count()
}

fn list(live: &Live, more: &[&str]) -> Value {
    let args = [&["prs", "--json"], more].concat();
    live.json(&args, &[])["data"].clone()
}

#[test]
fn projects_are_read_side_by_side_and_who_i_am_is_asked_once() {
    let live = two_projects();
    let listed = list(&live, &["--done"]);
    assert_eq!(listed["prs"][0]["title"], "Tide alarms", "{listed}");
    assert_eq!(listed["quiet"], json!(["my-app"]));
    let (asked, most) = calls(&live);
    assert_eq!(count(&asked, "whoami"), 1, "{asked:?}");
    // A read that went well says the CLI is ready.
    assert_eq!(count(&asked, "--version"), 0, "{asked:?}");
    assert_eq!(count(&asked, "bitbucket repo query"), 1, "{asked:?}");
    assert_eq!(count(&asked, "bitbucket pull-requests query"), 8);
    assert_eq!(asked.len(), 13, "{asked:?}");
    // The four states of both projects and who I am; twg never runs more than 8 times at once.
    assert!((5..=8).contains(&most), "{most} at once");

    // Nothing changed, so nothing but who I am and the open ones is asked.
    assert_eq!(list(&live, &["--done"]), listed);
    let (asked, _) = calls(&live);
    assert_eq!(asked.len(), 3, "{asked:?}");
    list(&live, &["--done", "--fresh"]);
    assert_eq!(count(&calls(&live).0, "bitbucket pull-requests query"), 8);
}

/// The closed ones are asked for when one left the open ones, also when another read saw that first.
#[test]
fn one_that_closes_is_in_the_list_at_the_next_read() {
    let live = two_projects();
    list(&live, &["--done"]);
    let mut pr: Value = serde_json::from_str(&live.read("pr.json")).unwrap();
    pr["state"] = json!("MERGED");
    live.write("pr.json", &pr.to_string());
    let merged = r#"  *' query '*'--state OPEN '*) echo '[]'; exit 0 ;;
  *' query '*'/lantern-cove '*'--state MERGED '*|*' query '*'--state MERGED '*'/lantern-cove '*) echo "[$(cat "$HOME/pr.json")]"; exit 0 ;;"#;
    also(&live, "twg", merged);
    assert_eq!(list(&live, &[])["prs"], json!([]));
    let listed = list(&live, &["--done"]);
    assert_eq!(listed["prs"][0]["reason"], "merged", "{listed}");
}

#[test]
fn a_project_that_fails_holds_back_no_other_and_says_what_is_wrong() {
    let live = two_projects();
    live.write("broken", "query.*my-app");
    let listed = list(&live, &[]);
    assert_eq!(listed["prs"][0]["title"], "Tide alarms", "{listed}");
    let problem = &listed["problems"][0];
    assert_eq!(problem["project"], "my-app", "{listed}");
    let reason = problem["reason"].as_str().unwrap();
    assert!(reason.contains("it broke"), "{listed}");
    let (asked, _) = calls(&live);
    assert_eq!(count(&asked, "whoami"), 1, "{asked:?}");

    // Signed out, which one look says for both.
    live.write("broken", "whoami\nbitbucket");
    let listed = list(&live, &[]);
    let blocked = listed["blocked"].as_array().unwrap();
    assert_eq!(blocked.len(), 2, "{listed}");
    assert_eq!(blocked[0]["state"], "unauthenticated", "{listed}");
    let (asked, _) = calls(&live);
    assert_eq!(count(&asked, "whoami"), 1, "{asked:?}");
    assert_eq!(count(&asked, "--version"), 1, "{asked:?}");
}

#[test]
fn the_last_list_shows_at_once_asking_nobody() {
    let live = two_projects();
    let none = list(&live, &["--kept"]);
    assert_eq!((&none["prs"], &none["readAt"]), (&json!([]), &Value::Null));
    // One project's list is kept, but not all were read.
    let one = list(&live, &["--done", "--project", "lantern-cove"]);
    let kept = list(&live, &["--kept"]);
    assert_eq!(kept["prs"], one["prs"]);
    assert_eq!(kept["readAt"], Value::Null);
    let of = |name: &str| list(&live, &["--kept", "--project", name])["readAt"].clone();
    assert!(of("lantern-cove").is_string());
    assert_eq!(of("my-app"), Value::Null);

    let all = list(&live, &["--done"]);
    // Neither of these is what Reviews opens with.
    list(&live, &["--done", "--mine"]);
    list(&live, &["--done", "--all"]);
    calls(&live);
    let kept = list(&live, &["--kept"]);
    assert!(kept["readAt"].is_string(), "{kept}");
    for key in ["prs", "blocked", "problems", "quiet"] {
        assert_eq!(kept[key], all[key], "{key}");
    }
    assert_eq!(calls(&live).0, Vec::<String>::new());

    // A read that fails leaves the list before it.
    live.write("broken", "whoami\nbitbucket");
    assert_eq!(list(&live, &["--done"])["prs"], json!([]));
    assert_eq!(list(&live, &["--kept"])["prs"], all["prs"]);

    let refused = live.said(&["prs", "--kept", "--fresh", "--json"], "", &[]);
    assert_eq!(refused["error"]["code"], "usage", "{refused}");
    let unknown = ["prs", "--kept", "--project", "nowhere", "--json"];
    let unknown = live.said(&unknown, "", &[]);
    assert_eq!(unknown["error"]["code"], "not_found", "{unknown}");
}

#[test]
fn the_parts_of_a_pull_request_do_not_wait_for_each_other() {
    let live = two_projects();
    let show = ["prs", "show", "lantern-cove", "1", "--json"];
    let shown = live.json(&show, &[])["data"].clone();
    assert_eq!(shown["conflict"], false, "{shown}");
    let (asked, most) = calls(&live);
    // Who I am, itself and its files; then what happened, its conflicts, checks and branch.
    assert_eq!((asked.len(), most), (7, 4), "{asked:?}");

    let kept = ["prs", "show", "lantern-cove", "1", "--kept", "--json"];
    assert_eq!(live.json(&kept, &[])["data"], shown);
    let other = ["prs", "show", "lantern-cove", "2", "--kept", "--json"];
    assert_eq!(live.json(&other, &[])["data"], Value::Null);
    assert_eq!(calls(&live).0, Vec::<String>::new());

    // One that closed is not kept.
    let mut pr: Value = serde_json::from_str(&live.read("pr.json")).unwrap();
    pr["state"] = json!("MERGED");
    live.write("pr.json", &pr.to_string());
    live.json(&show, &[]);
    assert_eq!(live.json(&kept, &[])["data"], Value::Null);
}

/// The page kept says the head I was shown; the merge reads the pull request again and stops.
#[test]
fn a_kept_page_with_an_old_head_merges_nothing() {
    let live = on_bitbucket();
    live.write("conflicts.json", "[]");
    also(&live, "twg", "  *' activity '*) echo '[]'; exit 0 ;;");
    live.json(&["prs", "show", "lantern-cove", "31", "--json"], &[]);
    let mut pr: Value = serde_json::from_str(&live.read("pr.json")).unwrap();
    pr["source"]["commit"]["hash"] = json!("99aa88bb77cc");
    live.write("pr.json", &pr.to_string());
    let kept = ["prs", "show", "lantern-cove", "31", "--kept", "--json"];
    let kept = live.json(&kept, &[]);
    let head = kept["data"]["headSha"].as_str().unwrap();
    assert!(HEAD.starts_with(head), "{kept}");
    let merge = [
        "prs",
        "merge",
        "lantern-cove",
        "31",
        "--head",
        head,
        "--json",
    ];
    let refused = live.said(&merge, "", &[]);
    assert_eq!(refused["error"]["details"]["refused"], "moved", "{refused}");
    assert!(!live.home.join("twg-wrote").exists());
}
