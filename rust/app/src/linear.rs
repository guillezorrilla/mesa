//! Linear's row of the ticket providers (tickets/linear-provider.ts over sources/linear-teams.ts
//! and sources/linear-tickets.ts): a view over a team's cycle, a project or a custom view, what it
//! lists now, the signed-in account, and the teams, cycles, projects and custom views a view
//! picks from. Reads only.

use serde_json::{Map, Value, json};

use crate::jira::got;
use crate::output::Failure;
use crate::schema::js_trim;
use crate::source_calls::{linear, nullish, text_of};
use crate::source_fetch::{Got, Sources};

/// How many teams, projects or custom views one read lists.
const LIST: usize = 100;
/// How many issues one query asks for, and one read lists at most.
const ISSUES_PAGE: usize = 50;
const TICKETS: usize = 100;
const TEAM: &str = "id key name color";
const CYCLE: &str = "id number name startsAt endsAt";
const LISTED: &str =
    "identifier title url priority priorityLabel state { name type color } assignee { id name }";
const CUSTOM_VIEW: &str = "id name shared modelName team { id key name color }";

fn cycles_query() -> String {
    format!(
        "activeCycle {{ {CYCLE} }} cycles(first: 1, filter: {{ isNext: {{ eq: true }} }}) {{ nodes {{ {CYCLE} }} }}"
    )
}

fn list_of(v: &Value, item: impl Fn(&Value) -> bool) -> bool {
    v.as_array().is_some_and(|a| a.iter().all(item))
}
/// zod's `.nullish()` object.
fn maybe(v: &Value, k: &str, item: impl Fn(&Value) -> bool) -> bool {
    v.get(k).is_none_or(|x| x.is_null() || item(x))
}

fn team_ok(t: &Value) -> bool {
    t.is_object()
        && text_of(t, "id")
        && text_of(t, "key")
        && text_of(t, "name")
        && nullish(t, "color")
}

/// `toTeam`.
fn to_team(t: &Value) -> Value {
    let mut out = json!({"id": t["id"], "key": t["key"], "name": t["name"]});
    if let Some(c) = t["color"].as_str().filter(|c| !c.is_empty()) {
        out["color"] = json!(c);
    }
    out
}

fn cycle_ok(c: &Value) -> bool {
    c.is_object()
        && text_of(c, "id")
        && c["number"].is_number()
        && nullish(c, "name")
        && text_of(c, "startsAt")
        && text_of(c, "endsAt")
}

/// `toCycle`: Cycle 42 when it has no name.
fn to_cycle(c: &Value) -> Value {
    let name = c["name"].as_str().filter(|n| !n.is_empty()).map_or_else(
        || {
            let n = crate::js_json::number(c["number"].as_f64().unwrap_or_default());
            format!("Cycle {n}")
        },
        str::to_owned,
    );
    json!({"id": c["id"], "name": name, "startsAt": c["startsAt"], "endsAt": c["endsAt"]})
}

fn cycles_ok(team: &Value) -> bool {
    maybe(team, "activeCycle", cycle_ok)
        && team["cycles"].is_object()
        && list_of(&team["cycles"]["nodes"], cycle_ok)
}

/// `cyclesOf`: the current and next cycles, each when the team has one.
fn cycles_of(team: &Value) -> Value {
    let mut out = json!({});
    if team["activeCycle"].is_object() {
        out["current"] = to_cycle(&team["activeCycle"]);
    }
    if let Some(next) = team["cycles"]["nodes"].get(0) {
        out["next"] = to_cycle(next);
    }
    out
}

/// `linearTeams`: the workspace's teams, by name.
pub fn teams(s: &Sources) -> Got<Vec<Value>> {
    let query = format!("query TicketTeams {{ teams(first: {LIST}) {{ nodes {{ {TEAM} }} }} }}");
    let data = got!(linear(s, &query, json!({}), "Linear teams", |d| {
        d["teams"].is_object() && list_of(&d["teams"]["nodes"], team_ok)
    }));
    let mut teams: Vec<Value> = data["teams"]["nodes"]
        .as_array()?
        .iter()
        .map(to_team)
        .collect();
    let mut unsure = false;
    teams.sort_by(|a, b| {
        crate::collate::locale_cmp(
            a["name"].as_str().unwrap_or_default(),
            b["name"].as_str().unwrap_or_default(),
        )
        .unwrap_or_else(|| {
            unsure = true;
            std::cmp::Ordering::Equal
        })
    });
    // shortcut: a name outside printable ASCII sorts in the original, until collate.rs covers ICU.
    if unsure {
        return None;
    }
    Some(Ok(teams))
}

fn is_uuid(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    parts.len() == 5
        && parts
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(p, n)| p.len() == n && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// `linearTeam`: team `input`, by its id or its key, or a usage error.
fn team(s: &Sources, input: &str) -> Got<Value> {
    let filter = if is_uuid(input) {
        json!({"id": {"eq": input}})
    } else {
        json!({"key": {"eqIgnoreCase": input}})
    };
    let query = format!(
        "query TicketTeam($filter: TeamFilter) {{ teams(first: 1, filter: $filter) {{ nodes {{ {TEAM} }} }} }}"
    );
    let what = format!("Linear team {input}");
    let data = got!(linear(s, &query, json!({"filter": filter}), &what, |d| {
        d["teams"].is_object() && list_of(&d["teams"]["nodes"], team_ok)
    }));
    match data["teams"]["nodes"].get(0) {
        Some(found) => Some(Ok(to_team(found))),
        None => Some(Err(Failure::new(
            "usage",
            format!("no Linear team {input}; see mesa tickets teams"),
        ))),
    }
}

/// `linearCycles`: team `id`'s current and next cycles.
fn cycles(s: &Sources, id: &str) -> Got<Value> {
    let query = format!(
        "query TicketCycles($team: String!) {{ team(id: $team) {{ {} }} }}",
        cycles_query()
    );
    let data = got!(linear(
        s,
        &query,
        json!({"team": id}),
        "Linear cycles",
        |d| { d["team"].is_object() && cycles_ok(&d["team"]) }
    ));
    Some(Ok(cycles_of(&data["team"])))
}

fn project_ok(p: &Value) -> bool {
    p.is_object()
        && text_of(p, "id")
        && text_of(p, "name")
        && p["progress"].is_number()
        && maybe(p, "lead", |l| l.is_object() && text_of(l, "name"))
}

/// `linearTeamWork`: team `id`'s cycles and its open projects.
fn team_work(s: &Sources, id: &str) -> Got<Value> {
    let query = format!(
        "query TicketTeamWork($team: String!) {{ team(id: $team) {{ {}\n      projects(first: {LIST}, orderBy: updatedAt, filter: {{ status: {{ type: {{ nin: [\"completed\", \"canceled\"] }} }} }}) {{\n        nodes {{ id name progress lead {{ name }} }} }} }} }}",
        cycles_query()
    );
    let data = got!(linear(s, &query, json!({"team": id}), "Linear team", |d| {
        let t = &d["team"];
        t.is_object()
            && cycles_ok(t)
            && t["projects"].is_object()
            && list_of(&t["projects"]["nodes"], project_ok)
    }));
    let team = &data["team"];
    let projects: Vec<Value> = team["projects"]["nodes"]
        .as_array()?
        .iter()
        .map(|p| {
            let mut out = json!({"id": p["id"], "name": p["name"]});
            if p["lead"].is_object() {
                out["lead"] = p["lead"]["name"].clone();
            }
            out["progress"] = p["progress"].clone();
            out
        })
        .collect();
    Some(Ok(json!({"cycles": cycles_of(team), "projects": projects})))
}

/// `linearProject`: project `id` (its id or slug id) by name.
fn project(s: &Sources, id: &str) -> Got<Value> {
    let what = format!("Linear project {id}");
    let query = "query TicketProject($id: String!) { project(id: $id) { id name } }";
    let data = got!(linear(s, query, json!({"id": id}), &what, |d| {
        let p = &d["project"];
        p.is_object() && text_of(p, "id") && text_of(p, "name")
    }));
    Some(Ok(data["project"].clone()))
}

fn custom_view_ok(v: &Value) -> bool {
    v.is_object()
        && text_of(v, "id")
        && text_of(v, "name")
        && v["shared"].is_boolean()
        && text_of(v, "modelName")
        && maybe(v, "team", team_ok)
}

/// `toCustomView`.
fn to_custom_view(v: &Value) -> Value {
    let mut out = json!({"id": v["id"], "name": v["name"], "shared": v["shared"]});
    if v["team"].is_object() {
        out["team"] = to_team(&v["team"]);
    }
    out
}

/// `linearCustomViews`: the custom views of issues the person can open.
fn custom_views(s: &Sources) -> Got<Vec<Value>> {
    let query = format!(
        "query TicketCustomViews {{ customViews(first: {LIST}, filter: {{ modelName: {{ eq: \"Issue\" }} }}) {{ nodes {{ {CUSTOM_VIEW} }} }} }}"
    );
    let data = got!(linear(s, &query, json!({}), "Linear custom views", |d| {
        d["customViews"].is_object() && list_of(&d["customViews"]["nodes"], custom_view_ok)
    }));
    Some(Ok(data["customViews"]["nodes"]
        .as_array()?
        .iter()
        .filter(|v| v["modelName"] == "Issue")
        .map(to_custom_view)
        .collect()))
}

/// `linearCustomView`: custom view `id`, which must list issues.
fn custom_view(s: &Sources, id: &str) -> Got<Value> {
    let what = format!("Linear custom view {id}");
    let query = format!(
        "query TicketCustomView($id: String!) {{ customView(id: $id) {{ {CUSTOM_VIEW} }} }}"
    );
    let data = match linear(s, &query, json!({"id": id}), &what, |d| {
        custom_view_ok(&d["customView"])
    })? {
        Ok(d) => d,
        // A view's link or id is the person's to check, not the connection's.
        Err(f) if f.code == "not_found" => {
            return Some(Err(Failure::new(
                "not_found",
                format!("no Linear custom view {id}"),
            )));
        }
        Err(f) => return Some(Err(f)),
    };
    let view = &data["customView"];
    if view["modelName"] != "Issue" {
        let name = view["name"].as_str().unwrap_or_default();
        return Some(Err(Failure::new(
            "usage",
            format!("Linear view {name} lists no issues"),
        )));
    }
    Some(Ok(to_custom_view(view)))
}

/// `linearIdOf`: the id a project or custom view `input` names, its link's slug id or
/// `input` itself.
fn id_of(input: &str, kind: &str) -> Got<String> {
    let text = js_trim(input);
    let lower = text.to_ascii_lowercase();
    let https = lower.starts_with("https://");
    if !https && !lower.starts_with("http://") {
        return Some(Ok(text.to_owned()));
    }
    // shortcut: what URL.parse would rewrite (non-ASCII, controls, backslashes, dot segments) goes
    // to the original; links Linear gives have none.
    if text
        .bytes()
        .any(|b| !(b' '..=b'~').contains(&b) || b == b'\\')
    {
        return None;
    }
    let rest = text[if https { 8 } else { 7 }..].trim_start_matches('/');
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, after) = rest.split_at(end);
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let (host, port) = host_port.split_once(':').unwrap_or((host_port, ""));
    let default_port = port.is_empty()
        || (port.bytes().all(|b| b.is_ascii_digit())
            && port.parse::<u32>().ok() == Some(if https { 443 } else { 80 }));
    let path = &after[..after.find(['?', '#']).unwrap_or(after.len())];
    let segments: Vec<&str> = path.split('/').skip(1).collect();
    if segments.iter().any(|p| {
        let p = p.to_ascii_lowercase().replace("%2e", ".");
        p == "." || p == ".."
    }) {
        return None;
    }
    let word = |p: &&str| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    };
    let slug = (host.eq_ignore_ascii_case("linear.app") && default_port)
        .then_some(())
        .and_then(|()| match segments.as_slice() {
            [space, k, slug, ..] if word(space) && *k == kind && word(slug) => Some(*slug),
            _ => None,
        });
    Some(match slug {
        Some(slug) => Ok(slug.rsplit('-').next().unwrap_or(slug).to_owned()),
        None => Err(Failure::new(
            "usage",
            format!("{text} is not a Linear {kind} link"),
        )),
    })
}

/// The row's `me`: the signed-in account.
pub fn me(s: &Sources) -> Got<Value> {
    crate::source_calls::account(s, "linear")
}

/// The row's `view`: `input` with its team, project or custom view found in Linear and
/// their names kept; checked or not, a key or a link becomes the id a read sends.
pub fn view(s: &Sources, input: Map<String, Value>) -> Got<Value> {
    let text = |k: &str| input.get(k).and_then(Value::as_str);
    let mut first = Map::new();
    for (k, v) in &input {
        if !["provider", "team", "cycle", "project", "view"].contains(&k.as_str()) {
            first.insert(k.clone(), v.clone());
        }
    }
    let mut out = first.clone();
    for (key, from) in [
        ("team", "team"),
        ("cycle", "cycle"),
        ("project", "project"),
        ("customView", "view"),
    ] {
        if let Some(v) = input.get(from) {
            first.insert(key.into(), v.clone());
        }
    }
    first.insert("provider".into(), json!("linear"));
    let first = Value::Object(first);
    // Exactly one of them, before asking Linear for any.
    if crate::ticket_views::parse_view(&first).is_none() {
        let message = crate::ticket_views::name_issue(&first).unwrap_or_else(|| {
            let named = ["team", "project", "customView"]
                .iter()
                .filter(|k| first.get(**k).is_some())
                .count();
            if named == 1 {
                "only a team view has a cycle"
            } else {
                "a Linear view names exactly one of a team, a project, or a custom view"
            }
        });
        return Some(Err(Failure::new("usage", message)));
    }
    out.insert("provider".into(), json!("linear"));
    let mut ids = Vec::new();
    if let Some(given) = text("team") {
        let found = got!(team(s, given));
        out.insert("team".into(), found["id"].clone());
        out.insert("teamKey".into(), found["key"].clone());
        out.insert("teamName".into(), found["name"].clone());
        out.insert("cycle".into(), json!(text("cycle").unwrap_or("current")));
        ids.push(found["id"].clone());
    }
    if let Some(given) = text("project") {
        let id = got!(id_of(given, "project"));
        let picked = got!(project(s, &id));
        out.insert("project".into(), picked["id"].clone());
        out.insert("projectName".into(), picked["name"].clone());
        ids.push(picked["id"].clone());
    }
    if let Some(given) = text("view") {
        let id = got!(id_of(given, "view"));
        let saved = got!(custom_view(s, &id));
        out.insert("customView".into(), saved["id"].clone());
        out.insert("customViewName".into(), saved["name"].clone());
        ids.push(saved["id"].clone());
    }
    // LinearViewSchema's min(1) on the id Linear answered.
    if ids.iter().any(|id| id == "") {
        return Some(Err(Failure::new(
            "usage",
            "Too small: expected string to have >=1 characters",
        )));
    }
    Some(Ok(Value::Object(out)))
}

fn issue_ok(i: &Value) -> bool {
    let state = &i["state"];
    i.is_object()
        && text_of(i, "identifier")
        && text_of(i, "title")
        && text_of(i, "url")
        && i["priority"].is_number()
        && text_of(i, "priorityLabel")
        && state.is_object()
        && text_of(state, "name")
        && text_of(state, "type")
        && nullish(state, "color")
        && maybe(i, "assignee", |a| {
            a.is_object() && text_of(a, "id") && text_of(a, "name")
        })
}

fn page_ok(p: &Value) -> bool {
    let info = &p["pageInfo"];
    p.is_object()
        && list_of(&p["nodes"], issue_ok)
        && info.is_object()
        && info["hasNextPage"].is_boolean()
        && nullish(info, "endCursor")
}

/// `linearIssues`: the issues `filter` keeps, in custom view `view` when given, a page
/// at a time up to TICKETS, and whether there are more.
fn issues(s: &Sources, filter: &Value, view: Option<&str>) -> Got<(Vec<Value>, bool)> {
    let page = format!(
        "first: $first, after: $after, filter: $filter, orderBy: updatedAt) {{ nodes {{ {LISTED} }} pageInfo {{ hasNextPage endCursor }} }}"
    );
    let mut found: Vec<Value> = Vec::new();
    let mut after = Value::Null;
    loop {
        let mut variables = json!({"filter": filter, "first": ISSUES_PAGE, "after": after});
        let body = if let Some(view) = view {
            variables["view"] = json!(view);
            let query = format!(
                "query TicketViewIssues($view: String!, $filter: IssueFilter, $first: Int, $after: String) {{ customView(id: $view) {{ issues({page} }} }}"
            );
            let data = got!(linear(
                s,
                &query,
                variables,
                "Linear custom view issues",
                |d| { d["customView"].is_object() && page_ok(&d["customView"]["issues"]) }
            ));
            data["customView"]["issues"].clone()
        } else {
            let query = format!(
                "query TicketIssues($filter: IssueFilter, $first: Int, $after: String) {{ issues({page} }}"
            );
            let data = got!(linear(s, &query, variables, "Linear issues", |d| {
                page_ok(&d["issues"])
            }));
            data["issues"].clone()
        };
        found.extend(body["nodes"].as_array()?.iter().cloned());
        let next = if body["pageInfo"]["hasNextPage"] == true {
            body["pageInfo"]["endCursor"]
                .as_str()
                .filter(|c| !c.is_empty())
                .map(str::to_owned)
        } else {
            None
        };
        if next.is_none() || found.len() >= TICKETS {
            found.truncate(TICKETS);
            return Some(Ok((found, next.is_some())));
        }
        after = json!(next);
    }
}

/// `categoryOfState`: started in progress, completed and canceled done, the rest to do.
fn category(state_type: &str) -> &'static str {
    match state_type {
        "started" => "indeterminate",
        "completed" | "canceled" => "done",
        _ => "new",
    }
}

/// The row's `read`: what the view lists now, its cycle found again.
pub fn read(s: &Sources, view: &Value) -> Got<Value> {
    let mut filter = json!({});
    if let Some(p) = view["project"].as_str().filter(|p| !p.is_empty()) {
        filter["project"] = json!({"id": {"eq": p}});
    }
    if view["everyone"] != true {
        filter["assignee"] = json!({"isMe": {"eq": true}});
    }
    if view["showDone"] != true {
        filter["state"] = json!({"type": {"nin": ["completed", "canceled"]}});
    }
    let mut sprints = None;
    if let Some(team) = view["team"].as_str() {
        let found = got!(cycles(s, team));
        let next = view["cycle"] == "next";
        let cycle = &found[if next { "next" } else { "current" }];
        if !cycle.is_object() {
            let name = view["teamName"]
                .as_str()
                .or(view["teamKey"].as_str())
                .unwrap_or(team);
            let which = if next { "next" } else { "active" };
            let note = format!("No {which} cycle in team {name}");
            return Some(Ok(json!({"tickets": [], "note": note})));
        }
        filter["cycle"] = json!({"id": {"eq": cycle["id"]}});
        sprints = Some(json!([cycle["name"]]));
    }
    let custom = view["customView"].as_str();
    let (found, more) = got!(issues(s, &filter, custom));
    let tickets: Vec<Value> = found
        .iter()
        .map(|i| {
            let mut t = json!({
                "key": i["identifier"],
                "summary": i["title"],
                "status": i["state"]["name"],
                "category": category(i["state"]["type"].as_str().unwrap_or_default()),
            });
            if i["priority"].as_f64().is_some_and(|p| p != 0.0) {
                t["priority"] = i["priorityLabel"].clone();
            }
            if i["assignee"].is_object() {
                t["assignee"] = i["assignee"]["name"].clone();
                t["assigneeId"] = i["assignee"]["id"].clone();
            }
            t["url"] = i["url"].clone();
            t
        })
        .collect();
    let sent = crate::js_json::compact(&filter);
    let query = match custom {
        Some(c) => format!("customView(id: \"{c}\") issues(filter: {sent})"),
        None => format!("issues(filter: {sent})"),
    };
    let mut out = json!({"tickets": tickets, "query": query});
    if let Some(sp) = sprints {
        out["sprints"] = sp;
    }
    out["more"] = json!(more);
    Some(Ok(out))
}

/// The provider's `team`: what team `input` (its key or id) can follow, its cycles, open
/// projects, and the custom views on it or on no team.
pub fn team_info(s: &Sources, input: &str) -> Got<Value> {
    let found = got!(team(s, input));
    let id = found["id"].as_str()?.to_owned();
    // Promise.all: both reads are sent before the first failure answers.
    let (work, views) = (team_work(s, &id)?, custom_views(s)?);
    let work = got!(Some(work));
    let views: Vec<Value> = got!(Some(views))
        .into_iter()
        .filter(|v| !v["team"].is_object() || v["team"]["id"] == found["id"])
        .collect();
    Some(Ok(
        json!({"team": found, "cycles": work["cycles"], "projects": work["projects"], "views": views}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(input: &str) -> Option<Result<String, String>> {
        id_of(input, "project").map(|r| r.map_err(|f| f.message))
    }

    #[test]
    fn links_name_their_slug_id() {
        let ok = |s: &str| Some(Ok(s.to_owned()));
        assert_eq!(id(" abc "), ok("abc"));
        assert_eq!(
            id("https://linear.app/harbor/project/tide-work-9f1e/overview"),
            ok("9f1e")
        );
        assert_eq!(
            id("HTTPS://user@LINEAR.APP:443/harbor/project/tide"),
            ok("tide")
        );
        assert_eq!(
            id("https://linear.app/harbor/view/x"),
            Some(Err(
                "https://linear.app/harbor/view/x is not a Linear project link".into()
            ))
        );
        assert!(matches!(
            id("https://example.com/harbor/project/x"),
            Some(Err(_))
        ));
        assert!(matches!(
            id("https://linear.app:8443/harbor/project/x"),
            Some(Err(_))
        ));
        assert_eq!(id("https://linear.app/h/x/../project/y"), None);
        assert!(is_uuid("0f8fad5b-d9cb-469f-a165-70867728950e") && !is_uuid("ENG"));
    }
}
