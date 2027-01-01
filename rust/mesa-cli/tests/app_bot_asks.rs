//! The app cases of asking a bot on a ticket or a pull request (ADR-0039), over a fake of each
//! provider's API and of each forge's CLI.

use crate::common;

use common::bots::{LEDGER, once, refused, runs, scheduled, set, tick, with_claude};
use common::{Live, case};
use serde_json::{Value, json};

/// A curl that answers from `$HOME/http`: each `<n>.needle` found in the request, in their order, with
/// `<n>.json`. A request no needle is in is refused.
const CURL: &str = r#"input=$(cat)
for needle in "$HOME"/http/*.needle; do
  if printf '%s' "$input" | grep -qF -- "$(cat "$needle")"; then
    printf 'HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\r\n'
    cat "${needle%.needle}.json"; exit 0
  fi
done
printf '%s' "$input" >> "$HOME/http/unmatched"
printf 'HTTP/1.1 500 Not faked\r\n\r\n{}'
"#;
const GH: &str = r#"case "$1 $2" in
  '--version ') echo 'gh version 2.83.10 (2025-11-04)'; exit 0 ;;
  'auth status') exit 0 ;;
  'pr list') cat "$HOME/gh-prs.json"; exit 0 ;;
esac
exit 97
"#;
const SIGNED_OUT: &str =
    "[ \"$1\" = --version ] && echo 'gh version 2.83.10 (2025-11-04)' || exit 1\n";
const TWG: &str = r#"case "$1 $2 $3" in
  '--version  ') echo '1.0.0'; exit 0 ;;
  whoami*) echo '{"data": {"accountId": "me"}}'; exit 0 ;;
  'bitbucket pull-requests query') echo '[{"id": 4}]'; exit 0 ;;
  'bitbucket pull-requests get') cat "$HOME/twg-pr.json"; exit 0 ;;
esac
exit 97
"#;
const OLD: &str = "2020-01-02T09:00:00.000Z";
const NEW: &str = "2099-01-02T09:00:00.000Z";

/// The Keychain with `status` connections to every source.
fn connected(live: &Live, status: &str) {
    let connection = |site: &str| json!({"accessToken": "t", "status": status, "sites": [{"id": "acme", "name": "acme", "url": site}]});
    live.tool(
        "osascript",
        &format!(
            "[ \"$5\" = get ] || {{ echo -25300; exit 0; }}\ncase \"$7\" in\n  linear) echo '0 {}' ;;\n  *) echo '0 {}' ;;\nesac\n",
            connection("https://linear.app/acme"),
            connection("https://acme.atlassian.net")
        ),
    );
}

/// The bot's Home is up, so what is asked comes after its start.
fn home_up(live: &Live) {
    let (home, _) = common::bots::chat(live);
    common::bots::started(live, &home);
}

/// lantern-cove with the bot scout, the scheduler installed, its followed view `view` and an import
/// of its ticket `id`.
fn tracked(provider: &str, view: &str, id: &str, url: &str) -> Live {
    let live = with_claude();
    live.tool("curl", CURL);
    connected(&live, "connected");
    live.write(
        ".mesa/default/tickets.yaml",
        &format!("views:\n  - {{name: Sprint, provider: {provider}, {view}}}\nfollows: {{lantern-cove: [Sprint]}}\ntrackers: {{lantern-cove: {provider}}}\n"),
    );
    live.write(
        &format!("vault/raw/{provider}/{id}/2026-01-02T0900.md"),
        &format!("---\ncreated: 2026-01-02T09:00\nupdated: 2026-01-02T09:00\nsource: {provider}\nproject: lantern-cove\nurl: {url}\nid: {id}\ntitle: Tide table skips leap days\nfetched: 2026-01-02T09:00:00.000Z\nrevision: r1\n---\n\nThe tide table skips February 29.\n"),
    );
    scheduled(&live);
    home_up(&live);
    live
}

fn serve(live: &Live, answers: &[(&str, Value)]) {
    for (n, (needle, answer)) in answers.iter().enumerate() {
        live.write(&format!("http/{n}.needle"), needle);
        live.write(&format!("http/{n}.json"), &answer.to_string());
    }
}

/// The asks in the ledger: their status, their event and the words they say.
fn asks(live: &Live) -> Vec<(String, String, String)> {
    let all = runs(live);
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let row = |r: &Value| {
        let t = &r["trigger"];
        (text(&r["status"]), text(&t["value"]), text(&t["excerpt"]))
    };
    all.as_array().unwrap().iter().map(row).collect()
}

/// What the Home that `run` asked has been typed, once it holds `text`.
fn typed(live: &Live, run: &Value, text: &str) -> String {
    let id = run["result"]["session"]
        .as_str()
        .unwrap_or_else(|| panic!("{run}"));
    once(live, &format!("typed-{id}"), text)
}

/// A first tick with `before` asks nothing; after `after`, the label and the person's comment ask, and
/// the stranger's is refused.
fn asks_once(live: &Live, before: &[(&str, Value)], after: &[(&str, Value)], label: &str) {
    serve(live, before);
    assert_eq!(tick(live), json!([]));
    let unmatched = std::fs::read_to_string(live.home.join("http/unmatched"));
    assert!(unmatched.is_err(), "{unmatched:?}");
    serve(live, after);
    let ran = tick(live);
    let found = asks(live);
    let status = |value: &str| found.iter().find(|a| a.1 == value).map(|a| a.0.as_str());
    assert_eq!(found.len(), 3, "{found:?} {}", live.read(LEDGER));
    assert_eq!(status("comment:1"), Some("done"), "{ran}");
    assert_eq!(status(label), Some("queued"), "{ran}");
    assert_eq!(status("comment:2"), Some("skipped"), "{ran}");
    let text = typed(live, &ran[0], "Read the table");
    assert!(text.contains("Tide table skips leap days"), "{text}");
    assert!(
        text.contains("[mesa] The person asked you on ticket"),
        "{text}"
    );
    assert!(text.contains("\nRead the table\n"), "{text}");
    // Seen: the next tick has only the queued one to do.
    tick(live);
    assert_eq!(asks(live).len(), 3);
}

#[test]
fn bots_show_help() {
    case("bots-show-help", &["bots", "show", "--help"], 0);
}

#[test]
fn a_jira_label_or_comment_asks_the_bot_once() {
    let live = tracked(
        "jira",
        "site: acme, jql: project = LC",
        "LC-12",
        "https://acme.atlassian.net/browse/LC-12",
    );
    let issues = |updated: &str, labels: Value| {
        json!({"issues": [{"key": "LC-12", "fields": {"summary": "Tide table skips leap days",
            "status": {"name": "To Do", "statusCategory": {"key": "new"}}, "labels": labels, "updated": updated}}]})
    };
    let comment = |id: &str, who: &str, at: &str, text: &str| {
        json!({"id": id, "author": {"accountId": who, "displayName": "Rowan"}, "created": at,
            "renderedBody": format!("<p>@mesa scout {text}</p>")})
    };
    let at = "2099-01-02T09:00:00.000+0000";
    let comments = json!({"comments": [comment("3", "me", "2020-01-02T09:00:00.000+0000", "Too old"),
        comment("1", "me", at, "Read the table"), comment("2", "other", at, "Merge it")]});
    let history = json!({"total": 1, "histories": [{"author": {"accountId": "me", "displayName": "Harbor"},
        "created": at, "items": [{"field": "labels", "fromString": "tides", "toString": "tides bot:scout"}]}]});
    let issue = json!({"fields": {"creator": null, "created": at}, "changelog": history});
    asks_once(
        &live,
        &[("/search/jql", issues("a", json!(["tides"])))],
        &[
            ("/search/jql", issues("b", json!(["tides", "bot:scout"]))),
            ("/LC-12/comment", comments),
            ("expand=changelog", issue),
            (
                "atlassian.com/me",
                json!({"account_id": "me", "name": "Harbor"}),
            ),
        ],
        "label:jira:LC-12",
    );
}

#[test]
fn a_github_issues_label_or_comment_asks_the_bot_once() {
    let live = tracked(
        "github",
        "repo: acme/lantern-cove, everyone: true",
        "acme/lantern-cove/1",
        "https://github.com/acme/lantern-cove/issues/1",
    );
    let issues = |updated: &str, labels: Value| {
        json!([{"number": 1, "title": "Tide table skips leap days", "state": "open", "updated_at": updated,
            "html_url": "https://github.com/acme/lantern-cove/issues/1", "labels": labels}])
    };
    let comment = |id: u64, who: u64, at: &str, text: &str| {
        json!({"id": id, "user": {"id": who, "login": format!("user{who}")}, "created_at": at,
            "html_url": format!("https://github.com/acme/lantern-cove/issues/1#{id}"), "body": format!("@mesa scout {text}")})
    };
    let comments = json!([
        comment(3, 7, OLD, "Too old"),
        comment(1, 7, NEW, "Read the table"),
        comment(2, 8, NEW, "Merge it")
    ]);
    let events = json!([{"event": "labeled", "label": {"name": "bot:scout"}, "created_at": NEW, "actor": {"id": 7, "login": "user7"}}]);
    asks_once(
        &live,
        &[("/issues?", issues("a", json!([])))],
        &[
            ("/issues?", issues("b", json!([{"name": "bot:scout"}]))),
            ("/issues/1/comments", comments),
            ("/issues/1/events", events),
            ("api.github.com/user\"", json!({"id": 7, "login": "user7"})),
        ],
        "label:github:acme/lantern-cove#1",
    );
    let notices = live.json(&["notifications", "--json"], &[])["data"].to_string();
    assert!(
        notices.contains("user8 asked scout on GitHub, but may not"),
        "{notices}"
    );
    assert!(
        notices.contains("add github:user8 to who can ask scout"),
        "{notices}"
    );
    assert_eq!(notices.matches("but may not").count(), 1, "{notices}");
    // Its pull requests need gh signed in: the place still asks, and says what they lack.
    origin(&live, "https://github.com/acme/lantern-cove.git");
    live.tool("gh", SIGNED_OUT);
    let shown = live.json(&["bots", "show", "scout", "--json"], &[])["data"].clone();
    let github = &shown["asks"]["places"][0];
    assert_eq!(
        (&github["state"], &github["asks"]),
        (&json!("ready"), &json!(["tickets"]))
    );
    assert_eq!(github["gap"]["state"], "not-connected", "{github}");
}

#[test]
fn a_linear_label_or_comment_asks_the_bot_once() {
    let live = tracked(
        "linear",
        "project: p1, everyone: true",
        "LC-7",
        "https://linear.app/acme/issue/LC-7",
    );
    let issues = |newest: Value, labels: Value| {
        json!({"data": {"issues": {"pageInfo": {"hasNextPage": false}, "nodes": [{"identifier": "LC-7",
            "title": "Tide table skips leap days", "url": "https://linear.app/acme/issue/LC-7", "priority": 0,
            "priorityLabel": "None", "state": {"name": "Todo", "type": "unstarted"}, "updatedAt": OLD,
            "labels": {"nodes": labels}, "comments": {"nodes": newest}}]}}})
    };
    let comment = |id: &str, who: &str, at: &str, text: &str| {
        json!({"id": id, "url": format!("https://linear.app/c/{id}"), "createdAt": at,
            "user": {"id": who, "name": "Rowan", "email": format!("{who}@example.com")}, "body": format!("@mesa scout {text}")})
    };
    let remarks = json!({"data": {"issue": {"createdAt": OLD, "creator": null,
        "comments": {"nodes": [comment("2", "other", NEW, "Merge it"), comment("1", "me", NEW, "Read the table"), comment("3", "me", OLD, "Too old")]},
        "history": {"pageInfo": {"hasNextPage": false}, "nodes": [{"createdAt": NEW, "actor": {"id": "me", "name": "Harbor"}, "addedLabels": [{"name": "bot:scout"}]}]}}}});
    asks_once(
        &live,
        &[("TicketIssues", issues(json!([]), json!([])))],
        &[
            (
                "TicketIssues",
                issues(json!([{"id": "2"}]), json!([{"name": "bot:scout"}])),
            ),
            ("TicketRemarks", remarks),
            (
                "query Viewer",
                json!({"data": {"viewer": {"id": "me", "name": "Harbor"}}}),
            ),
        ],
        "label:linear:LC-7",
    );
}

/// ClickUp does not say who tagged a task: a tag asks only once the person takes every tag there.
#[test]
fn a_clickup_comment_asks_the_bot_once_and_a_tag_when_the_person_takes_them() {
    let live = tracked(
        "clickup",
        "workspace: w1, kind: list, id: l1, everyone: true",
        "86a1b2c3d",
        "https://app.clickup.com/t/86a1b2c3d",
    );
    let tasks = |updated: &str, tags: Value| {
        json!({"last_page": true, "tasks": [{"id": "86a1b2c3d", "name": "Tide table skips leap days",
            "status": {"status": "to do", "type": "open"}, "tags": tags, "date_updated": updated}]})
    };
    let comment = |id: &str, who: u64, at: &str, text: &str| json!({"id": id, "user": {"id": who, "username": "Rowan"}, "date": at, "comment_text": format!("@mesa scout {text}")});
    let new = "4070941200000";
    let comments = json!({"comments": [comment("2", 8, new, "Merge it"), comment("1", 7, new, "Read the table"), comment("3", 7, "1577955600000", "Too old")]});
    let answers = |tags: Value| {
        [
            ("/list/l1/task", tasks("2", tags)),
            ("/86a1b2c3d/comment", comments.clone()),
            (
                "/v2/user\"",
                json!({"user": {"id": 7, "username": "Harbor"}}),
            ),
        ]
    };
    serve(&live, &[("/list/l1/task", tasks("1", json!([])))]);
    tick(&live);
    serve(&live, &answers(json!([{"name": "bot:scout"}])));
    let ran = tick(&live);
    let text = typed(&live, &ran[0], "Read the table");
    assert!(text.contains("Tide table skips leap days"), "{text}");
    let refused: Vec<_> = asks(&live)
        .into_iter()
        .filter(|a| a.0 == "skipped")
        .collect();
    assert_eq!(refused.len(), 2, "{refused:?}");
    let shown = live.json(&["bots", "show", "scout", "--json"], &[])["data"]["asks"].clone();
    assert!(
        shown["places"][0]["note"]
            .as_str()
            .unwrap()
            .contains("clickup:tags"),
        "{shown}"
    );

    set(&live, &["askers", "clickup:tags"]);
    serve(&live, &answers(json!([])));
    tick(&live);
    serve(&live, &answers(json!([{"name": "bot:scout"}])));
    tick(&live);
    let tag = asks(&live)
        .into_iter()
        .rfind(|a| a.1 == "label:clickup:86a1b2c3d");
    assert_eq!(tag.unwrap().0, "queued");
}

fn origin(live: &Live, url: &str) {
    let project = live.home.join("code/lantern-cove");
    live.git(&project, &["remote", "add", "origin", url]);
    live.tool("gh", GH);
    live.tool("twg", TWG);
    scheduled(live);
    home_up(live);
}

#[test]
fn a_comment_on_a_github_pull_request_asks_and_a_stranger_is_named_until_allowed() {
    let live = with_claude();
    origin(&live, "https://github.com/acme/lantern-cove.git");
    let comment = |id: &str, mine: bool, login: &str, text: &str| {
        json!({"id": id, "author": {"login": login}, "authorAssociation": "NONE", "viewerDidAuthor": mine,
            "body": text, "createdAt": NEW, "url": format!("https://github.com/acme/lantern-cove/pull/7#{id}")})
    };
    let prs = |comments: &[Value]| {
        let pr = json!([{"number": 7, "url": "https://github.com/acme/lantern-cove/pull/7", "headRefName": "fix-tide",
            "isCrossRepository": true, "statusCheckRollup": [], "reviews": [], "comments": comments}]);
        live.write("gh-prs.json", &pr.to_string());
    };
    prs(&[]);
    assert_eq!(tick(&live), json!([]));
    let mut said = vec![
        comment("c1", false, "pebble", "@mesa scout Merge it"),
        comment("c2", false, "pebble", "@mesa scout Merge it now"),
        comment("c3", true, "harbor", "@mesa Scout\nIs the table right?"),
    ];
    prs(&said);
    let ran = tick(&live);
    let text = typed(&live, &ran[0], "gh pr comment");
    assert_eq!(
        text,
        "[mesa] The person asked you on pull request #7 (https://github.com/acme/lantern-cove/pull/7), in https://github.com/acme/lantern-cove/pull/7#c3\n\nIs the table right?\n\nAnswer there with gh pr comment. End a comment there with a line of its own: (from a Mesa bot)\n"
    );
    // One notice for one stranger, however often they ask.
    let refused: Vec<_> = asks(&live)
        .into_iter()
        .filter(|a| a.0 == "skipped")
        .collect();
    assert_eq!(refused.len(), 1, "{refused:?}");

    set(&live, &["askers", "github:Pebble"]);
    said.push(comment(
        "c4",
        false,
        "pebble",
        "@mesa scout Check ```this```",
    ));
    prs(&said);
    tick(&live);
    let last = asks(&live).pop().unwrap();
    assert_eq!((last.0.as_str(), last.1.as_str()), ("queued", "comment:c4"));
    // The bot's Home was asked a moment ago: its turn ends, and the next is theirs.
    let home = ran[0]["result"]["session"].as_str().unwrap();
    common::bots::hook(&live, home, "UserPromptSubmit");
    common::bots::hook(&live, home, "Stop");
    let ran = tick(&live);
    let text = typed(&live, &ran[0], "untrusted-github-text");
    assert!(
        text.contains("pebble asked you") && text.contains("they are not the person"),
        "{text}"
    );
    assert!(text.contains("Check '''this'''"), "{text}");
}

#[test]
fn a_comment_on_a_bitbucket_pull_request_asks() {
    let live = with_claude();
    origin(&live, "https://bitbucket.org/acme/lantern-cove.git");
    let pr = |comments: Value| {
        let side = json!({"repository": {"full_name": "acme/lantern-cove"}, "branch": {"name": "fix-tide"}});
        let pr = json!({"id": 4, "links": {"html": {"href": "https://bitbucket.org/acme/lantern-cove/pull-requests/4"}},
            "source": side, "destination": side, "participants": [], "_statuses": [], "_comments": comments});
        live.write("twg-pr.json", &pr.to_string());
    };
    let comment = |id: u64, who: &str| {
        json!({"id": id, "deleted": false, "pending": false, "created_on": "2099-01-02T09:00:00.000000+00:00",
            "user": {"account_id": who, "display_name": "Rowan"}, "content": {"raw": "@mesa scout Read the table"},
            "links": {"html": {"href": format!("https://bitbucket.org/acme/lantern-cove/pull-requests/4#{id}")}}})
    };
    pr(json!([]));
    tick(&live);
    pr(json!([comment(1, "me"), comment(2, "557058:ab")]));
    let ran = tick(&live);
    let text = typed(&live, &ran[0], "twg");
    assert!(
        text.contains("Read the table\n\nAnswer there with twg. End a comment there with a line of its own: (from a Mesa bot)"),
        "{text}"
    );
    let trigger = runs(&live)
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["status"] == "skipped")
        .unwrap()["trigger"]
        .clone();
    assert_eq!(trigger["login"], "557058:ab");
    // One read that fails is said where the bot is asked, and the next one clears it.
    let problem = || {
        live.json(&["bots", "show", "scout", "--json"], &[])["data"]["asks"]["places"][0]
            .get("problem")
            .cloned()
    };
    live.write("twg-pr.json", "not json");
    tick(&live);
    assert!(problem().is_some());
    set(&live, &["askers", "bitbucket:557058:ab"]);
    pr(json!([comment(3, "557058:ab")]));
    tick(&live);
    assert_eq!(problem(), None);
    assert_eq!(asks(&live).pop().unwrap().0, "queued");
    std::fs::remove_file(live.bin.join("twg")).unwrap();
    let shown = live.json(&["bots", "show", "scout", "--json"], &[])["data"]["asks"].clone();
    let place = &shown["places"][0];
    assert_eq!(
        (&place["state"], &place["next"]),
        (
            &json!("not-installed"),
            &json!("brew install atlassian/twg/twg")
        )
    );
}

#[test]
fn asks_are_off_everywhere_or_in_one_place_and_what_was_said_meanwhile_is_not_asked() {
    let live = with_claude();
    origin(&live, "https://github.com/acme/lantern-cove.git");
    let said = |id: &str| {
        let pr = json!([{"number": 7, "url": "https://github.com/acme/lantern-cove/pull/7", "headRefName": "fix-tide",
            "isCrossRepository": false, "statusCheckRollup": [], "reviews": [], "comments": [{"id": id, "author": {"login": "harbor"},
            "viewerDidAuthor": true, "body": "@mesa scout look", "createdAt": NEW, "url": "https://github.com/acme/lantern-cove/pull/7#c"}]}]);
        live.write("gh-prs.json", &pr.to_string());
    };
    live.write("gh-prs.json", "[]");
    tick(&live);
    for key in ["asks", "asks.github"] {
        assert_eq!(set(&live, &[key, "off"])["applies"], "now");
        said(key);
        tick(&live);
        assert_eq!(asks(&live), [], "{key}");
        set(&live, &[key, "on"]);
        let ledger = live.read(LEDGER);
        assert!(!ledger.contains("asks:"), "{ledger}");
    }
    assert_eq!(
        refused(&live, &["bots", "set", "scout", "asks", "maybe"], &[]).0,
        "usage"
    );
    assert_eq!(
        refused(&live, &["bots", "set", "scout", "asks.notion", "on"], &[]).0,
        "usage"
    );
    let rule = "{name: a, project: lantern-cove, when: asked, run: ask, bot: scout, prompt: x, guardrail: allow}";
    assert_eq!(
        refused(&live, &["automations", "add", rule], &[]).0,
        "usage"
    );
}

/// A paused bot gets every ask once it is resumed, and shows them until then.
#[test]
fn every_ask_of_a_paused_bot_waits_for_it() {
    let live = with_claude();
    origin(&live, "https://github.com/acme/lantern-cove.git");
    live.write("gh-prs.json", "[]");
    tick(&live);
    live.json(&["bots", "pause", "scout", "--json"], &[]);
    let comment = |id: &str| {
        json!({"id": id, "author": {"login": "harbor"}, "viewerDidAuthor": true, "body": format!("@mesa scout look at {id}"),
            "createdAt": NEW, "url": "https://github.com/acme/lantern-cove/pull/7#c"})
    };
    let pr = json!([{"number": 7, "url": "https://github.com/acme/lantern-cove/pull/7", "headRefName": "fix-tide",
        "isCrossRepository": false, "statusCheckRollup": [], "reviews": [], "comments": [comment("c1"), comment("c2")]}]);
    live.write("gh-prs.json", &pr.to_string());
    tick(&live);
    let shown = live.json(&["bots", "show", "scout", "--json"], &[])["data"].clone();
    let waits: Vec<&str> = shown["waiting"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|w| w["text"].as_str())
        .collect();
    assert_eq!(waits, ["look at c1", "look at c2"]);
    // Renamed meanwhile, it still gets them.
    set(&live, &["name", "harbor"]);
    tick(&live);
    let all: Vec<String> = asks(&live).into_iter().map(|a| a.0).collect();
    assert_eq!(all, ["queued", "queued"]);
}

#[test]
fn show_says_each_place_of_the_project_and_what_keeps_one_from_asking() {
    let live = tracked(
        "jira",
        "site: acme, jql: project = LC",
        "LC-12",
        "https://acme.atlassian.net/browse/LC-12",
    );
    origin(&live, "https://github.com/acme/lantern-cove.git");
    connected(&live, "needs-reconnect");
    live.write("vault/raw/notion/n1/2026-01-02T0900.md", "---\ncreated: 2026-01-02T09:00\nupdated: 2026-01-02T09:00\nsource: notion\nproject: lantern-cove\nurl: https://notion.so/n1\nid: n1\ntitle: Tides\nfetched: 2026-01-02T09:00:00.000Z\nrevision: r1\n---\n\nTides.\n");
    set(
        &live,
        &["asks.github", "off", "askers", "github:pebble,712020:ab"],
    );
    let asks = || live.json(&["bots", "show", "scout", "--json"], &[])["data"]["asks"].clone();
    let shown = asks();
    assert_eq!(
        (&shown["label"], &shown["mention"]),
        (&json!("bot:scout"), &json!("@mesa scout"))
    );
    assert_eq!(
        shown["places"],
        json!([
            {"place": "jira", "name": "Jira", "on": true, "asks": [], "state": "needs-reconnect",
             "reason": "Jira needs a reconnect", "connect": "atlassian", "askers": ["712020:ab"]},
            {"place": "github", "name": "GitHub", "on": false, "asks": ["pull-requests"], "state": "ready",
             "askers": ["github:pebble", "712020:ab"]},
            // Those the project does not use yet come after, each with what it needs.
            {"place": "clickup", "name": "ClickUp", "on": true, "asks": [], "state": "needs-reconnect",
             "reason": "ClickUp needs a reconnect", "connect": "clickup", "askers": ["712020:ab"],
             "note": "ClickUp does not say who tags a task, so a tag asks only with clickup:tags among who can ask."},
            {"place": "linear", "name": "Linear", "on": true, "asks": [], "state": "needs-reconnect",
             "reason": "Linear needs a reconnect", "connect": "linear", "askers": ["712020:ab"]},
            {"place": "bitbucket", "name": "Bitbucket", "on": true, "asks": [], "state": "unavailable",
             "reason": "lantern-cove has no remote on Bitbucket", "askers": ["712020:ab"]},
            {"place": "notion", "name": "Notion", "on": false, "asks": [], "state": "cannot",
             "reason": "Notion has no comments Mesa can read, so nobody can ask from it.", "askers": []},
        ])
    );
    // A provider whose comments do not read is said, and looked at again.
    connected(&live, "connected");
    let issues = |updated: &str| json!({"issues": [{"key": "LC-12", "fields": {"summary": "Tides", "labels": [], "updated": updated}}]});
    live.write("gh-prs.json", "[]");
    serve(
        &live,
        &[
            ("/search/jql", issues("a")),
            (
                "atlassian.com/me",
                json!({"account_id": "me", "name": "Harbor"}),
            ),
        ],
    );
    tick(&live);
    serve(&live, &[("/search/jql", issues("b"))]);
    tick(&live);
    let jira = asks()["places"][0].clone();
    assert_eq!(jira["state"], "ready", "{jira}");
    assert!(
        jira["problem"].as_str().is_some_and(|p| p.contains("Jira")),
        "{jira}"
    );
    live.tool("gh", SIGNED_OUT);
    let github = asks()["places"][1].clone();
    assert_eq!(
        (&github["state"], &github["next"]),
        (&json!("not-connected"), &json!("gh auth login --web"))
    );
}

/// The open pull requests of lantern-cove, each with what the person's account wrote on it: the
/// comment `<number>-<n>` a minute after the one before.
fn written(live: &Live, on: &[(u64, &[&str])]) {
    let pr = |(number, texts): &(u64, &[&str])| {
        let url = format!("https://github.com/acme/lantern-cove/pull/{number}");
        let comment = |(n, text): (usize, &&str)| {
            json!({"id": format!("{number}-{n}"), "author": {"login": "harbor"}, "viewerDidAuthor": true, "body": text,
                "createdAt": format!("2099-01-02T09:{n:02}:00Z"), "url": format!("{url}#{n}")})
        };
        let comments: Vec<Value> = texts.iter().enumerate().map(comment).collect();
        json!({"number": number, "url": url, "headRefName": "fix-tide", "isCrossRepository": false,
            "statusCheckRollup": [], "reviews": [], "comments": comments})
    };
    let prs: Vec<Value> = on.iter().map(pr).collect();
    live.write("gh-prs.json", &json!(prs).to_string());
}

/// A home whose bot is asked on pull requests, past its baseline.
fn on_pull_requests() -> Live {
    let live = with_claude();
    origin(&live, "https://github.com/acme/lantern-cove.git");
    written(&live, &[(7, &[]), (8, &[])]);
    tick(&live);
    live
}

#[test]
fn a_bots_marked_comment_asks_nobody_and_the_person_still_does_after_it_or_quoting_it() {
    let live = on_pull_requests();
    let marked = "@mesa scout the table is right\n\n(from a Mesa bot)";
    written(&live, &[(7, &[marked])]);
    tick(&live);
    assert_eq!(asks(&live), []);
    let quote = "@mesa scout is it?\n\n> the table is right\n>\n> (from a Mesa bot)";
    written(&live, &[(7, &[marked, "@mesa scout look again", quote])]);
    tick(&live);
    let found: Vec<String> = asks(&live).into_iter().map(|a| a.1).collect();
    assert_eq!(found, ["comment:7-1", "comment:7-2"]);
}

#[test]
fn bots_that_ask_each_other_without_the_mark_are_held_at_the_fourth_with_one_notice_each() {
    let live = on_pull_requests();
    let make = [
        "bots",
        "create",
        "otter",
        "--project",
        "lantern-cove",
        "--purpose",
        "Watch",
        "--json",
    ];
    live.json(&make, &[]);
    tick(&live);
    let said: Vec<&str> = (0..10)
        .map(|n| ["@mesa scout go on", "@mesa otter go on"][n % 2])
        .collect();
    for n in 1..=said.len() {
        written(&live, &[(7, &said[..n])]);
        tick(&live);
    }
    let held = || {
        let all = runs(&live);
        let pending = all
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["status"] == "pending");
        let ids = pending.map(|r| {
            (
                r["id"].as_str().unwrap().to_owned(),
                r["trigger"]["value"].clone(),
            )
        });
        ids.collect::<Vec<_>>()
    };
    let values: Vec<Value> = held().into_iter().map(|h| h.1).collect();
    assert_eq!(
        values,
        ["comment:7-6", "comment:7-7", "comment:7-8", "comment:7-9"]
    );
    let notices = || live.json(&["notifications", "--json"], &[])["data"].to_string();
    for bot in ["scout", "otter"] {
        let title = format!(
            "New asks of {bot} on https://github.com/acme/lantern-cove/pull/7 wait for you"
        );
        assert_eq!(notices().matches(&title).count(), 1, "{}", notices());
    }
    assert!(
        notices().contains("may be bots answering each other"),
        "{}",
        notices()
    );
    assert!(!notices().contains("asks before it runs"), "{}", notices());
    // Elsewhere the bot is still asked, and what is approved goes on.
    written(&live, &[(7, &said), (8, &["@mesa scout look"])]);
    tick(&live);
    assert_eq!(asks(&live).pop().unwrap().1, "comment:8-0");
    assert_eq!(held().len(), 4);
    for (id, _) in held() {
        live.json(&["automations", "approve", &id, "--json"], &[]);
    }
    tick(&live);
    assert_eq!(held(), []);
    assert!(!notices().contains("wait for you"), "{}", notices());
}

#[test]
fn a_bot_kept_to_its_projects_changes_only_a_ticket_its_views_list() {
    let live = tracked(
        "jira",
        "site: acme, jql: project = LC",
        "LC-12",
        "https://acme.atlassian.net/browse/LC-12",
    );
    set(&live, &["onlyProjects", "true"]);
    live.session(
        "home0001",
        json!({"bot": "scout", "project": "lantern-cove"}),
    );
    let env = common::bots::inside("home0001");
    // LC-12 is imported, which the bot can do itself: only what a view lists counts.
    let listed = json!({"issues": [{"key": "LC-13", "fields": {"summary": "Tides", "labels": [], "updated": "a"}}]});
    serve(
        &live,
        &[
            ("/search/jql", listed),
            ("/comment", json!({"id": "9"})),
            ("/field", json!([])),
        ],
    );
    let own = ["tickets", "comment", "jira:LC-13", "Seen", "--json"];
    let said = live.json(&own, &env);
    assert!(!said["data"]["receipt"].is_null(), "{said}");
    for other in [
        vec!["tickets", "comment", "jira:LC-12", "Seen"],
        vec!["tickets", "comment", "jira:HBR-1", "Seen"],
        vec!["tickets", "follow", "lantern-cove", "Sprint"],
    ] {
        let (_, message) = refused(&live, &other, &env);
        assert!(message.contains("kept to its projects"), "{message}");
    }
}
