//! Fake Jira, GitHub, ClickUp and Linear on 127.0.0.1 for the app cases, each with a ticket or two
//! of an invented harbour, and the connections to them in a Keychain of files.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::Live;
use super::http::{Request, serve};

pub struct Trackers {
    pub base: String,
    asked: Arc<Mutex<Vec<String>>>,
}

fn jira_issue(key: &str, sprints: Value, parent: Value) -> Value {
    json!({"key": key, "fields": {
        "summary": format!("Tide work {key}"),
        "status": {"id": "42", "name": "In Review", "statusCategory": {"key": "indeterminate"}},
        "priority": {"name": "High"},
        "assignee": {"displayName": "Mira Keel", "accountId": "me-1"},
        "project": {"id": "10001", "key": "HBR", "name": "Harbour"},
        "customfield_10020": sprints,
        "parent": parent,
        "labels": [], "updated": "2026-12-01T10:00:00.000Z",
    }})
}

fn github_issue(number: u64) -> Value {
    json!({"number": number, "title": "Quay lock times out", "state": "open",
        "html_url": format!("https://github.com/tide-co/quay/issues/{number}"),
        "assignees": [], "labels": [], "milestone": {"number": 1, "title": "v2"},
        "repository": {"full_name": "tide-co/quay"}, "updated_at": "2026-12-01T10:00:00Z"})
}

/// What changed on the fakes' tickets, or none for another path.
fn history(path: &str, query: &str) -> Option<Value> {
    let has = |part: &str| path.contains(part);
    let after = |part: &str| -> u64 {
        path.split_once(part)
            .unwrap()
            .1
            .split('&')
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    Some(if has("/issue/HBR-1/changelog") {
        // 52 entries, oldest first, no more than 30 at a time.
        let item = |field: &str, from: &str, to: &str| json!({"field": field, "fromString": from, "toString": to});
        let entry = |n: u64| {
            let items = match n {
                0 => json!([item("priority", "Low", "High")]),
                50 => json!([
                    item("Rank", "", "Ranked higher"),
                    item("labels", "late pier", "late tide"),
                    item("Berth plan", "", r#"{"berth":{"id":4}}"#)
                ]),
                51 => json!([
                    item("status", "To Do", "In Review"),
                    item("assignee", "", "Mira Keel"),
                    item("Sprint", "Tide 6", "Tide 7")
                ]),
                _ => json!([item("summary", "Tide work", &format!("Tide work {n}"))]),
            };
            json!({"id": format!("h{n}"), "author": {"displayName": "Rowan Tide"},
                "created": format!("2026-12-01T10:{n:02}:00.000+0000"), "items": items})
        };
        let (start, count) = (after("startAt="), after("maxResults=").min(30));
        let values: Vec<Value> = (start..(start + count).min(52)).map(entry).collect();
        json!({"startAt": start, "maxResults": 30, "total": 52, "values": values})
    } else if has("/issues/12/timeline") {
        let at = |event: &str, minute: u64, mut more: Value| {
            more["event"] = json!(event);
            more["actor"] = json!({"login": "rowan-tide"});
            more["created_at"] = json!(format!("2026-12-0{}T10:{minute:02}:00Z", after("&page=")));
            more
        };
        let pull = json!({"issue": {"number": 14, "title": "Longer lock", "pull_request": {},
            "html_url": "https://github.com/tide-co/quay/pull/14"}});
        match after("&page=") {
            1 => json!([at("labeled", 1, json!({"label": {"name": "late"}}))]),
            // Nothing in it but what the conversation shows.
            2 => json!([at("commented", 1, json!({"body": "Seen"}))]),
            _ => json!([
                at("assigned", 1, json!({"assignee": {"login": "mira-keel"}})),
                at(
                    "cross-referenced",
                    2,
                    json!({"source": {"type": "issue", "issue": pull["issue"]}})
                ),
                at("subscribed", 3, json!({})),
                at("tide_turned", 4, json!({"tide": {"id": 1}})),
                at("closed", 5, json!({"state_reason": "not_planned"}))
            ]),
        }
    } else if has("/v2/task/8a7f/time_in_status") {
        let time = |status: &str, minutes: u64, since: &str| json!({"status": status, "total_time": {"by_minute": minutes, "since": since}});
        json!({"current_status": time("doing", 3060, "1764752400000"),
            "status_history": [time("to do", 59, "1764493200000"), time("doing", 3060, "1764752400000")]})
    } else if query.contains("query TicketHistory") {
        let entry = |id: &str, mut more: Value| {
            more["id"] = json!(id);
            more["createdAt"] = json!("2026-12-01T10:00:00.000Z");
            more
        };
        let page = |nodes: Value, info: Value| json!({"data": {"issue": {"history": {"nodes": nodes, "pageInfo": info}}}});
        if query.contains(r#""after":"c1""#) {
            page(
                json!([entry(
                    "e3",
                    json!({"actor": {"name": "Rowan Tide"}, "fromTitle": "Changes", "toTitle": "Changelog page"})
                )]),
                json!({"hasNextPage": false, "endCursor": "c2"}),
            )
        } else {
            page(
                json!([
                    entry(
                        "e1",
                        json!({"actor": {"name": "Mira Keel"}, "fromState": {"name": "Backlog"}, "toState": {"name": "Doing"},
                    "fromPriority": 0, "toPriority": 2, "toCycle": {"number": 9}, "addedLabels": [{"name": "docs"}]})
                    ),
                    entry(
                        "e2",
                        json!({"botActor": {"name": "GitHub"}, "attachment": {"title": "Longer lock",
                    "url": "https://github.com/tide-co/quay/pull/14"}})
                    ),
                    entry("e4", json!({"toSlaType": "all"}))
                ]),
                json!({"hasNextPage": true, "endCursor": "c1"}),
            )
        }
    } else {
        return None;
    })
}

/// The answer to `path` (its host first, its query last) or, for Linear, to `query`.
fn answer(path: &str, query: &str) -> Option<Value> {
    let has = |part: &str| path.contains(part);
    if let Some(history) = history(path, query) {
        return Some(history);
    }
    Some(if has("/me") {
        json!({"account_id": "me-1", "name": "Mira Keel"})
    } else if has("/rest/api/3/field") {
        json!([{"id": "summary", "name": "Summary"}, {"id": "customfield_10020", "name": "Sprint",
            "schema": {"custom": "com.pyxis.greenhopper.jira:gh-sprint"}}])
    } else if has("/issue/HBR-1/comment") {
        json!({"id": "1", "comments": [], "total": 0})
    } else if has("/issue/HBR-1/transitions") {
        json!({})
    } else if has("/issue/HBR-1?") && !has("/issue/HBR-1?fields=status") {
        jira_issue("HBR-1", json!([]), Value::Null)
    } else if has("/issue/HBR-1?fields=status") {
        // A transition's id is not its status's.
        let to = |id: &str, name: &str, category: &str| {
            json!({"id": id, "name": name,
            "to": {"id": format!("4{id}"), "name": name, "statusCategory": {"key": category}}})
        };
        json!({"fields": {"status": {"name": "To Do", "statusCategory": {"key": "new"}}},
            "transitions": [to("11", "Blocked", "new"), to("21", "In Progress", "indeterminate"),
                to("31", "Done", "done")]})
    } else if has("/board/12/configuration") {
        // In the board's order: a column of two statuses, and one no ticket is in.
        let column = |name: &str, held: &[&str]| json!({"name": name, "statuses": held.iter().map(|id| json!({"id": id, "self": ""})).collect::<Vec<_>>()});
        json!({"id": 12, "name": "Guest", "columnConfig": {"constraintType": "none", "columns": [
            column("To Do", &["41"]), column("On hold", &["411"]), column("Reviewing", &["42", "43"]),
            column("Done", &["431"])]}})
    } else if has("/board/12/sprint") {
        let past = json!({"id": 7, "name": "Guest 7", "originBoardId": 12});
        let next = json!({"id": 8, "name": "Guest 8", "originBoardId": 12});
        if has("state=active&") {
            json!({"values": [past]})
        } else {
            json!({"values": [past, next]})
        }
    } else if has("/board?") {
        json!({"isLast": true, "values": [{"id": 12, "name": "Guest", "type": "scrum"},
            {"id": 13, "name": "API", "type": "scrum"}, {"id": 14, "name": "Support", "type": "kanban"}]})
    } else if has("/v2/space/s1/folder") {
        json!({"folders": [{"id": "f1", "name": "Docks", "lists": [{"id": "l1", "name": "Berths"}]}]})
    } else if has("/v2/space/s1/list") {
        json!({"lists": [{"id": "l2", "name": "Ropes"}]})
    } else if has("/project/search") {
        json!({"values": [{"id": "10001", "key": "HBR", "name": "Harbour"}], "isLast": true})
    } else if has("/search/jql") && has("nextPageToken=t2") {
        let subtask = json!({"key": "HBR-1", "fields": {"summary": "A story",
            "issuetype": {"hierarchyLevel": 0}}});
        let past = json!([{"id": 6, "name": "Tide 6", "state": "closed"}]);
        json!({"issues": [jira_issue("HBR-2", past, subtask)], "isLast": true})
    } else if has("/search/jql") {
        let epic = json!({"key": "HBR-9", "fields": {"summary": "Reliable tides",
            "issuetype": {"hierarchyLevel": 1}}});
        let sprints = json!([{"id": 6, "name": "Tide 6", "state": "closed"},
            {"id": 7, "name": "Tide 7", "state": "active"}]);
        json!({"issues": [jira_issue("HBR-1", sprints, epic)], "nextPageToken": "t2"})
    } else if has("api.github.com/user/installations/5/") {
        json!({"repositories": [{"full_name": "tide-co/quay", "html_url": "https://github.com/tide-co/quay"}]})
    } else if has("api.github.com/user/installations") {
        json!({"installations": [{"id": 5, "account": {"login": "tide-co"}}]})
    } else if has("api.github.com/user") {
        json!({"id": 70, "login": "mira-keel"})
    } else if has("/issues/12/comments") {
        if query.is_empty() {
            json!([])
        } else {
            json!({"id": 1})
        }
    } else if has("/issues/12") {
        let mut whole = github_issue(12);
        if query.contains("closed") {
            whole["state"] = json!("closed");
        }
        whole["user"] = json!({"id": 71, "login": "rowan-tide"});
        whole["created_at"] = json!("2026-11-30T09:00:00Z");
        whole
    } else if has("/repos/tide-co/long/issues?") {
        let mut page: Vec<Value> = (1..=100).map(github_issue).collect();
        page[0]["pull_request"] = json!({});
        json!(page)
    } else if has("/issues?") {
        let mut pull = github_issue(13);
        pull["pull_request"] = json!({});
        json!([github_issue(12), pull])
    } else if has("/v2/user") {
        json!({"user": {"id": 80, "username": "Mira Keel"}})
    } else if has("/v2/team/9/space") {
        json!({"spaces": [{"id": "s1", "name": "Harbour desk"}]})
    } else if has("/v2/team/9/task") || has("/v2/list/l1/task") || has("/v2/view/v1/task") {
        json!({"last_page": true, "tasks": [{"id": "8a7f", "name": "Export the berths",
            "status": {"status": "doing", "type": "custom", "color": "#ff8800"},
            "priority": {"priority": "normal"}, "assignees": [{"id": 80, "username": "Mira Keel"}],
            "list": {"id": "l1", "name": "Berths"}, "space": {"id": "s1"}}]})
    } else if has("/v2/task/8a7f/comment") {
        json!({"comments": []})
    } else if has("/v2/list/l1") {
        // An order index counts within its group.
        json!({"statuses": [{"status": "shipped", "type": "closed", "orderindex": 0},
            {"status": "to do", "type": "open", "orderindex": 0, "color": "#87909e"},
            {"status": "doing", "type": "custom", "orderindex": 1}]})
    } else if has("/v2/view/") {
        json!({"view": {"id": "v1", "name": "Late", "type": "board", "parent": {"id": "l1", "type": 6}}})
    } else if has("/v2/task/8a7f") {
        let status = if query.contains("shipped") {
            "shipped"
        } else if query.contains(r#"{"status":"to do"}"#) {
            "to do"
        } else {
            "doing"
        };
        json!({"id": "8a7f", "name": "Export the berths", "team_id": "9",
            "url": "https://app.clickup.com/t/8a7f",
            "status": {"status": status, "type": "custom"}, "assignees": [],
            "creator": {"id": 81, "username": "Rowan Tide"}, "date_created": "1764493200000", "date_updated": "1764752400000",
            "list": {"id": "l1", "name": "Berths"}})
    } else if query.contains("query TicketIssue(") {
        json!({"data": {"issue": {"identifier": "FRN-27", "title": "Changelog page",
            "url": "https://linear.app/tide/issue/FRN-27", "priority": 0,
            "priorityLabel": "No priority", "state": {"name": "Backlog", "type": "backlog"},
            "createdAt": "2026-11-30T09:00:00Z", "updatedAt": "2026-12-01T10:00:00Z", "creator": {"name": "Rowan Tide"},
            "team": {"key": "FRN", "name": "Docs"}, "labels": {"nodes": []},
            "comments": {"nodes": [], "pageInfo": {"hasNextPage": false}}}}})
    } else if query.contains("query TicketColumns") {
        let states = |team: &str, review: u32| {
            let state = |name: &str, kind: &str, position: u32| json!({"id": format!("{team}-{name}"), "name": name, "type": kind, "color": "#5e6ad2", "position": position});
            // In Review stands after Done by position alone, as Linear makes it.
            json!({"states": {"nodes": [state("Done", "completed", 3), state("In Review", "started", review),
                state("Doing", "started", 2), state("Backlog", "backlog", 0)]}})
        };
        if query.contains("project(id:") {
            json!({"data": {"project": {"teams": {"nodes": [states("a", 1002), states("b", 1)]}}}})
        } else {
            json!({"data": {"team": states("a", 1002)}})
        }
    } else if query.contains("query TicketWorkflow") {
        json!({"data": {"issue": {"state": {"name": "Backlog", "type": "backlog"},
            "team": {"states": {"nodes": [
                {"id": "s2", "name": "Doing", "type": "started", "position": 2},
                {"id": "s1", "name": "Backlog", "type": "backlog", "position": 1}]}}}}})
    } else if query.contains("query TicketId") {
        json!({"data": {"issue": {"id": "uuid-27"}}})
    } else if query.contains("mutation TicketComment") {
        json!({"data": {"commentCreate": {"success": true}}})
    } else if query.contains("mutation TicketMove") {
        json!({"data": {"issueUpdate": {"success": true}}})
    } else if query.contains("query TicketTeamWork") || query.contains("query TicketCycles") {
        let cycle =
            json!({"id": "c9", "number": 9, "startsAt": "2026-12-01", "endsAt": "2026-12-15"});
        json!({"data": {"team": {"activeCycle": cycle, "cycles": {"nodes": []},
            "projects": {"nodes": [{"id": "p1", "name": "Docs 2.0", "progress": 0.5}]}}}})
    } else if query.contains("query Viewer") {
        json!({"data": {"viewer": {"id": "u1", "name": "Mira Keel"}}})
    } else if query.contains("query TicketTeams") {
        json!({"data": {"teams": {"nodes": [{"id": "team-1", "key": "FRN", "name": "Docs"}]}}})
    } else if query.contains("query TicketIssues") {
        json!({"data": {"issues": {"pageInfo": {"hasNextPage": false}, "nodes": [{
            "identifier": "FRN-27", "title": "Changelog page", "url": "https://linear.app/tide/issue/FRN-27",
            "priority": 0, "priorityLabel": "No priority", "state": {"name": "Backlog", "type": "backlog"},
            "assignee": null, "team": {"id": "team-1", "key": "FRN", "name": "Docs"},
            "cycle": {"id": "c9", "number": 9, "startsAt": "2026-12-01", "endsAt": "2026-12-15"},
            "project": {"id": "p1", "name": "Docs 2.0"}, "updatedAt": "2026-12-01", "labels": {"nodes": []},
            "comments": {"nodes": []}}]}}})
    } else {
        return None;
    })
}

impl Trackers {
    /// All four connected in `live`; a request whose path holds `broken` is answered HTTP 500.
    pub fn start(live: &Live, broken: Option<&'static str>) -> Trackers {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let heard = asked.clone();
        let base = serve(live, move |request: Request| {
            let path = request.line.split(' ').nth(1)?.to_owned();
            let query = String::from_utf8_lossy(&request.body).into_owned();
            heard.lock().unwrap().push(format!("{path} {query}"));
            let json = "Content-Type: application/json\r\n".to_owned();
            if broken.is_some_and(|part| path.contains(part)) {
                return Some((500, json, b"{}".to_vec()));
            }
            // GitHub counts the pages of a list in its Link header, on every page but the last.
            let pages = path.contains("/timeline?") && !path.ends_with("&page=3");
            let link = "Link: <https://api.github.com/x?per_page=100&page=2>; rel=\"next\", <https://api.github.com/x?per_page=100&page=3>; rel=\"last\"\r\n";
            let json = if pages { json + link } else { json };
            Some((200, json, answer(&path, &query)?.to_string().into_bytes()))
        });
        for (source, id) in [
            ("atlassian", "site-1"),
            ("github", "mira-keel"),
            ("clickup", "9"),
            ("linear", "org-1"),
        ] {
            let site = json!({"id": id, "name": "Tide", "url": "https://tide.example.com"});
            let connection =
                json!({"accessToken": "tide-token", "status": "connected", "sites": [site]});
            live.write(
                &format!("keychain/mesa.default.sources.{source}"),
                &connection.to_string(),
            );
        }
        Trackers { base, asked }
    }

    pub fn disconnect(&self, live: &Live, source: &str) {
        std::fs::remove_file(
            live.home
                .join(format!("keychain/mesa.default.sources.{source}")),
        )
        .unwrap();
    }

    /// `args`' data with --json.
    pub fn json(&self, live: &Live, args: &[&str]) -> Value {
        live.json(
            &[args, &["--json"]].concat(),
            &[("MESA_TEST_BASE_URL", &self.base)],
        )["data"]
            .clone()
    }

    /// What has been asked since the last call, each a path and a body.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut *self.asked.lock().unwrap())
    }
}
