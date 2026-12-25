//! `mesa prs merge` and `mesa prs resolve` on GitHub and Bitbucket, behind a fake gh and twg, and what
//! `prs show` and `prs finish` say of a merge and of a branch that moved.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::bots::{done, scout};
use common::prs::{HEAD, also, on_bitbucket, on_github};
use common::{Live, message};
use serde_json::{Value, json};

fn merge(live: &Live, number: &str, more: &[&str]) -> Value {
    let args = ["prs", "merge", "lantern-cove", number, "--json"];
    live.said(&[&args[..], more].concat(), "", &[])
}

/// What the provider's program was told to do.
fn wrote(live: &Live, file: &str) -> String {
    std::fs::read_to_string(live.home.join(file)).unwrap_or_default()
}

/// Changes what the fake `file` answers.
fn change(live: &Live, file: &str, with: impl Fn(&mut Value)) {
    let mut said: Value = serde_json::from_str(&live.read(file)).unwrap();
    with(&mut said);
    live.write(file, &said.to_string());
}

/// Pull request 31 on Bitbucket, which does not conflict.
fn ready_on_bitbucket() -> Live {
    let live = on_bitbucket();
    live.write("conflicts.json", "[]");
    live
}

#[test]
fn github_merges_the_repositorys_way_at_the_head_it_read() {
    let live = on_github();
    let merged = merge(&live, "12", &["--head", &HEAD[..12]]);
    assert_eq!(merged["data"]["head"], HEAD, "{merged}");
    assert_eq!(merged["data"]["method"], "rebase");
    let receipt = merged["data"]["receipt"]["path"].as_str().unwrap();
    let kept = live.read(&format!("vault/{receipt}"));
    assert!(kept.contains("Merged lantern-cove #12 (rebase)"), "{kept}");
    merge(&live, "12", &["--squash"]);
    merge(&live, "12", &["--auto"]);
    let at = |how: &str| {
        format!("pr merge 12 --repo acme/lantern-cove {how} --match-head-commit {HEAD}\n")
    };
    assert_eq!(
        wrote(&live, "gh-merged"),
        [at("--rebase"), at("--squash"), at("--auto --rebase")].concat()
    );
}

#[test]
fn github_refuses_what_the_repository_does_not_allow() {
    let live = on_github();
    let refused = |more: &[&str], why: &str| {
        let said = merge(&live, "12", more);
        assert!(message(&said).contains(why), "{said}");
        said
    };
    refused(&["--merge"], "allows --squash and --rebase");
    refused(&["--fast-forward"], "allows --squash and --rebase");
    let moved = refused(&["--head", "1234567"], "so it was not merged");
    assert_eq!(moved["error"]["details"]["refused"], "moved");
    refused(&["--head", "12"], "7 characters");

    let set = |key: &str, to: Value| {
        change(&live, "gh/merge.json", |m| {
            m["data"]["repository"][key] = to.clone()
        })
    };
    set("autoMergeAllowed", json!(false));
    refused(&["--auto"], "does not allow auto-merge");
    set("viewerPermission", json!("TRIAGE"));
    refused(&["--yes"], "you may not merge in acme/lantern-cove");
    assert_eq!(wrote(&live, "gh-merged"), "");
    // Not said: GitHub decides.
    set("viewerPermission", Value::Null);
    assert_eq!(merge(&live, "12", &[])["ok"], true);
}

#[test]
fn github_says_what_blocks_a_merge_before_it_is_tried() {
    let live = on_github();
    change(&live, "gh/merge.json", |m| {
        let pr = &mut m["data"]["repository"]["pullRequest"];
        pr["mergeStateStatus"] = json!("BLOCKED");
        pr["reviewDecision"] = json!("REVIEW_REQUIRED");
    });
    let refused = merge(&live, "12", &[]);
    let details = &refused["error"]["details"];
    assert_eq!(details["refused"], "blocked", "{refused}");
    assert_eq!(details["blocked"], json!(["It needs an approving review."]));
    assert_eq!(wrote(&live, "gh-merged"), "");
    // Auto-merge is what waits for it, and a yes leaves it to GitHub.
    assert_eq!(merge(&live, "12", &["--auto"])["ok"], true);
    assert_eq!(merge(&live, "12", &["--yes"])["ok"], true);
}

#[test]
fn bitbucket_merges_the_target_branchs_way() {
    let live = ready_on_bitbucket();
    let merged = merge(&live, "31", &["--head", HEAD]);
    assert_eq!(merged["data"]["method"], "merge", "{merged}");
    assert_eq!(merged["data"]["head"], "4b825dc642cb");
    let receipt = merged["data"]["receipt"]["path"].as_str().unwrap();
    let kept = live.read(&format!("vault/{receipt}"));
    assert!(kept.contains("Merged lantern-cove #31 (merge)"), "{kept}");
    assert!(kept.contains("bitbucket"), "{kept}");
    merge(&live, "31", &["--squash"]);
    merge(&live, "31", &["--fast-forward"]);
    let wrote = wrote(&live, "twg-wrote");
    let wrote: Vec<&str> = wrote.lines().collect();
    assert_eq!(wrote.len(), 3, "{wrote:?}");
    for (line, strategy) in wrote.iter().zip(["merge_commit", "squash", "fast_forward"]) {
        let sent = format!(
            "bitbucket pull-requests merge --pull-request=31 --merge-strategy={strategy} --wait --wait-timeout=90 --repo kelp/lantern-cove "
        );
        assert!(line.starts_with(&sent), "{line}");
    }
    let url = "https://bitbucket.org/kelp/lantern-cove/pull-requests/31";
    let by_url = live.json(&["prs", "merge", url, "--json"], &[]);
    assert_eq!(by_url["data"]["number"], 31);
}

#[test]
fn bitbucket_refuses_what_it_cannot_or_may_not_do() {
    let live = ready_on_bitbucket();
    let refused = |more: &[&str], why: &str| {
        let said = merge(&live, "31", more);
        assert!(message(&said).contains(why), "{said}");
        said
    };
    refused(&["--rebase"], "allows --squash, --merge and --fast-forward");
    refused(&["--auto"], "which has no auto-merge");
    refused(&["--disable-auto"], "which has no auto-merge");
    let moved = refused(&["--head", "1234567"], "so it was not merged");
    assert_eq!(moved["error"]["details"]["refused"], "moved");

    // A default twg cannot do is Bitbucket's to do.
    change(&live, "branches.json", |b| {
        b[1]["default_merge_strategy"] = json!("squash_fast_forward")
    });
    let elsewhere = refused(&[], "\"squash, fast forward\" by default");
    let url = "https://bitbucket.org/kelp/lantern-cove/pull-requests/31";
    assert!(message(&elsewhere).contains(url), "{elsewhere}");

    change(&live, "mergeability.json", |m| {
        m[0]["status"] = json!("FAILED");
        m[0]["blocking"] = json!(true);
    });
    refused(
        &["--squash", "--yes"],
        "you may not merge in kelp/lantern-cove",
    );
    assert_eq!(wrote(&live, "twg-wrote"), "");
    // Not read: Bitbucket decides.
    live.write("mergeability.json", "nothing to read");
    assert_eq!(merge(&live, "31", &["--squash"])["ok"], true);
}

#[test]
fn bitbucket_says_what_blocks_a_merge_before_it_is_tried() {
    let live = on_bitbucket();
    let refused = merge(&live, "31", &[]);
    assert_eq!(
        refused["error"]["details"]["refused"], "conflicting",
        "{refused}"
    );
    live.write("conflicts.json", "[]");
    change(&live, "mergeability.json", |m| {
        let waits = json!({"type": "standard_merge_check", "status": "FAILED", "blocking": true,
            "check": {"kind": "minimum_approvals"}, "requirement": {"minimum_approvals": 2},
            "observed": {"approval_count": 1}});
        m.as_array_mut().unwrap().push(waits);
    });
    let refused = merge(&live, "31", &[]);
    let details = &refused["error"]["details"];
    assert_eq!(details["refused"], "blocked", "{refused}");
    assert_eq!(
        details["blocked"],
        json!(["It needs 2 approvals and has 1."])
    );
    assert_eq!(wrote(&live, "twg-wrote"), "");
    assert_eq!(merge(&live, "31", &["--yes"])["ok"], true);
}

/// twg cannot hold a merge to a head, so it is read again just before.
#[test]
fn bitbucket_stops_when_the_branch_moves_while_it_is_checked() {
    let live = ready_on_bitbucket();
    live.write(
        "head.json",
        r#"{"source": {"commit": {"hash": "99aa88bb77cc"}}}"#,
    );
    let refused = merge(&live, "31", &["--yes"]);
    assert_eq!(refused["error"]["details"]["refused"], "moved", "{refused}");
    assert_eq!(wrote(&live, "twg-wrote"), "");
}

#[test]
fn a_bitbucket_merge_that_outlives_its_wait_is_not_called_failed() {
    let live = ready_on_bitbucket();
    also(
        &live,
        "twg",
        "  'bitbucket pull-requests merge '*) echo 'Merge task t1 did not complete within 90s.' >&2; exit 1 ;;",
    );
    let late = merge(&live, "31", &[]);
    assert!(message(&late).contains("did not say in time"), "{late}");
}

#[test]
fn prs_show_says_how_it_is_merged() {
    let github = on_github();
    change(&github, "gh/show.json", |s| {
        let read: Value = serde_json::from_str(&github.read("gh/merge.json")).unwrap();
        let from = read["data"]["repository"].as_object().unwrap().clone();
        for (key, value) in from.into_iter().filter(|(k, _)| k != "pullRequest") {
            s["data"]["repository"][key] = value;
        }
        s["data"]["repository"]["pullRequest"]["mergeStateStatus"] = json!("DRAFT");
    });
    let shown = github.json(&["prs", "show", "lantern-cove", "12", "--json"], &[]);
    assert_eq!(shown["data"]["mayMerge"], true, "{shown}");
    assert_eq!(
        shown["data"]["merge"],
        json!({"methods": ["squash", "rebase"], "method": "rebase", "elsewhere": null, "auto": true,
            "blocked": ["It is still a draft."]})
    );

    let bitbucket = on_bitbucket();
    let show = ["prs", "show", "lantern-cove", "31", "--json"];
    let shown = bitbucket.json(&show, &[]);
    assert_eq!(shown["data"]["mayMerge"], true, "{shown}");
    assert_eq!(
        shown["data"]["merge"],
        json!({"methods": ["squash", "merge", "fast-forward"], "method": "merge", "elsewhere": null,
            "auto": false, "blocked": []})
    );
    // What does not read is null, and the pull request is still shown.
    bitbucket.write("mergeability.json", "nothing to read");
    bitbucket.write("branches.json", "[]");
    let shown = bitbucket.json(&show, &[]);
    assert_eq!(shown["data"]["mayMerge"], Value::Null, "{shown}");
    assert_eq!(
        shown["data"]["merge"],
        json!({"methods": null, "method": null, "elsewhere": null, "auto": false, "blocked": null})
    );
}

#[test]
fn bitbucket_threads_are_resolved_and_opened_again() {
    let live = on_bitbucket();
    let resolve = |thread: &str, more: &[&str]| {
        let args = ["prs", "resolve", "lantern-cove", "31", thread, "--json"];
        live.said(&[&args[..], more].concat(), "", &[])
    };
    let done = resolve("1", &[]);
    assert_eq!(done["data"]["resolved"], true, "{done}");
    let receipt = done["data"]["receipt"]["path"].as_str().unwrap();
    assert!(live.read(&format!("vault/{receipt}")).contains("bitbucket"));
    assert_eq!(resolve("1", &["--reopen"])["data"]["resolved"], false);
    let before = wrote(&live, "twg-wrote");
    let verbs: Vec<_> = before
        .lines()
        .map(|l| l.split(' ').nth(3).unwrap())
        .collect();
    assert_eq!(verbs, ["resolve", "reopen"]);
    // An answer in a thread, one of another pull request, and what is no comment.
    for thread in ["2", "99", "PRRT_1"] {
        let refused = resolve(thread, &[]);
        assert_eq!(refused["error"]["code"], "not_found", "{refused}");
    }
    assert_eq!(wrote(&live, "twg-wrote"), before);
}

/// `on_github`, with a gh that resolves and opens again thread 1 of its pull request.
fn threads_on_github() -> Live {
    let live = on_github();
    let on = json!({"data": {"node": {"pullRequest": {"number": 12, "repository": {"nameWithOwner": "acme/lantern-cove"}}}}});
    let answer = |name: &str, resolved: bool| json!({"data": {name: {"thread": {"id": "1", "isResolved": resolved}}}});
    let (resolved, reopened) = (
        answer("resolveReviewThread", true),
        answer("unresolveReviewThread", false),
    );
    also(
        &live,
        "gh",
        &format!(
            "  *'unresolveReviewThread('*) echo reopen >> \"$HOME/gh-threads\"; echo '{reopened}'; exit 0 ;;
  *'resolveReviewThread('*) echo resolve >> \"$HOME/gh-threads\"; echo '{resolved}'; exit 0 ;;
  *'on PullRequestReviewThread'*) echo '{on}'; exit 0 ;;"
        ),
    );
    live
}

/// Both providers with a bot `scout`, an advisor `sage`, and a session of each kind on lantern-cove.
fn with_agents() -> [(Live, &'static str); 2] {
    [(threads_on_github(), "12"), (ready_on_bitbucket(), "31")].map(|(live, number)| {
        scout(&live);
        let sage = ["create", "sage", "--project", "lantern-cove"];
        done(&live, &[&sage[..], &["--purpose", "Advise."]].concat());
        done(&live, &["set", "sage", "advisorLines", "400"]);
        live.session("fe000007", json!({"bot": "sage"}));
        let review = json!({"pr": 12, "round": 1, "mode": "drafts", "head": HEAD});
        live.session("fe000008", json!({"review": review}));
        live.session("fe000009", json!({}));
        live.session("fe00000a", json!({"bot": "scout"}));
        (live, number)
    })
}

#[test]
fn an_agent_merges_and_resolves() {
    for (live, number) in with_agents() {
        for agent in [
            [("MESA_SESSION_ID", "fe000009")],
            [("MESA_SESSION_ID", "fe00000a")],
            [("CLAUDECODE", "1")],
        ] {
            let ran = |args: &[&str]| {
                let said = live.said(&[args, &["--json"]].concat(), "", &agent);
                assert_eq!(said["ok"], true, "{agent:?} {args:?}: {said}");
                let receipt = said["data"]["receipt"]["path"].as_str().unwrap();
                let kept = live.read(&format!("vault/{receipt}"));
                let [(name, id)] = agent;
                let by = kept.lines().find(|l| l.starts_with("actor:"));
                match name {
                    "MESA_SESSION_ID" => assert!(by.is_some_and(|l| l.contains(id)), "{kept}"),
                    _ => assert_eq!(by, None, "{kept}"),
                }
                said
            };
            let merged = ran(&["prs", "merge", "lantern-cove", number]);
            assert_eq!(merged["data"]["number"].to_string(), number);
            let resolve = ["prs", "resolve", "lantern-cove", number, "1"];
            assert_eq!(ran(&resolve)["data"]["resolved"], true);
            let reopened = ran(&[&resolve[..], &["--reopen"]].concat());
            assert_eq!(reopened["data"]["resolved"], false);
        }
        // In a session of the project the number is enough.
        let inside = [("MESA_SESSION_ID", "fe000009")];
        let merged = live.said(&["prs", "merge", number, "--json"], "", &inside);
        assert_eq!(merged["data"]["project"], "lantern-cove", "{merged}");
    }
}

/// Before the provider is asked anything, also when they name another profile.
#[test]
fn a_review_session_and_an_advisor_neither_merge_nor_resolve() {
    for (live, number) in with_agents() {
        for (id, profile, why) in [
            ("fe000008", "default", "review session fe000008 cannot"),
            ("fe000007", "default", "an advisor, never merges, resolves"),
            ("fe000008", "elsewhere", "is of another profile and cannot"),
        ] {
            let agent = [("MESA_SESSION_ID", id), ("MESA_PROFILE", profile)];
            for args in [
                &["prs", "merge", "lantern-cove", number, "--yes"][..],
                &["prs", "resolve", "lantern-cove", number, "1"],
                &["prs", "resolve", "lantern-cove", number, "1", "--reopen"],
                &["prs", "defaults", "lantern-cove", "--review", "post"],
            ] {
                let args = [args, &["--profile", "default", "--json"]].concat();
                let refused = live.said(&args, "", &agent);
                assert!(message(&refused).contains(why), "{refused}");
            }
        }
        for file in ["gh-asked", "gh-merged", "gh-threads", "twg-wrote"] {
            assert_eq!(wrote(&live, file), "", "{file}");
        }
    }
}

/// The review is of the commit the screen showed: nothing goes once the branch has moved.
#[test]
fn prs_finish_sends_nothing_when_the_branch_moved() {
    let github = on_github();
    change(&github, "gh/show.json", |s| {
        s["data"]["repository"]["pullRequest"]["headRefOid"] = json!(HEAD)
    });
    for (live, number) in [(&github, "12"), (&on_bitbucket(), "31")] {
        let finish = ["prs", "finish", "lantern-cove", number, "--as=approve"];
        let moved = [&finish[..], &["--head=99aa88bb77cc", "--json"]].concat();
        let refused = live.said(&moved, "", &[]);
        assert_eq!(refused["error"]["details"]["refused"], "moved", "{refused}");
        assert_eq!(
            message(&refused),
            format!(
                "lantern-cove #{number} has new commits since you read it, so nothing was sent"
            )
        );
        assert_eq!(wrote(live, "twg-wrote"), "");
        assert!(!wrote(live, "gh-asked").contains("submit"));
    }
}
