//! The app cases of `mesa tickets` (tests/cases), each run by tests/common.

use crate::common;

use common::trackers::Trackers;
use common::{Live, case, message};
use serde_json::{Value, json};

/// The ids of the tickets listed, in order.
fn ids(listed: &Value) -> Vec<&str> {
    let tickets = listed["tickets"].as_array().unwrap();
    tickets.iter().map(|t| t["id"].as_str().unwrap()).collect()
}

/// `tracker`'s entry.
fn entry<'a>(said: &'a Value, tracker: &str) -> &'a Value {
    let all = said["trackers"].as_array().unwrap();
    all.iter().find(|e| e["tracker"] == tracker).unwrap()
}

#[test]
fn tickets_of_every_tracker_with_scope_sprint_epic_and_session() {
    let live = Live::new();
    let trackers = Trackers::start(&live, None);
    live.session(
        "ab12cd34",
        json!({"gitBranch": "tide", "from": {"source": "github", "id": "tide-co/quay/12"}}),
    );
    live.tool("gh", r#"echo "$1" >> "$HOME/gh-asked"; echo '[]'"#);
    let listed = trackers.json(&live, &["tickets"]);
    assert!(!live.home.join("gh-asked").exists());
    let all = [
        "jira:HBR-1",
        "github:tide-co/quay#12",
        "clickup:8a7f",
        "linear:FRN-27",
    ];
    assert_eq!(ids(&listed), all);
    let tickets = &listed["tickets"];
    assert_eq!(
        tickets[0],
        json!({"key": "HBR-1", "summary": "Tide work HBR-1", "status": "In Review",
            "statusId": "42", "category": "indeterminate", "priority": "High", "assignee": "Mira Keel",
            "assigneeId": "me-1", "url": "https://tide.example.com/browse/HBR-1", "site": "site-1",
            "mine": true, "id": "jira:HBR-1", "provider": "jira",
            "scope": {"id": "jira:site-1/10001", "key": "HBR", "name": "Harbour", "site": "Tide"},
            "sprint": {"id": "7", "name": "Tide 7"},
            "epic": {"id": "HBR-9", "name": "Reliable tides"}, "sessions": []})
    );
    // GitHub Issues has neither a sprint nor an epic: null, whatever its milestone.
    assert_eq!(
        tickets[1]["scope"],
        json!({"id": "github:tide-co/quay", "name": "tide-co/quay"})
    );
    assert_eq!(
        [&tickets[1]["sprint"], &tickets[1]["epic"]],
        [&Value::Null; 2]
    );
    let session = &tickets[1]["sessions"][0];
    assert_eq!(
        [&session["id"], &session["project"]],
        ["ab12cd34", "lantern-cove"]
    );
    assert!(session["state"].is_string(), "{session}");
    let desk = json!({"id": "clickup:9/s1", "name": "Harbour desk", "site": "Tide"});
    assert_eq!(tickets[2]["scope"], desk);
    assert_eq!(tickets[2]["epic"], json!({"id": "l1", "name": "Berths"}));
    assert_eq!(
        tickets[3]["scope"],
        json!({"id": "linear:team-1", "key": "FRN", "name": "Docs"})
    );
    assert_eq!(tickets[3]["sprint"], json!({"id": "c9", "name": "Cycle 9"}));
    assert_eq!(tickets[3]["epic"], json!({"id": "p1", "name": "Docs 2.0"}));

    // Only Jira has more, and its cursor reads the page after.
    assert_eq!(entry(&listed, "github")["more"], false);
    assert_eq!(entry(&listed, "jira")["more"], true);
    let next = entry(&listed, "jira")["next"].as_str().unwrap();
    let after = trackers.json(&live, &["tickets", "--tracker", "jira", "--after", next]);
    assert_eq!(ids(&after), ["jira:HBR-2"]);
    assert_eq!(
        after["trackers"],
        json!([{"tracker": "jira", "more": false, "next": null}])
    );
    // Open, in a closed sprint alone and under a story: it is in no sprint and no epic now.
    let left = &after["tickets"][0];
    assert_eq!([&left["sprint"], &left["epic"]], [&Value::Null; 2]);
}

#[test]
fn tickets_filters_ask_each_tracker_for_less() {
    let live = Live::new();
    let trackers = Trackers::start(&live, None);
    live.session(
        "ab12cd34",
        json!({"from": {"source": "jira", "id": "HBR-2"}}),
    );
    // Its ticket is on the second page; a tracker with no session is not read at all.
    let listed = trackers.json(&live, &["tickets", "--with-session"]);
    assert_eq!(ids(&listed), ["jira:HBR-2"]);
    assert_eq!(entry(&listed, "jira")["more"], false);
    let asked = trackers.asked();
    assert!(
        asked.iter().all(|a| a.contains("api.atlassian.com")),
        "{asked:?}"
    );

    let sent = |args: &[&str]| {
        let listed = trackers.json(&live, args);
        assert_eq!(listed["trackers"].as_array().unwrap().len(), 1, "{args:?}");
        trackers.asked().join("\n")
    };
    let jira = sent(&["tickets", "--scope", "jira:site-1/10001"]);
    let jql = "jql=(project%20%3D%2010001)%20AND%20statusCategory%20!%3D%20Done%20ORDER%20BY%20updated%20DESC";
    assert!(jira.contains(jql), "{jira}");
    let mine = sent(&["tickets", "--tracker", "jira", "--mine"]);
    assert!(
        mine.contains("jql=assignee%20%3D%20currentUser()%20AND"),
        "{mine}"
    );
    let github = sent(&["tickets", "--scope", "github:tide-co/quay"]);
    assert!(
        github.contains("/repos/tide-co/quay/issues?state=open&sort=updated"),
        "{github}"
    );
    let github = sent(&["tickets", "--tracker", "github"]);
    assert!(
        github.contains("api.github.com/issues?state=open&filter=all"),
        "{github}"
    );
    let clickup = sent(&["tickets", "--scope", "clickup:9/s1"]);
    assert!(
        clickup.contains("/v2/team/9/task?space_ids%5B%5D=s1"),
        "{clickup}"
    );
    let linear = sent(&["tickets", "--scope", "linear:team-1"]);
    assert!(
        linear.contains(r#""filter":{"team":{"id":{"eq":"team-1"}}"#),
        "{linear}"
    );
    live.write(
        ".mesa/default/tickets.yaml",
        "views:\n  - name: Late tides\n    provider: jira\n    site: site-1\n    jql: labels = late\n    everyone: true\n",
    );
    let view = sent(&["tickets", "--view", "late tides"]);
    assert!(view.contains("jql=(labels%20%3D%20late)"), "{view}");

    let refused = |args: &[&str]| {
        let (code, out, _) = live.run(&[args, &["--json"]].concat(), "", &[]);
        assert_eq!(code, Some(2), "{args:?}: {out}");
        message(&serde_json::from_str(&out).unwrap()).to_owned()
    };
    let bad = refused(&["tickets", "--scope", "jira:site-1/1 OR 1=1"]);
    assert!(bad.contains("mesa tickets scopes"), "{bad}");
    let both = refused(&[
        "tickets",
        "--tracker",
        "linear",
        "--scope",
        "github:tide-co/quay",
    ]);
    assert!(both.contains("is in GitHub Issues, not Linear"), "{both}");
    assert!(refused(&["tickets", "--after", "{}"]).contains("--tracker"));
    assert!(refused(&["tickets", "lantern-cove", "--mine"]).contains("leave it out"));
}

#[test]
fn tickets_of_a_failing_and_a_missing_tracker_leave_the_others() {
    let live = Live::new();
    let trackers = Trackers::start(&live, Some("api.clickup.com"));
    trackers.disconnect(&live, "linear");
    let listed = trackers.json(&live, &["tickets"]);
    assert_eq!(ids(&listed), ["jira:HBR-1", "github:tide-co/quay#12"]);
    let clickup = entry(&listed, "clickup");
    assert!(
        clickup["error"].as_str().unwrap().contains("HTTP 500"),
        "{clickup}"
    );
    assert!(clickup.get("connect").is_none());
    // Nothing says it has more; its next asks again.
    assert_eq!(clickup["more"], false);
    assert_eq!(clickup["next"], r#"{"9":""}"#);
    assert_eq!(entry(&listed, "linear")["connect"], "linear");
    assert!(entry(&listed, "jira").get("error").is_none());
    let scopes = trackers.json(&live, &["tickets", "scopes"]);
    assert_eq!(
        entry(&scopes, "github")["scopes"][0]["id"],
        "github:tide-co/quay"
    );
    assert!(entry(&scopes, "clickup")["error"].is_string());
}

#[test]
fn tickets_of_one_failing_site_name_it_and_ask_for_it_again() {
    let live = Live::new();
    let trackers = Trackers::start(&live, Some("/site-2/"));
    let site =
        |id: &str, name: &str| json!({"id": id, "name": name, "url": "https://tide.example.com"});
    let sites = [site("site-1", "Tide"), site("site-2", "Reef")];
    live.write(
        "keychain/mesa.default.sources.atlassian",
        &json!({"accessToken": "tide-token", "status": "connected", "sites": sites}).to_string(),
    );
    let listed = trackers.json(&live, &["tickets", "--tracker", "jira"]);
    assert_eq!(ids(&listed), ["jira:HBR-1"]);
    let jira = entry(&listed, "jira");
    assert!(
        jira["error"].as_str().unwrap().starts_with("Reef: "),
        "{jira}"
    );
    let next: Value = serde_json::from_str(jira["next"].as_str().unwrap()).unwrap();
    assert_eq!(next, json!({"site-1": "t2", "site-2": ""}));
    let foreign = [
        "tickets",
        "--tracker",
        "jira",
        "--after",
        r#"{"site-9":"t"}"#,
    ];
    let foreign = trackers.json(&live, &foreign);
    assert!(
        entry(&foreign, "jira")["error"]
            .as_str()
            .unwrap()
            .contains("not a page")
    );
}

#[test]
fn tickets_preview_of_a_long_repo_stops_at_a_hundred() {
    let live = Live::new();
    let trackers = Trackers::start(&live, None);
    let view = [
        "tickets",
        "preview",
        "--provider",
        "github",
        "--repo",
        "tide-co/long",
        "--everyone",
    ];
    let said = trackers.json(&live, &view);
    assert_eq!([&said["count"], &said["more"]], [&json!(100), &json!(true)]);
}

#[test]
fn tickets_show_says_who_opened_it_when_and_when_it_last_changed() {
    let live = Live::new();
    let trackers = Trackers::start(&live, None);
    for (id, by, changed) in [
        ("github:tide-co/quay#12", "rowan-tide", "2026-12-01"),
        ("clickup:8a7f", "Rowan Tide", "2025-12-03"),
        ("linear:FRN-27", "Rowan Tide", "2026-12-01"),
    ] {
        let shown = trackers.json(&live, &["tickets", "show", id]);
        assert_eq!(shown["reporter"], by, "{id}: {shown}");
        let updated = shown["updated"].as_str().unwrap_or_default();
        assert!(updated.starts_with(changed), "{id}: {shown}");
        assert!(
            shown["created"].as_str().unwrap().starts_with("2025-11-30")
                || shown["created"].as_str().unwrap().starts_with("2026-11-30"),
            "{shown}"
        );
    }
}

/// Each change as its text output says it, less when.
fn told(page: &Value) -> Vec<String> {
    let changes = page["changes"].as_array().unwrap();
    let of = |c: &Value| {
        format!(
            "{}: {}",
            c["by"].as_str().unwrap_or("-"),
            c["text"].as_str().unwrap()
        )
    };
    changes.iter().map(of).collect()
}

#[test]
fn tickets_activity_of_jira_newest_first_and_the_page_before() {
    let live = Live::new();
    let trackers = Trackers::start(&live, None);
    let page = trackers.json(&live, &["tickets", "activity", "HBR-1"]);
    let said = told(&page);
    assert_eq!(
        said[..6],
        [
            "Rowan Tide: moved it from To Do to In Review",
            "Rowan Tide: assigned it to Mira Keel",
            "Rowan Tide: changed the sprint from Tide 6 to Tide 7",
            "Rowan Tide: added the label tide and removed the label pier",
            // Data is no words, and Jira's own Rank is left out.
            "Rowan Tide: changed the Berth plan",
            "Rowan Tide: changed the title from Tide work to Tide work 49",
        ]
    );
    let first = json!({"id": "h51.0", "at": "2026-12-01T10:51:00.000Z", "by": "Rowan Tide",
        "kind": "status", "from": "To Do", "to": "In Review", "text": "moved it from To Do to In Review"});
    assert_eq!(page["changes"][0], first);
    assert_eq!(page["next"], "2");
    let older = trackers.json(
        &live,
        &["tickets", "activity", "jira:HBR-1", "--after", "2"],
    );
    let last = "Rowan Tide: changed the priority from Low to High";
    assert_eq!(told(&older).last().unwrap(), last);
    assert_eq!(
        [&json!(told(&older).len()), &older["next"]],
        [&json!(2), &Value::Null]
    );
}

#[test]
fn tickets_activity_of_github_with_its_pull_request_and_an_unknown_event_left_out() {
    let live = Live::new();
    let trackers = Trackers::start(&live, None);
    let id = "github:tide-co/quay#12";
    let page = trackers.json(&live, &["tickets", "activity", id]);
    let said = [
        "rowan-tide: closed it as not planned",
        "rowan-tide: mentioned it in the pull request",
        "rowan-tide: assigned it to mira-keel",
    ];
    assert_eq!(told(&page), said);
    let pull = json!({"title": "Longer lock", "url": "https://github.com/tide-co/quay/pull/14"});
    assert_eq!(page["changes"][1]["link"], pull);
    // The page before has only a comment, so the one before that is read too.
    let older = trackers.json(&live, &["tickets", "activity", id, "--after", "2"]);
    assert_eq!(told(&older), ["rowan-tide: added the label late"]);
    assert_eq!(older["next"], Value::Null);
}

#[test]
fn tickets_activity_of_linear_and_the_page_after_its_cursor() {
    let live = Live::new();
    let trackers = Trackers::start(&live, None);
    let page = trackers.json(&live, &["tickets", "activity", "linear:FRN-27"]);
    let said = [
        "Mira Keel: moved it from Backlog to Doing",
        "Mira Keel: set the priority to High",
        "Mira Keel: added the label docs",
        "Mira Keel: set the cycle to Cycle 9",
        "GitHub: linked",
    ];
    assert_eq!(told(&page), said);
    assert_eq!(page["changes"][4]["link"]["title"], "Longer lock");
    let next = page["next"].as_str().unwrap();
    let older = trackers.json(
        &live,
        &["tickets", "activity", "linear:FRN-27", "--after", next],
    );
    assert_eq!(
        told(&older),
        ["Rowan Tide: changed the title from Changes to Changelog page"]
    );
    assert_eq!(older["next"], Value::Null);
}

#[test]
fn tickets_activity_of_clickup_is_its_time_in_each_status() {
    let live = Live::new();
    let trackers = Trackers::start(&live, None);
    let page = trackers.json(&live, &["tickets", "activity", "clickup:8a7f"]);
    assert_eq!(
        told(&page),
        ["-: In doing for 2d 3h so far", "-: In to do for 59m"]
    );
    assert!(page["note"].as_str().unwrap().contains("not who moved it"));
    let base = [("MESA_TEST_BASE_URL", trackers.base.as_str())];
    let (code, out, _) = live.run(&["tickets", "activity", "clickup:8a7f"], "", &base);
    assert_eq!(code, Some(0));
    assert!(
        out.starts_with("2025-12-03T09:00:00.000Z In doing for 2d 3h so far\n"),
        "{out}"
    );
}

#[test]
fn tickets_activity_that_fails_says_so() {
    let live = Live::new();
    let trackers = Trackers::start(&live, Some("/changelog"));
    let base = [("MESA_TEST_BASE_URL", trackers.base.as_str())];
    let run = |args: &[&str]| {
        let (code, out, _) = live.run(
            &[&["tickets", "activity"], args, &["--json"]].concat(),
            "",
            &base,
        );
        assert_ne!(code, Some(0), "{out}");
        message(&serde_json::from_str(&out).unwrap()).to_owned()
    };
    assert_eq!(
        run(&["HBR-1"]),
        "Jira issue HBR-1's history answered HTTP 500"
    );
    assert!(run(&["HBR-1", "--after", "x"]).contains("--after takes the next"));
}

#[test]
fn tickets_activity_help() {
    case(
        "tickets-activity-help",
        &["tickets", "activity", "--help"],
        0,
    );
}

#[test]
fn tickets_scopes_of_every_tracker() {
    let live = Live::new();
    let trackers = Trackers::start(&live, None);
    let said = trackers.json(&live, &["tickets", "scopes"]);
    let ids: Vec<&Value> = said["trackers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| &e["scopes"][0]["id"])
        .collect();
    assert_eq!(
        ids,
        [
            "jira:site-1/10001",
            "github:tide-co/quay",
            "clickup:9/s1",
            "linear:team-1"
        ]
    );
    let docs = trackers.json(
        &live,
        &[
            "tickets",
            "scopes",
            "--tracker",
            "linear",
            "--search",
            "doc",
        ],
    );
    assert_eq!(docs["trackers"][0]["scopes"][0]["key"], "FRN");
    let none = trackers.json(
        &live,
        &[
            "tickets",
            "scopes",
            "--tracker",
            "linear",
            "--search",
            "quay",
        ],
    );
    assert_eq!(none["trackers"][0]["scopes"], json!([]));
}

#[test]
fn tickets_scopes_in_a_scope_narrow_to_a_teams_sprint_a_cycle_or_a_list() {
    let live = Live::new();
    let trackers = Trackers::start(&live, None);
    let held = |scope: &str| {
        let said = trackers.json(&live, &["tickets", "scopes", "--in", scope]);
        assert_eq!(said["trackers"].as_array().unwrap().len(), 1, "{said}");
        let scopes = said["trackers"][0]["scopes"].as_array().unwrap().clone();
        let text = |s: &Value, k: &str| s[k].as_str().unwrap().to_owned();
        let shown = scopes
            .iter()
            .map(|s| format!("{} {}", text(s, "id"), text(s, "name")));
        shown.collect::<Vec<_>>()
    };
    // The kanban board has no sprint to list.
    let boards = held("jira:site-1/10001");
    assert_eq!(
        boards,
        ["jira:site-1/board/12 Guest", "jira:site-1/board/13 API"]
    );
    assert!(
        trackers
            .asked()
            .iter()
            .any(|a| a.contains("projectKeyOrId=10001"))
    );
    let sprints = held("jira:site-1/board/12");
    assert_eq!(
        sprints,
        [
            "jira:site-1/sprint/7 Guest 7",
            "jira:site-1/sprint/8 Guest 8"
        ]
    );
    let team = held("linear:team-1");
    assert_eq!(
        team,
        [
            "linear:team-1/cycle/current Cycle 9",
            "linear:team-1/project/p1 Docs 2.0"
        ]
    );
    let space = held("clickup:9/s1");
    assert_eq!(
        space,
        [
            "clickup:9/folder/f1 Docks",
            "clickup:9/list/l1 Berths",
            "clickup:9/list/l2 Ropes"
        ]
    );
    trackers.asked();

    for (scope, sent) in [
        ("jira:site-1/board/12", "jql=(sprint%20%3D%207)%20AND"),
        ("jira:site-1/sprint/8", "jql=(sprint%20%3D%208)%20AND"),
        (
            "linear:team-1/cycle/current",
            r#""cycle":{"id":{"eq":"c9"}}"#,
        ),
        (
            "linear:team-1/project/p1",
            r#""project":{"id":{"eq":"p1"}}"#,
        ),
        ("clickup:9/folder/f1", "project_ids%5B%5D=f1"),
        ("clickup:9/list/l1", "/v2/list/l1/task?"),
    ] {
        let listed = trackers.json(&live, &["tickets", "--scope", scope]);
        assert_eq!(
            listed["tickets"].as_array().unwrap().len(),
            1,
            "{scope}: {listed}"
        );
        let asked = trackers.asked().join("\n");
        assert!(asked.contains(sent), "{scope}: {asked}");
    }
}

/// Each column of `listed`'s one tracker, as its name and the statuses it holds.
fn columns(listed: &Value) -> Vec<String> {
    let all = listed["trackers"][0]["columns"].as_array();
    let of = |c: &Value| {
        let held = c["statuses"].as_array().unwrap().iter();
        let held: Vec<&str> = held.map(|id| id.as_str().unwrap()).collect();
        format!("{}: {}", c["name"].as_str().unwrap(), held.join(", "))
    };
    all.into_iter().flatten().map(of).collect()
}

#[test]
fn tickets_of_one_view_come_with_its_trackers_own_columns() {
    let live = Live::new();
    let trackers = Trackers::start(&live, None);
    let of = |scope: &str| trackers.json(&live, &["tickets", "--scope", scope]);
    let jira = of("jira:site-1/board/12");
    let board = [
        "To Do: 41",
        "On hold: 411",
        "Reviewing: 42, 43",
        "Done: 431",
    ];
    assert_eq!(columns(&jira), board);
    assert_eq!(jira["tickets"][0]["statusId"], "42");
    // The page after has none: the board keeps the first page's.
    let next = jira["trackers"][0]["next"].as_str().unwrap();
    let after = [
        "tickets",
        "--scope",
        "jira:site-1/board/12",
        "--after",
        next,
    ];
    assert!(columns(&trackers.json(&live, &after)).is_empty());
    assert!(columns(&of("jira:site-1/10001")).is_empty());

    let team = [
        "Backlog: a-Backlog",
        "Doing: a-Doing",
        "In Review: a-In Review",
        "Done: a-Done",
    ];
    assert_eq!(columns(&of("linear:team-1")), team);
    let list = of("clickup:9/list/l1");
    assert_eq!(
        columns(&list),
        ["to do: to do", "doing: doing", "shipped: shipped"]
    );
    assert_eq!(
        list["trackers"][0]["columns"][0],
        json!({"name": "to do", "statuses": ["to do"], "category": "new", "color": "#87909e"})
    );
    let github = of("github:tide-co/quay");
    assert_eq!(columns(&github), ["Open: open", "Closed: closed"]);
    assert_eq!(
        github["tickets"][0]["milestone"],
        json!({"id": "tide-co/quay#1", "name": "v2"})
    );

    // A project's teams share the columns of one name, and a saved view has its List's.
    live.write(
        ".mesa/default/tickets.yaml",
        "views:\n  - name: Docs\n    provider: linear\n    project: p1\n    everyone: true\n  - name: Late\n    provider: clickup\n    workspace: '9'\n    kind: view\n    id: v1\n    everyone: true\n",
    );
    let view = |name: &str| columns(&trackers.json(&live, &["tickets", "--view", name]));
    assert_eq!(
        view("Docs"),
        [
            "Backlog: a-Backlog, b-Backlog",
            "In Review: b-In Review, a-In Review",
            "Doing: a-Doing, b-Doing",
            "Done: a-Done, b-Done"
        ]
    );
    assert_eq!(view("Late").len(), 3);

    // With every tracker in one list, none says its own.
    let all = trackers.json(&live, &["tickets"]);
    assert!(
        all["trackers"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t.get("columns").is_none())
    );
}

#[test]
fn tickets_of_a_board_whose_columns_do_not_read_still_list() {
    let live = Live::new();
    let trackers = Trackers::start(&live, Some("/configuration"));
    let listed = trackers.json(&live, &["tickets", "--scope", "jira:site-1/board/12"]);
    assert_eq!(ids(&listed), ["jira:HBR-1"]);
    assert!(columns(&listed).is_empty());
    assert!(entry(&listed, "jira").get("error").is_none());
}

#[test]
fn tickets_last_project_is_kept_for_each_scope_while_it_is_registered() {
    let live = Live::new();
    let last = |args: &[&str]| {
        live.json(
            &[&["tickets", "last-project"], args, &["--json"]].concat(),
            &[],
        )["data"]
            .clone()
    };
    let (jira, repo) = ("jira:site-1/10001", "github:tide-co/quay");
    assert_eq!(last(&[jira])["project"], Value::Null);
    let kept = json!({"scope": jira, "project": "lantern-cove"});
    assert_eq!(last(&[jira, "lantern-cove"]), kept);
    assert_eq!(last(&[jira]), kept);
    assert_eq!(last(&[repo])["project"], Value::Null);

    // Nothing is kept for a board, a Linear project or an unknown project.
    for (args, code) in [
        (["jira:site-1/board/12", "lantern-cove"], 2),
        (["linear:team-1/project/p1", "lantern-cove"], 2),
        ([repo, "no-such-project"], 3),
    ] {
        let args = [&["tickets", "last-project"], &args[..], &["--json"]].concat();
        let (got, out, _) = live.run(&args, "", &[]);
        assert_eq!(got, Some(code), "{out}");
    }
    assert_eq!(last(&[repo])["project"], Value::Null);

    // One the profile no longer has is not picked again.
    live.write(
        ".mesa/default/tickets.yaml",
        &format!("lastProjects:\n  {jira}: gone-cove\n"),
    );
    assert_eq!(last(&[jira])["project"], Value::Null);
}

#[test]
fn tickets_defaults_keep_how_a_ticket_session_starts() {
    let live = Live::new();
    let defaults = ["tickets", "defaults", "lantern-cove", "--json"];
    let set = live.json(&[&defaults[..], &["--as", "goal"]].concat(), &[]);
    assert_eq!(set["data"]["kind"], "goal");
    assert_eq!(live.json(&defaults, &[])["data"], set["data"]);
    let (code, out, _) = live.run(&[&defaults[..], &["--as", "later"]].concat(), "", &[]);
    assert_eq!(code, Some(2), "{out}");
}

#[test]
fn tickets_move_in_every_tracker_to_a_status_it_can_reach() {
    let live = Live::new();
    let trackers = Trackers::start(&live, None);
    let statuses = trackers.json(&live, &["tickets", "statuses", "HBR-1"]);
    assert_eq!(
        statuses,
        json!({"key": "HBR-1", "status": "To Do", "statuses": [
            {"name": "Blocked", "category": "new", "statusId": "411"},
            {"name": "In Progress", "category": "indeterminate", "statusId": "421"},
            {"name": "Done", "category": "done", "statusId": "431"}]})
    );
    let statuses = trackers.json(&live, &["tickets", "statuses", "clickup:8a7f"]);
    assert_eq!(
        statuses["statuses"],
        json!([{"name": "to do", "category": "new", "color": "#87909e", "statusId": "to do"},
            {"name": "shipped", "category": "done", "statusId": "shipped"}])
    );
    for (key, to, status, sent) in [
        (
            "jira:HBR-1",
            "done",
            "Done",
            r#"/issue/HBR-1/transitions {"transition":{"id":"31"}}"#,
        ),
        (
            "github:tide-co/quay#12",
            "Closed",
            "Closed",
            r#"/issues/12 {"state":"closed"}"#,
        ),
        (
            "clickup:8a7f",
            "Shipped",
            "shipped",
            r#"{"status":"shipped"}"#,
        ),
        ("clickup:8a7f", "Todo", "to do", r#"{"status":"to do"}"#),
        ("linear:FRN-27", "Doing", "Doing", r#""state":"s2""#),
    ] {
        trackers.asked();
        let data = trackers.json(&live, &["tickets", "move", key, to]);
        assert_eq!(data["moved"], true, "{key}");
        assert_eq!(data["status"], status, "{key}");
        assert!(!data["receipt"].is_null(), "{key}");
        let asked = trackers.asked();
        assert!(asked.last().unwrap().contains(sent), "{key}: {asked:?}");
    }
    // The first in-progress status, for a start; one already there stays, and nothing is sent.
    let started = trackers.json(&live, &["tickets", "progress", "HBR-1"]);
    assert_eq!(started["status"], "In Progress");
    trackers.asked();
    let stays = trackers.json(&live, &["tickets", "move", "HBR-1", "to do"]);
    assert_eq!(stays["moved"], false);
    assert_eq!(trackers.asked().len(), 1);
}

#[test]
fn tickets_comment_in_every_tracker() {
    let live = Live::new();
    let trackers = Trackers::start(&live, None);
    for (key, sent) in [
        (
            "jira:HBR-1",
            r#"[{"type":"text","text":"Seen"},{"type":"hardBreak"},{"type":"text","text":"twice"}]"#,
        ),
        ("github:tide-co/quay#12", r#"{"body":"Seen\ntwice"}"#),
        ("clickup:8a7f", r#"{"comment_text":"Seen\ntwice""#),
        ("linear:FRN-27", r#""id":"uuid-27""#),
    ] {
        trackers.asked();
        let data = trackers.json(&live, &["tickets", "comment", key, "Seen\ntwice"]);
        assert!(!data["receipt"].is_null(), "{key}");
        let asked = trackers.asked();
        assert!(asked.last().unwrap().contains(sent), "{key}: {asked:?}");
    }
}

#[test]
fn tickets_comment_in_jira_is_a_paragraph_for_each_blank_line() {
    let live = Live::new();
    let trackers = Trackers::start(&live, None);
    trackers.json(&live, &["tickets", "comment", "jira:HBR-1", "a\r\n\r\n\nb"]);
    let asked = trackers.asked();
    let sent = r#""content":[{"type":"paragraph","content":[{"type":"text","text":"a"}]},{"type":"paragraph","content":[{"type":"text","text":"b"}]}]"#;
    assert!(asked.last().unwrap().contains(sent), "{asked:?}");
}

#[test]
fn tickets_comment_help() {
    case("tickets-comment-help", &["tickets", "comment", "--help"], 0);
}

#[test]
fn tickets_statuses_help() {
    case(
        "tickets-statuses-help",
        &["tickets", "statuses", "--help"],
        0,
    );
}

#[test]
fn tickets_move_help() {
    case("tickets-move-help", &["tickets", "move", "--help"], 0);
}

#[test]
fn tickets_scopes_help() {
    case("tickets-scopes-help", &["tickets", "scopes", "--help"], 0);
}

#[test]
fn tickets_assign_help() {
    case("tickets-assign-help", &["tickets", "assign", "--help"], 0);
}

#[test]
fn tickets_assign_json() {
    case(
        "tickets-assign-json",
        &["tickets", "assign", "x", "--json"],
        2,
    );
}

#[test]
fn tickets_boards_help() {
    case("tickets-boards-help", &["tickets", "boards", "--help"], 0);
}

#[test]
fn tickets_boards_json() {
    case("tickets-boards-json", &["tickets", "boards", "--json"], 3);
}

#[test]
fn tickets_boards_not_connected_json() {
    case(
        "tickets-boards-not-connected-json",
        &["tickets", "boards", "--json"],
        3,
    );
}

#[test]
fn tickets_defaults_help() {
    case(
        "tickets-defaults-help",
        &["tickets", "defaults", "--help"],
        0,
    );
}

#[test]
fn tickets_defaults_json() {
    case(
        "tickets-defaults-json",
        &["tickets", "defaults", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn tickets_defaults_text() {
    case(
        "tickets-defaults-text",
        &["tickets", "defaults", "lantern-cove"],
        0,
    );
}

#[test]
fn tickets_fields_help() {
    case("tickets-fields-help", &["tickets", "fields", "--help"], 0);
}

#[test]
fn tickets_fields_json() {
    case("tickets-fields-json", &["tickets", "fields", "--json"], 3);
}

#[test]
fn tickets_fields_set_help() {
    case(
        "tickets-fields-set-help",
        &["tickets", "fields", "set", "--help"],
        0,
    );
}

#[test]
fn tickets_fields_set_json() {
    case(
        "tickets-fields-set-json",
        &["tickets", "fields", "set", "--json"],
        2,
    );
}

#[test]
fn tickets_filters_help() {
    case("tickets-filters-help", &["tickets", "filters", "--help"], 0);
}

#[test]
fn tickets_filters_json() {
    case("tickets-filters-json", &["tickets", "filters", "--json"], 3);
}

#[test]
fn tickets_follow_help() {
    case("tickets-follow-help", &["tickets", "follow", "--help"], 0);
}

#[test]
fn tickets_follow_json() {
    case(
        "tickets-follow-json",
        &["tickets", "follow", "lantern-cove", "x", "--json"],
        3,
    );
}

#[test]
fn tickets_follow_unknown_view_json() {
    case(
        "tickets-follow-unknown-view-json",
        &["tickets", "follow", "lantern-cove", "x", "--json"],
        3,
    );
}

#[test]
fn tickets_help() {
    case("tickets-help", &["tickets", "--help"], 0);
}

#[test]
fn tickets_json() {
    case("tickets-json", &["tickets", "lantern-cove", "--json"], 0);
}

#[test]
fn tickets_locations_help() {
    case(
        "tickets-locations-help",
        &["tickets", "locations", "--help"],
        0,
    );
}

#[test]
fn tickets_locations_json() {
    case(
        "tickets-locations-json",
        &["tickets", "locations", "--json"],
        3,
    );
}

#[test]
fn tickets_locations_text() {
    case("tickets-locations-text", &["tickets", "locations"], 3);
}

#[test]
fn tickets_preview_board_bad_json() {
    case(
        "tickets-preview-board-bad-json",
        &["tickets", "preview", "--board", "1.5", "--json"],
        2,
    );
}

#[test]
fn tickets_preview_board_octal_json() {
    case(
        "tickets-preview-board-octal-json",
        &[
            "tickets",
            "preview",
            "--provider",
            "jira",
            "--board",
            "0o17",
            "--json",
        ],
        3,
    );
}

#[test]
fn tickets_preview_clickup_json() {
    case(
        "tickets-preview-clickup-json",
        &[
            "tickets",
            "preview",
            "--provider",
            "clickup",
            "--list",
            "l1",
            "--json",
        ],
        3,
    );
}

#[test]
fn tickets_preview_help() {
    case("tickets-preview-help", &["tickets", "preview", "--help"], 0);
}

#[test]
fn tickets_preview_json() {
    case("tickets-preview-json", &["tickets", "preview", "--json"], 3);
}

#[test]
fn tickets_preview_linear_none_json() {
    case(
        "tickets-preview-linear-none-json",
        &["tickets", "preview", "--provider", "linear", "--json"],
        2,
    );
}

#[test]
fn tickets_preview_provider_bad_json() {
    case(
        "tickets-preview-provider-bad-json",
        &["tickets", "preview", "--provider", "gitlab", "--json"],
        2,
    );
}

#[test]
fn tickets_preview_sprint_bad_json() {
    case(
        "tickets-preview-sprint-bad-json",
        &["tickets", "preview", "--sprint", "later", "--json"],
        2,
    );
}

#[test]
fn tickets_progress_help() {
    case(
        "tickets-progress-help",
        &["tickets", "progress", "--help"],
        0,
    );
}

#[test]
fn tickets_progress_json() {
    case(
        "tickets-progress-json",
        &["tickets", "progress", "x", "--json"],
        2,
    );
}

#[test]
fn tickets_prompt_help() {
    case("tickets-prompt-help", &["tickets", "prompt", "--help"], 0);
}

#[test]
fn tickets_prompt_json() {
    case("tickets-prompt-json", &["tickets", "prompt", "--json"], 2);
}

#[test]
fn tickets_repo_bad_json() {
    case(
        "tickets-repo-bad-json",
        &["tickets", "repo", "nope", "--json"],
        2,
    );
}

#[test]
fn tickets_repo_help() {
    case("tickets-repo-help", &["tickets", "repo", "--help"], 0);
}

#[test]
fn tickets_repo_json() {
    case("tickets-repo-json", &["tickets", "repo", "x", "--json"], 2);
}

#[test]
fn tickets_repo_text() {
    case("tickets-repo-text", &["tickets", "repo", "a/b/c"], 2);
}

#[test]
fn tickets_repos_help() {
    case("tickets-repos-help", &["tickets", "repos", "--help"], 0);
}

#[test]
fn tickets_repos_json() {
    case("tickets-repos-json", &["tickets", "repos", "--json"], 3);
}

#[test]
fn tickets_repos_not_connected_json() {
    case(
        "tickets-repos-not-connected-json",
        &["tickets", "repos", "--json"],
        3,
    );
}

#[test]
fn tickets_saved_views_help() {
    case(
        "tickets-saved-views-help",
        &["tickets", "saved-views", "--help"],
        0,
    );
}

#[test]
fn tickets_saved_views_json() {
    case(
        "tickets-saved-views-json",
        &["tickets", "saved-views", "--json"],
        3,
    );
}

#[test]
fn tickets_saved_views_text() {
    case("tickets-saved-views-text", &["tickets", "saved-views"], 3);
}

#[test]
fn tickets_show_bad_key_json() {
    case(
        "tickets-show-bad-key-json",
        &["tickets", "show", "jira:1x", "--json"],
        2,
    );
}

#[test]
fn tickets_show_help() {
    case("tickets-show-help", &["tickets", "show", "--help"], 0);
}

#[test]
fn tickets_show_json() {
    case("tickets-show-json", &["tickets", "show", "x", "--json"], 2);
}

#[test]
fn tickets_show_key_text() {
    case("tickets-show-key-text", &["tickets", "show", "LC12"], 2);
}

#[test]
fn tickets_show_linear_bad_key_json() {
    case(
        "tickets-show-linear-bad-key-json",
        &["tickets", "show", "linear:HAR", "--json"],
        2,
    );
}

#[test]
fn tickets_team_help() {
    case("tickets-team-help", &["tickets", "team", "--help"], 0);
}

#[test]
fn tickets_team_json() {
    case("tickets-team-json", &["tickets", "team", "x", "--json"], 3);
}

#[test]
fn tickets_team_not_connected_text() {
    case(
        "tickets-team-not-connected-text",
        &["tickets", "team", "ENG"],
        3,
    );
}

#[test]
fn tickets_teams_help() {
    case("tickets-teams-help", &["tickets", "teams", "--help"], 0);
}

#[test]
fn tickets_teams_json() {
    case("tickets-teams-json", &["tickets", "teams", "--json"], 3);
}

#[test]
fn tickets_teams_not_connected_text() {
    case("tickets-teams-not-connected-text", &["tickets", "teams"], 3);
}

#[test]
fn tickets_text() {
    case("tickets-text", &["tickets", "lantern-cove"], 0);
}

#[test]
fn tickets_tracker_help() {
    case("tickets-tracker-help", &["tickets", "tracker", "--help"], 0);
}

#[test]
fn tickets_tracker_json() {
    case(
        "tickets-tracker-json",
        &["tickets", "tracker", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn tickets_tracker_text() {
    case(
        "tickets-tracker-text",
        &["tickets", "tracker", "lantern-cove"],
        0,
    );
}

#[test]
fn tickets_tracker_unknown_json() {
    case(
        "tickets-tracker-unknown-json",
        &["tickets", "tracker", "nope", "--json"],
        3,
    );
}

#[test]
fn tickets_unfollow_help() {
    case(
        "tickets-unfollow-help",
        &["tickets", "unfollow", "--help"],
        0,
    );
}

#[test]
fn tickets_unfollow_json() {
    case(
        "tickets-unfollow-json",
        &["tickets", "unfollow", "lantern-cove", "x", "--json"],
        0,
    );
}

#[test]
fn tickets_unfollow_text() {
    case(
        "tickets-unfollow-text",
        &["tickets", "unfollow", "lantern-cove", "x"],
        0,
    );
}

#[test]
fn tickets_unknown_json() {
    case("tickets-unknown-json", &["tickets", "nope", "--json"], 3);
}

#[test]
fn tickets_views_add_board_bad_binary_json() {
    case(
        "tickets-views-add-board-bad-binary-json",
        &[
            "tickets",
            "views",
            "add",
            "x",
            "--provider",
            "jira",
            "--board",
            "0b2",
            "--json",
        ],
        2,
    );
}

#[test]
fn tickets_views_add_board_hex_json() {
    case(
        "tickets-views-add-board-hex-json",
        &[
            "tickets",
            "views",
            "add",
            "x",
            "--provider",
            "jira",
            "--board",
            "0x1F",
            "--json",
        ],
        3,
    );
}

#[test]
fn tickets_views_add_clickup_mismatch_json() {
    case(
        "tickets-views-add-clickup-mismatch-json",
        &[
            "tickets",
            "views",
            "add",
            "x",
            "--provider",
            "clickup",
            "--list",
            "https://app.clickup.com/9/v/f/f1",
            "--json",
        ],
        2,
    );
}

#[test]
fn tickets_views_add_clickup_none_json() {
    case(
        "tickets-views-add-clickup-none-json",
        &[
            "tickets",
            "views",
            "add",
            "x",
            "--provider",
            "clickup",
            "--json",
        ],
        2,
    );
}

#[test]
fn tickets_views_add_help() {
    case(
        "tickets-views-add-help",
        &["tickets", "views", "add", "--help"],
        0,
    );
}

#[test]
fn tickets_views_add_json() {
    case(
        "tickets-views-add-json",
        &["tickets", "views", "add", "x", "--json"],
        3,
    );
}

#[test]
fn tickets_views_add_linear_bad_cycle_json() {
    case(
        "tickets-views-add-linear-bad-cycle-json",
        &[
            "tickets",
            "views",
            "add",
            "V",
            "--provider",
            "linear",
            "--team",
            "ENG",
            "--cycle",
            "later",
            "--json",
        ],
        2,
    );
}

#[test]
fn tickets_views_add_linear_two_json() {
    case(
        "tickets-views-add-linear-two-json",
        &[
            "tickets",
            "views",
            "add",
            "V",
            "--provider",
            "linear",
            "--team",
            "ENG",
            "--linear-project",
            "p1",
            "--json",
        ],
        2,
    );
}

#[test]
fn tickets_views_add_other_flag_json() {
    case(
        "tickets-views-add-other-flag-json",
        &[
            "tickets",
            "views",
            "add",
            "x",
            "--provider",
            "github",
            "--board",
            "1",
            "--json",
        ],
        2,
    );
}

#[test]
fn tickets_views_help() {
    case("tickets-views-help", &["tickets", "views", "--help"], 0);
}

#[test]
fn tickets_views_json() {
    case("tickets-views-json", &["tickets", "views", "--json"], 0);
}

#[test]
fn tickets_views_remove_help() {
    case(
        "tickets-views-remove-help",
        &["tickets", "views", "remove", "--help"],
        0,
    );
}

#[test]
fn tickets_views_remove_json() {
    case(
        "tickets-views-remove-json",
        &["tickets", "views", "remove", "x", "--json"],
        3,
    );
}

#[test]
fn tickets_views_remove_unknown_json() {
    case(
        "tickets-views-remove-unknown-json",
        &["tickets", "views", "remove", "x", "--json"],
        3,
    );
}

#[test]
fn tickets_views_rename_help() {
    case(
        "tickets-views-rename-help",
        &["tickets", "views", "rename", "--help"],
        0,
    );
}

#[test]
fn tickets_views_rename_json() {
    case(
        "tickets-views-rename-json",
        &["tickets", "views", "rename", "x", "x", "--json"],
        3,
    );
}

#[test]
fn tickets_views_rename_unknown_json() {
    case(
        "tickets-views-rename-unknown-json",
        &["tickets", "views", "rename", "x", "y", "--json"],
        3,
    );
}

#[test]
fn tickets_views_text() {
    case("tickets-views-text", &["tickets", "views"], 0);
}
