//! lantern-cove with a pull request on GitHub or Bitbucket, behind a fake gh or twg.

use serde_json::{Value, json};

use super::Live;

// A signed-in gh whose GraphQL answers are the files under $HOME/gh, picked by the query's
// shape; each one asked, and each `gh pr merge`, logged for the test to read.
pub const GH: &str = r#"case "$1 $2" in
  '--version ') echo 'gh version 2.83.10 (2025-11-04)'; exit 0 ;;
  'auth status') echo 'Logged in to github.com account me' >&2; exit 0 ;;
  'pr merge') echo "$*" >> "$HOME/gh-merged"; exit 0 ;;
  'api graphql') ;;
  *) echo "fake gh: refused $1 $2" >&2; exit 97 ;;
esac
case "$*" in
  *submitPullRequestReview*) asked=submit; printf '%s\n' "$*" > "$HOME/gh-sent" ;;
  *'addPullRequestReviewThread('*) asked=inline ;;
  *'addPullRequestReview('*) asked=start ;;
  *'deletePullRequestReview('*) asked=drop ;;
  *'deletePullRequestReviewComment('*) asked=discard ;;
  *'updatePullRequestReviewComment('*) asked=edit ;;
  *'updatePullRequestReview('*) asked=summary ;;
  *'after: $after'*) asked=page ;;
  *'state mergeable headRefOid'*) asked=merge ;;
  *'object(expression'*) asked=file ;;
  *autoMergeRequest*) asked=show ;;
  *'pullRequests(states: OPEN'*) asked=list ;;
  *'pending: reviews'*) asked=pending ;;
  *) echo 'fake gh: a query it does not know' >&2; exit 97 ;;
esac
printf '%s %s\n' "$asked" "$(printf '%s\n' "$@" | grep -E '^(owner|name|number|file|review|after|pr|id|path|line|side|startLine|startSide|event|body)=' | tr '\n' ' ')" >> "$HOME/gh-asked"
[ ! -e "$HOME/gh/$asked.refused" ] || { cat "$HOME/gh/$asked.refused" >&2; exit 1; }
cat "$HOME/gh/$asked.json"
# What the next read finds once a review is started.
[ "$asked" != start ] || cp "$HOME/gh/started.json" "$HOME/gh/pending.json"
"#;

pub const HEAD: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// lantern-cove on GitHub (acme/lantern-cove) with a gh that knows its PR #12.
pub fn on_github() -> Live {
    let live = Live::new();
    live.git(
        &live.home.join("code/lantern-cove"),
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/acme/lantern-cove.git",
        ],
    );
    live.tool("gh", GH);
    let pr = serde_json::json!({
        "number": 12, "title": "Tide alarms", "url": "https://github.com/acme/lantern-cove/pull/12",
        "headRefName": "feat/tide", "updatedAt": "2026-01-02T09:00:00Z", "state": "OPEN",
        "author": {"login": "rosa"}, "isDraft": true, "mergeable": "MERGEABLE",
        "reviewRequests": {"nodes": [{"requestedReviewer": {"login": "me"}}]},
        "reviews": {"nodes": []}, "comments": {"nodes": []},
        "commits": {"nodes": [{"commit": {"committedDate": "2026-01-02T08:00:00Z"}}]},
        "reviewThreads": {"nodes": []},
        "threads": {"pageInfo": {"hasNextPage": false}, "nodes": []},
        "conversation": {"nodes": []}, "summaries": {"nodes": []},
        "body": "Rings at high tide.", "baseRefName": "main", "additions": 40, "deletions": 2,
        "autoMergeRequest": null,
        "files": {"nodes": [{"path": "src/tide.rs", "additions": 40, "deletions": 2}]},
        "head": {"nodes": [{"commit": {"statusCheckRollup": {"state": "SUCCESS", "contexts": {"nodes": [
            {"__typename": "CheckRun", "name": "ci", "status": "COMPLETED", "conclusion": "SUCCESS",
             "detailsUrl": "https://github.com/acme/lantern-cove/actions/runs/1"}]}}}}]},
        "pending": {"nodes": []},
    });
    let answers = [
        (
            "list",
            serde_json::json!({"data": {"viewer": {"login": "me"}, "repository": {"pullRequests": {"nodes": [pr]}}}}),
        ),
        (
            "show",
            serde_json::json!({"data": {"viewer": {"login": "me"}, "repository": {"pullRequest": pr}}}),
        ),
        (
            "merge",
            serde_json::json!({"data": {"repository": {"viewerPermission": "WRITE",
            "viewerDefaultMergeMethod": "REBASE", "squashMergeAllowed": true, "mergeCommitAllowed": false,
            "rebaseMergeAllowed": true, "autoMergeAllowed": true,
            "pullRequest": {"state": "OPEN", "mergeable": "MERGEABLE", "mergeStateStatus": "CLEAN",
            "baseRefName": "main", "url": "https://github.com/acme/lantern-cove/pull/12",
            "headRefOid": HEAD, "commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": "SUCCESS"}}}]}}}}}),
        ),
        (
            "pending",
            serde_json::json!({"data": {"repository": {"pullRequest": {"id": "PR_12", "pending": {"nodes": [
            {"id": "PRR_9", "body": "Close; two notes.", "comments": {"nodes": [{"id": "c1"}, {"id": "c2"}]}}]}}}}}),
        ),
        (
            "submit",
            serde_json::json!({"data": {"submitPullRequestReview": {"pullRequestReview": {"id": "PRR_9"}}}}),
        ),
    ];
    for (name, answer) in answers {
        live.write(&format!("gh/{name}.json"), &answer.to_string());
    }
    live
}

/// lantern-cove on Bitbucket, its pull request 31 with threads, a conversation and my drafts.
pub fn on_bitbucket() -> Live {
    let live = Live::new();
    let project = live.home.join("code/lantern-cove");
    let origin = "https://bitbucket.org/kelp/lantern-cove.git";
    live.git(&project, &["remote", "add", "origin", origin]);
    live.tool(
        "twg",
        r#"case "$*" in
  'whoami '*) echo '{"data": {"accountId": "m1"}}' ;;
  'bitbucket pull-requests get 31 --comments --statuses --repo kelp/lantern-cove '*) cat "$HOME/pr.json" ;;
  'bitbucket pull-requests diffstat 31 '*) echo '[]' ;;
  'bitbucket pull-requests get 31 --statuses --repo kelp/lantern-cove '*) cat "$HOME/pr.json" ;;
  'bitbucket pull-requests conflicts 31 '*) cat "$HOME/conflicts.json" ;;
  'bitbucket pull-requests mergeability 31 '*) cat "$HOME/mergeability.json" ;;
  'bitbucket branch query --query=main '*) cat "$HOME/branches.json" ;;
  'bitbucket pull-requests merge '*) echo "$*" >> "$HOME/twg-wrote"; echo '{"task_status": "SUCCESS"}' ;;
  'bitbucket pull-requests comment resolve '*) echo "$*" >> "$HOME/twg-wrote"; echo '{"id": 1, "status": "resolved"}' ;;
  'bitbucket pull-requests comment reopen '*) echo "$*" >> "$HOME/twg-wrote"; echo '{"id": 1, "status": "reopened"}' ;;
  'bitbucket pull-requests comment get 31 --comment=1 '*) echo '{"id": 1, "inline": {"path": "src/tide.rs", "to": 7}, "pending": false}' ;;
  'bitbucket pull-requests comment get 31 --comment=2 '*) echo '{"id": 2, "inline": {"path": "src/tide.rs", "to": 7}, "parent": {"id": 1}}' ;;
  'bitbucket pull-requests comment get 31 --comment=99 '*) echo 'Error: Resource not found. Check that the resource exists.' >&2; exit 1 ;;
  'bitbucket pull-requests get 31 --repo kelp/lantern-cove '*) cat "$HOME/head.json" ;;
  'bitbucket pull-requests get 32 --repo kelp/lantern-cove '*) echo '{"source": {"commit": {"hash": "4b825dc"}, "repository": null}}' ;;
  'bitbucket repo file src/tide.rs --ref 4b825dc --repo rosa/lantern-cove '*) echo '{"content": "ring();"}' ;;
  'bitbucket repo file logo.png '*) printf '{"content": "PNG\\u%04d"}' 0 ;;
  'bitbucket repo file gone.rs '*) echo 'Error: Resource not found. Check that the resource exists.' >&2; exit 1 ;;
  'bitbucket pull-requests comment create '*'--line=900 '*) echo 'inline.to: not in the diff' >&2; exit 1 ;;
  'bitbucket pull-requests comment create '*'--line=901 '*) echo 'Not signed in: run twg login' >&2; exit 1 ;;
  'bitbucket pull-requests comment get 31 '*) echo '{"pending": true}' ;;
  'bitbucket pull-requests approve 31 '*) [ ! -e "$HOME/no-approval" ] || { echo 'You cannot approve' >&2; exit 1; }; echo "$*" >> "$HOME/twg-wrote"; echo '{"ok": true}' ;;
  'bitbucket pull-requests request-changes 31 '*) echo "$*" >> "$HOME/twg-wrote"; echo '{"ok": true}' ;;
  'bitbucket pull-requests comment create '*) echo "$*" >> "$HOME/twg-wrote"; cat "$HOME/made.json" ;;
  'bitbucket pull-requests comment delete '*) echo "$*" >> "$HOME/twg-wrote"; echo '{"deleted": true}' ;;
  *) echo "fake twg: refused $*" >&2; exit 97 ;;
esac
"#,
    );
    let who = |id: &str, name: &str| json!({"uuid": format!("{{{id}}}"), "account_id": id, "display_name": name});
    let (me, rosa, ann) = (
        who("m1", "Me Kelp"),
        who("r1", "Rosa Tide"),
        who("a1", "Ann Reef"),
    );
    let comment = |id: u32, user: &Value, more: Value| {
        let mut c = json!({"id": id, "user": user, "content": {"raw": format!("words {id}")},
            "created_on": format!("2026-01-02T09:{id:02}:00Z"), "deleted": false, "pending": false});
        let more = more.as_object().unwrap().clone();
        c.as_object_mut().unwrap().extend(more);
        c
    };
    let tide = |lines: Value| {
        let mut inline = json!({"path": "src/tide.rs"});
        let lines = lines.as_object().unwrap().clone();
        inline.as_object_mut().unwrap().extend(lines);
        inline
    };
    let removed = tide(json!({"from": 9, "to": null, "start_from": 7, "outdated": true}));
    let pr = json!({
        "id": 31, "title": "Tide alarms", "state": "OPEN", "updated_on": "2026-01-02T09:00:00Z",
        "links": {"html": {"href": "https://bitbucket.org/kelp/lantern-cove/pull-requests/31"}},
        "source": {"branch": {"name": "feat/tide"}, "commit": {"hash": "4b825dc642cb"}}, "destination": {"branch": {"name": "main"}},
        "author": rosa, "reviewers": [me], "participants": [], "_commits": [], "_statuses": [],
        "_comments": [
            comment(1, &me, json!({"inline": tide(json!({"to": 7}))})),
            comment(2, &ann, json!({"parent": {"id": 1}})),
            comment(3, &rosa, json!({"parent": {"id": 2}})),
            comment(4, &ann, json!({"inline": removed, "resolution": {"type": "comment_resolution"}})),
            comment(5, &ann, json!({"inline": tide(json!({"to": 3})), "deleted": true})),
            comment(6, &me, json!({"parent": {"id": 5}})),
            comment(7, &ann, json!({})),
            comment(8, &rosa, json!({"parent": {"id": 7}})),
            comment(20, &me, json!({"pending": true, "inline": tide(json!({"from": 9, "to": null, "start_from": 7}))})),
            comment(21, &me, json!({"pending": true, "inline": tide(json!({"to": 5}))})),
            comment(22, &me, json!({"pending": true, "parent": {"id": 21}, "inline": tide(json!({"to": 5}))})),
            comment(23, &ann, json!({"pending": true, "inline": tide(json!({"to": 5}))}))],
    });
    live.write("pr.json", &pr.to_string());
    live.write("conflicts.json", r#"[{"path": "src/tide.rs"}]"#);
    let head = json!({"source": {"commit": {"hash": "4b825dc"}, "repository": {"full_name": "rosa/lantern-cove"}}});
    live.write("head.json", &head.to_string());
    let may =
        json!([{"type": "current_user_permission_check", "status": "PASSED", "blocking": false}]);
    live.write("mergeability.json", &may.to_string());
    // Found by part of its name, so another one comes first.
    let branches = json!([
        {"name": "maintenance", "merge_strategies": ["squash"], "default_merge_strategy": "squash"},
        {"name": "main", "merge_strategies": ["merge_commit", "squash", "fast_forward", "rebase_merge"],
         "default_merge_strategy": "merge_commit"}]);
    live.write("branches.json", &branches.to_string());
    let made = comment(
        40,
        &me,
        json!({"pending": true, "inline": tide(json!({"to": 5}))}),
    );
    live.write("made.json", &made.to_string());
    live
}

/// Puts `cases` of a shell `case "$*"` before those of the fake `tool`.
pub fn also(live: &Live, tool: &str, cases: &str) {
    let rest = format!("{tool}-rest");
    let body = std::fs::read_to_string(super::script_body(&live.bin.join(tool))).unwrap();
    live.tool(&rest, &body);
    let rest = live.bin.join(rest);
    let rest = rest.display();
    live.tool(
        tool,
        &format!("case \"$*\" in\n{cases}\nesac\nexec '{rest}' \"$@\"\n"),
    );
}
