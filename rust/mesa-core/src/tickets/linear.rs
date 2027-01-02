//! Linear's row of the ticket providers (tickets/linear-provider.ts over sources/linear-teams.ts
//! and sources/linear-tickets.ts): a view over a team's cycle, a project or a custom view, what it
//! lists now, the signed-in account, and the teams, cycles, projects and custom views a view
//! picks from; one issue whole for its panel, and Mesa's writes to Linear: an issue's assignee,
//! its state and a comment on it.

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;
use crate::shared::formats::schema::js_trim;
use crate::sources::calls::{linear, nullish, text_of};
use crate::sources::fetch::{Got, Sources};
use crate::tickets::columns;
use crate::tickets::jira::got;
use crate::tickets::label::label;
use crate::tickets::scope_id::{self, ScopeId};

/// How many teams, projects or custom views one read lists.
const LIST: usize = 100;
/// How many issues one query asks for, and one read lists at most.
const ISSUES_PAGE: usize = 50;
const TICKETS: usize = 100;
const TEAM: &str = "id key name color";
const CYCLE: &str = "id number name startsAt endsAt";
const LISTED: &str =
    "identifier title url priority priorityLabel state { id name type color } assignee { id name }";
/// What tells that an issue changed: a comment may leave its `updatedAt` as it was.
const ACTIVITY: &str = "updatedAt labels { nodes { name } } comments(first: 1) { nodes { id } }";
/// Where a listed issue is, beside its cycle.
const PLACE: &str = "team { id key name } project { id name }";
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

/// Cycle 42 when it has no name.
pub(super) fn cycle_name(c: &Value) -> String {
    let named = c["name"].as_str().filter(|n| !n.is_empty());
    named.map_or_else(
        || {
            let n = c["number"].as_f64().unwrap_or_default();
            format!("Cycle {}", crate::shared::formats::js_json::number(n))
        },
        str::to_owned,
    )
}

/// `toCycle`.
fn to_cycle(c: &Value) -> Value {
    json!({"id": c["id"], "name": cycle_name(c), "startsAt": c["startsAt"], "endsAt": c["endsAt"]})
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
    teams.sort_by(|a, b| {
        crate::shared::text::collate::locale_cmp(
            a["name"].as_str().unwrap_or_default(),
            b["name"].as_str().unwrap_or_default(),
        )
    });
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
    if !lower.starts_with("https://") && !lower.starts_with("http://") {
        return Some(Ok(text.to_owned()));
    }
    // URL.parse: a link it refuses names no slug.
    let path = match crate::shared::net::web_url::parse(text)? {
        Ok(url) if url.host == "linear.app" => url.path,
        _ => "",
    };
    let segments: Vec<&str> = path.split('/').skip(1).collect();
    let word = |p: &&str| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    };
    let slug = match segments.as_slice() {
        [space, k, slug, ..] if word(space) && *k == kind && word(slug) => Some(*slug),
        _ => None,
    };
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
    crate::sources::accounts::account(s, "linear")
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
    if let Err(message) = crate::tickets::views::checked_view(&first) {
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
        && maybe(i, "cycle", cycle_ok)
}

fn page_ok(p: &Value) -> bool {
    let info = &p["pageInfo"];
    p.is_object()
        && list_of(&p["nodes"], issue_ok)
        && info.is_object()
        && info["hasNextPage"].is_boolean()
        && nullish(info, "endCursor")
}

/// The cursor of the page after the one `info` ends, when there is one.
pub(super) fn next_cursor(info: &Value) -> Option<&str> {
    info["endCursor"]
        .as_str()
        .filter(|c| !c.is_empty() && info["hasNextPage"] == true)
}

/// `linearIssues`: the issues `filter` keeps, in custom view `view` when given, a page
/// at a time up to TICKETS, and the cursor of what follows them; with `at`, the page after it.
fn issues(
    s: &Sources,
    filter: &Value,
    view: Option<&str>,
    at: Option<&str>,
) -> Got<(Vec<Value>, Option<String>)> {
    let page = format!(
        "first: $first, after: $after, filter: $filter, orderBy: updatedAt) {{ nodes {{ {LISTED} {ACTIVITY} {PLACE} cycle {{ {CYCLE} }} }} pageInfo {{ hasNextPage endCursor }} }}"
    );
    let mut found: Vec<Value> = Vec::new();
    let mut after = at
        .filter(|a| !a.is_empty())
        .map_or(Value::Null, |a| json!(a));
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
        let next = next_cursor(&body["pageInfo"]).map(str::to_owned);
        if next.is_none() || at.is_some() || found.len() >= TICKETS {
            return Some(Ok((found, next)));
        }
        after = json!(next);
    }
}

/// `categoryOfState`: started in progress, completed and canceled done, the rest to do.
fn category(state_type: &str) -> &'static str {
    match state_type {
        "started" => "indeterminate",
        "completed" | "canceled" | "duplicate" => "done",
        _ => "new",
    }
}

/// A team as a Tracker scope.
fn scope(team: &Value) -> Value {
    json!({"id": scope_id::id_of("linear", "", "team", s_of(&team["id"])), "key": team["key"], "name": team["name"]})
}

/// The workspace's teams as Tracker scopes, and whether there are more.
pub(super) fn scopes(s: &Sources) -> Got<(Vec<Value>, bool)> {
    let teams = got!(teams(s));
    Some(Ok((teams.iter().map(scope).collect(), teams.len() >= LIST)))
}

/// The scopes in team `scope`, and whether there are more: its current and next cycles, and its
/// open projects.
pub(super) fn scopes_in(s: &Sources, scope: &ScopeId) -> Got<(Vec<Value>, bool)> {
    if scope.kind != "team" {
        return Some(Ok((Vec::new(), false)));
    }
    let team = &scope.id;
    let work = got!(team_work(s, team));
    let part = |kind: &str, id: &str, x: &Value| json!({"id": scope_id::id_of("linear", team, kind, id), "name": x["name"], "kind": kind});
    let cycles = ["current", "next"].into_iter().filter_map(|which| {
        let cycle = work["cycles"].get(which)?;
        Some(part("cycle", which, cycle))
    });
    let projects = work["projects"].as_array()?;
    let named = projects.iter().map(|p| part("project", s_of(&p["id"]), p));
    Some(Ok((cycles.chain(named).collect(), projects.len() >= LIST)))
}

/// The row's `read`: what the view lists now, its cycle found again; with `at`, the page after
/// it. A view of `scope`, a team's id, is of every cycle and none.
pub fn read(s: &Sources, view: &Value, at: Option<&str>) -> Got<Value> {
    let mut filter = json!({});
    if let Some(team) = view["scope"].as_str() {
        filter["team"] = json!({"id": {"eq": team}});
    }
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
            let name = view["teamName"].as_str().or(view["teamKey"].as_str());
            let team = name.map(|n| format!(" {n}")).unwrap_or_default();
            let which = if next { "next" } else { "active" };
            let note = format!("No {which} cycle in team{team}");
            return Some(Ok(json!({"tickets": [], "note": note})));
        }
        filter["cycle"] = json!({"id": {"eq": cycle["id"]}});
        sprints = Some(json!([cycle["name"]]));
    }
    let custom = view["customView"].as_str();
    let (found, next) = got!(issues(s, &filter, custom, at));
    let tickets: Vec<Value> = found
        .iter()
        .map(|i| {
            let mut t = json!({
                "key": i["identifier"],
                "summary": i["title"],
                "status": i["state"]["name"],
                "category": category(i["state"]["type"].as_str().unwrap_or_default()),
            });
            if i["state"]["id"].is_string() {
                t["statusId"] = i["state"]["id"].clone();
            }
            if i["priority"].as_f64().is_some_and(|p| p != 0.0) {
                t["priority"] = i["priorityLabel"].clone();
            }
            if i["assignee"].is_object() {
                t["assignee"] = i["assignee"]["name"].clone();
                t["assigneeId"] = i["assignee"]["id"].clone();
            }
            t["url"] = i["url"].clone();
            let labels = i["labels"]["nodes"].as_array().into_iter().flatten();
            let labels: Vec<&Value> = labels.map(|l| &l["name"]).collect();
            let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
            let newest = text(&i["comments"]["nodes"][0]["id"]);
            let updated = format!("{} {newest}", text(&i["updatedAt"]));
            t["activity"] = json!({"updated": updated, "labels": labels});
            let cycle = i["cycle"].is_object().then(|| to_cycle(&i["cycle"]));
            let project = &i["project"];
            t["place"] = json!({
                "scope": scope(&i["team"]),
                "sprint": cycle.map(|c| json!({"id": c["id"], "name": c["name"]})),
                "epic": project.is_object().then(|| json!({"id": project["id"], "name": project["name"]})),
            });
            t
        })
        .collect();
    let sent = crate::shared::formats::js_json::compact(&filter);
    let query = match custom {
        Some(c) => format!("customView(id: \"{c}\") issues(filter: {sent})"),
        None => format!("issues(filter: {sent})"),
    };
    let mut out = json!({"tickets": tickets, "query": query});
    if let Some(sp) = sprints {
        out["sprints"] = sp;
    }
    out["more"] = json!(next.is_some());
    out["next"] = json!(next);
    Some(Ok(out))
}

/// Linear's order of a workflow's states, by type: a state's position counts within its type.
const TYPES: [&str; 7] = [
    "triage",
    "backlog",
    "unstarted",
    "started",
    "completed",
    "canceled",
    "duplicate",
];

/// The workflow states of the teams `view` lists issues of, in Linear's order; none for a custom
/// view on no team, and for every team at once.
pub(super) fn columns(s: &Sources, view: &Value) -> Got<Option<Vec<Value>>> {
    const STATES: &str = "states { nodes { id name type color position } }";
    let id = |k: &str| view[k].as_str().filter(|id| !id.is_empty());
    let (id, query) = if let Some(team) = id("team").or(id("scope")) {
        let query = format!("query TicketColumns($id: String!) {{ team(id: $id) {{ {STATES} }} }}");
        (team, query)
    } else if let Some(project) = id("project") {
        let query = format!(
            "query TicketColumns($id: String!) {{ project(id: $id) {{ teams(first: 10) {{ nodes {{ {STATES} }} }} }} }}"
        );
        (project, query)
    } else if let Some(custom) = id("customView") {
        let query = format!(
            "query TicketColumns($id: String!) {{ customView(id: $id) {{ team {{ {STATES} }} }} }}"
        );
        (custom, query)
    } else {
        return Some(Ok(None));
    };
    let teams = |d: &Value| -> Vec<Value> {
        match &d["project"]["teams"]["nodes"] {
            Value::Array(teams) => teams.clone(),
            _ => [&d["team"], &d["customView"]["team"]]
                .into_iter()
                .filter(|team| team.is_object())
                .cloned()
                .collect(),
        }
    };
    let data = got!(linear(
        s,
        &query,
        json!({"id": id}),
        "Linear workflow states",
        |d| {
            teams(d).iter().all(|team| {
                list_of(&team["states"]["nodes"], |n| {
                    text_of(n, "id")
                        && text_of(n, "name")
                        && text_of(n, "type")
                        && nullish(n, "color")
                        && n["position"].is_number()
                })
            })
        }
    ));
    let teams = teams(&data);
    let mut states: Vec<&Value> = teams
        .iter()
        .filter_map(|team| team["states"]["nodes"].as_array())
        .flatten()
        .collect();
    let place = |n: &Value| {
        let of = TYPES.iter().position(|t| n["type"] == *t);
        (of.unwrap_or(TYPES.len()), n["position"].as_f64())
    };
    states.sort_by(|a, b| {
        place(a)
            .partial_cmp(&place(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let of = |n: &Value| {
        columns::of_status(
            &n["id"],
            &n["name"],
            category(s_of(&n["type"])),
            &n["color"],
        )
    };
    let all = columns::joined(states.into_iter().map(of));
    Some(Ok((!all.is_empty()).then_some(all)))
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

/// An issue's first page of comments, in a query that takes `$after: String` (linear-item.ts).
const COMMENTS: &str = "comments(first: 50, after: $after) { nodes { body createdAt user { name } } pageInfo { hasNextPage endCursor } }";

fn comments_ok(p: &Value) -> bool {
    let info = &p["pageInfo"];
    p.is_object()
        && list_of(&p["nodes"], |c| {
            c.is_object()
                && text_of(c, "body")
                && text_of(c, "createdAt")
                && maybe(c, "user", |u| u.is_object() && text_of(u, "name"))
        })
        && info.is_object()
        && info["hasNextPage"].is_boolean()
        && nullish(info, "endCursor")
}

/// `allComments`: every comment of issue `id`, its first page `first` read with the issue,
/// oldest first; `None` for an order collation cannot vouch for.
fn all_comments(s: &Sources, id: &str, first: &Value, what: &str) -> Got<Vec<Value>> {
    let mut comments = first["nodes"].as_array()?.clone();
    let mut page = first["pageInfo"].clone();
    while let Some(after) = next_cursor(&page) {
        let query = format!(
            "query IssueComments($id: String!, $after: String) {{ issue(id: $id) {{ {COMMENTS} }} }}"
        );
        let next = got!(linear(
            s,
            &query,
            json!({"id": id, "after": after}),
            &format!("{what}'s comments"),
            |d| d["issue"].is_object() && comments_ok(&d["issue"]["comments"])
        ));
        comments.extend(
            next["issue"]["comments"]["nodes"]
                .as_array()?
                .iter()
                .cloned(),
        );
        page = next["issue"]["comments"]["pageInfo"].clone();
    }
    comments.sort_by(|a, b| {
        crate::shared::text::collate::locale_cmp(s_of(&a["createdAt"]), s_of(&b["createdAt"]))
    });
    Some(Ok(comments))
}

fn s_of(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// `isLinearIdentifier`: ENG-123.
pub(crate) fn is_identifier(text: &str) -> bool {
    text.split_once('-').is_some_and(|(team, n)| {
        !team.is_empty()
            && team.bytes().all(|b| b.is_ascii_alphanumeric())
            && !n.is_empty()
            && n.bytes().all(|b| b.is_ascii_digit())
    })
}

/// The row's `key`: `input` as an issue identifier, upper-cased.
pub fn key(input: &str) -> Result<String, Failure> {
    let text = crate::shared::formats::schema::js_trim(input);
    if !is_identifier(text) {
        let message = format!("{input} is not a Linear issue identifier, such as ENG-123");
        return Err(Failure::new("usage", message));
    }
    Ok(text.to_ascii_uppercase())
}

/// The row's `show` (`linearIssue`): issue `key` whole, every comment oldest first, and
/// whether it is the person's.
pub fn show(s: &Sources, key: &str) -> Got<Value> {
    let what = format!("Linear issue {key}");
    let query = format!(
        "query TicketIssue($id: String!, $after: String) {{ issue(id: $id) {{ {LISTED}\n      description createdAt updatedAt creator {{ name }} estimate labels {{ nodes {{ name color }} }} cycle {{ {CYCLE} }} project {{ name }}\n      team {{ key name }} {COMMENTS} }} }}"
    );
    // Read together, as Promise.all does: both are asked whatever the other answers.
    let issue = linear(s, &query, json!({"id": key}), &what, |d| {
        let i = &d["issue"];
        issue_ok(i)
            && nullish(i, "description")
            && nullish(i, "createdAt")
            && nullish(i, "updatedAt")
            && maybe(i, "creator", |c| c.is_object() && text_of(c, "name"))
            && maybe(i, "estimate", Value::is_number)
            && i["labels"].is_object()
            && list_of(&i["labels"]["nodes"], |l| {
                l.is_object() && text_of(l, "name") && nullish(l, "color")
            })
            && maybe(i, "cycle", cycle_ok)
            && maybe(i, "project", |p| p.is_object() && text_of(p, "name"))
            && i["team"].is_object()
            && text_of(&i["team"], "key")
            && text_of(&i["team"], "name")
            && comments_ok(&i["comments"])
    });
    let issue = match issue {
        Some(Ok(data)) => {
            all_comments(s, key, &data["issue"]["comments"], &what).map(|c| c.map(|c| (data, c)))
        }
        other => other.map(|r| r.map(|d| (d, Vec::new()))),
    };
    let me = me(s);
    let (data, comments) = got!(issue);
    let me = got!(me);
    let i = &data["issue"];
    let mut out = json!({
        "key": i["identifier"],
        "summary": i["title"],
        "status": i["state"]["name"],
        "category": category(s_of(&i["state"]["type"])),
    });
    if i["assignee"].is_object() {
        out["assignee"] = json!({"name": i["assignee"]["name"], "accountId": i["assignee"]["id"]});
    }
    out["priority"] = i["priorityLabel"].clone();
    out["priorityLevel"] = i["priority"].clone();
    let labels: Vec<Value> = i["labels"]["nodes"]
        .as_array()?
        .iter()
        .map(|l| label(&l["name"], &l["color"]))
        .collect();
    out["labels"] = json!(labels);
    if i["cycle"].is_object() {
        out["cycle"] = to_cycle(&i["cycle"]);
    }
    if i["estimate"].is_number() {
        out["estimate"] = i["estimate"].clone();
    }
    if i["project"].is_object() {
        out["project"] = i["project"]["name"].clone();
    }
    out["team"] = i["team"]["name"].clone();
    if i["creator"].is_object() {
        out["reporter"] = i["creator"]["name"].clone();
    }
    if i["createdAt"].is_string() {
        out["created"] = i["createdAt"].clone();
    }
    if i["updatedAt"].is_string() {
        out["updated"] = i["updatedAt"].clone();
    }
    out["description"] = json!(s_of(&i["description"]));
    let said: Vec<Value> = comments
        .iter()
        .map(|c| {
            json!({
                "author": c["user"]["name"].as_str().unwrap_or("Someone"),
                "created": c["createdAt"],
                "markdown": c["body"],
            })
        })
        .collect();
    out["comments"] = json!(said);
    out["url"] = i["url"].clone();
    out["mine"] = json!(i["assignee"].is_object() && i["assignee"]["id"] == me["id"]);
    Some(Ok(out))
}

/// The row's `assign` (`assignLinearIssue`): issue `key`'s assignee becomes the person,
/// whose name it answers.
pub fn assign(s: &Sources, key: &str) -> Got<String> {
    let me = got!(me(s));
    let id = me["id"].as_str()?;
    let data = got!(linear(
        s,
        "mutation TicketAssign($id: String!, $assignee: String!) { issueUpdate(id: $id, input: { assigneeId: $assignee }) { success issue { assignee { id name } } } }",
        json!({"id": key, "assignee": id}),
        &format!("Assigning {key}"),
        |d| {
            let u = &d["issueUpdate"];
            u.is_object()
                && u["success"].is_boolean()
                && maybe(u, "issue", |i| {
                    i.is_object()
                        && maybe(i, "assignee", |a| {
                            a.is_object() && text_of(a, "id") && text_of(a, "name")
                        })
                })
        }
    ));
    let u = &data["issueUpdate"];
    let assignee = &u["issue"]["assignee"];
    if u["success"] != true || assignee["id"] != id {
        let message = format!("Linear did not assign {key} to you");
        return Some(Err(Failure::internal(message)));
    }
    Some(Ok(s_of(&assignee["name"]).to_owned()))
}

/// The row's `reachable`: issue `key`'s workflow state, and its team's, that one too, by position.
pub fn reachable(s: &Sources, key: &str) -> Got<Value> {
    let data = got!(linear(
        s,
        "query TicketWorkflow($id: String!) { issue(id: $id) { state { name type } team { states { nodes { id name type position } } } } }",
        json!({"id": key}),
        &format!("Linear issue {key}"),
        |d| {
            let i = &d["issue"];
            let state = &i["state"];
            i.is_object()
                && state.is_object()
                && text_of(state, "name")
                && text_of(state, "type")
                && nullish(state, "color")
                && i["team"].is_object()
                && i["team"]["states"].is_object()
                && list_of(&i["team"]["states"]["nodes"], |n| {
                    n.is_object()
                        && text_of(n, "id")
                        && text_of(n, "name")
                        && text_of(n, "type")
                        && n["position"].is_number()
                })
        }
    ));
    let issue = &data["issue"];
    let mut states: Vec<&Value> = issue["team"]["states"]["nodes"]
        .as_array()?
        .iter()
        .collect();
    states.sort_by(|a, b| {
        let (a, b) = (a["position"].as_f64(), b["position"].as_f64());
        a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal)
    });
    let to: Vec<Value> = states
        .into_iter()
        .map(|n| json!({"id": n["id"], "name": n["name"], "category": category(s_of(&n["type"]))}))
        .collect();
    let now = &issue["state"];
    Some(Ok(
        json!({"status": now["name"], "category": category(s_of(&now["type"])), "to": to}),
    ))
}

/// A mutation that answers no more than whether `field` succeeded; `refused` when it did not.
fn changed(
    s: &Sources,
    field: &str,
    mutation: &str,
    variables: Value,
    what: &str,
    refused: String,
) -> Got<()> {
    let data = got!(linear(s, mutation, variables, what, |d| {
        d[field].is_object() && d[field]["success"].is_boolean()
    }));
    if data[field]["success"] != true {
        return Some(Err(Failure::internal(refused)));
    }
    Some(Ok(()))
}

/// The row's `move_to`: issue `key` moved to the workflow state `to` (of `reachable`).
pub fn move_to(s: &Sources, key: &str, to: &Value) -> Got<String> {
    let name = s_of(&to["name"]);
    got!(changed(
        s,
        "issueUpdate",
        "mutation TicketMove($id: String!, $state: String!) { issueUpdate(id: $id, input: { stateId: $state }) { success } }",
        json!({"id": key, "state": to["id"]}),
        &format!("Moving {key} to {name}"),
        format!("Linear did not move {key} to {name}"),
    ));
    Some(Ok(name.to_owned()))
}

/// The row's `comment`: `text` as a comment on issue `key`, which the mutation takes by its own id.
pub fn comment(s: &Sources, key: &str, text: &str) -> Got<()> {
    let found = got!(linear(
        s,
        "query TicketId($id: String!) { issue(id: $id) { id } }",
        json!({"id": key}),
        &format!("Linear issue {key}"),
        |d| d["issue"].is_object() && text_of(&d["issue"], "id")
    ));
    got!(changed(
        s,
        "commentCreate",
        "mutation TicketComment($id: String!, $body: String!) { commentCreate(input: { issueId: $id, body: $body }) { success } }",
        json!({"id": found["issue"]["id"], "body": text}),
        &format!("Commenting on {key}"),
        format!("Linear did not add the comment to {key}"),
    ));
    Some(Ok(()))
}

/// linear-item.ts `ISSUE`.
const ITEM_ISSUE: &str = "query Issue($id: String!, $after: String) { issue(id: $id) {
  identifier title description updatedAt createdAt priorityLabel estimate dueDate
  state { name } team { name } project { name } cycle { number name } assignee { name }
  labels { nodes { name } } ";

/// linear-item.ts `PROJECT`.
const ITEM_PROJECT: &str = "query Project($id: String!) { project(id: $id) {
  name description content updatedAt status { name } lead { name } startDate targetDate
  teams { nodes { name } } } }";

fn named(v: &Value, k: &str) -> bool {
    maybe(v, k, |x| x.is_object() && text_of(x, "name"))
}

/// linear-item.ts `linearItem`: the issue, project or document `r`'s URL names, as an item; none
/// when unchanged since `previous` (its `updatedAt`).
pub fn item(
    s: &Sources,
    r: &crate::sources::items::links::ItemRef,
    previous: Option<&str>,
) -> Got<Option<crate::sources::items::links::Item>> {
    use crate::sources::items::links::{Item, facts};
    let path = crate::shared::net::web_url::parse(&r.url)?.ok()?.path;
    let Some((_, kind, slug)) = crate::sources::items::links::linear_link(path) else {
        let message = format!("{} is not a Linear issue, project or document", r.url);
        return Some(Err(Failure::new("usage", message)));
    };
    let id = if kind == "issue" {
        slug.clone()
    } else {
        slug.rsplit('-').next().unwrap_or(&slug).to_owned()
    };
    let text = |v: &Value| v.as_str().map(str::to_owned);
    let name = |v: &Value| text(&v["name"]);
    let unchanged = |raw: &Value| previous.is_some_and(|p| raw["updatedAt"] == p);
    match kind {
        "issue" => {
            let what = format!("Linear issue {id}");
            let query = format!("{ITEM_ISSUE}{COMMENTS} }} }}");
            let data = got!(linear(s, &query, json!({"id": id}), &what, |d| {
                let i = &d["issue"];
                i.is_object()
                    && text_of(i, "identifier")
                    && text_of(i, "title")
                    && nullish(i, "description")
                    && text_of(i, "updatedAt")
                    && text_of(i, "createdAt")
                    && nullish(i, "priorityLabel")
                    && maybe(i, "estimate", Value::is_number)
                    && nullish(i, "dueDate")
                    && ["state", "team", "project", "assignee"]
                        .iter()
                        .all(|k| named(i, k))
                    && maybe(i, "cycle", |c| {
                        c.is_object() && c["number"].is_number() && nullish(c, "name")
                    })
                    && i["labels"].is_object()
                    && list_of(&i["labels"]["nodes"], |l| {
                        l.is_object() && text_of(l, "name")
                    })
                    && comments_ok(&i["comments"])
            }));
            let raw = &data["issue"];
            if unchanged(raw) {
                return Some(Ok(None));
            }
            let comments = got!(all_comments(s, &id, &raw["comments"], &what));
            let cycle = raw["cycle"].is_object().then(|| cycle_name(&raw["cycle"]));
            let estimate = raw["estimate"].as_f64().map(|n| {
                crate::shared::formats::js_json::compact(&crate::shared::formats::js_json::number(
                    n,
                ))
            });
            let labels: Vec<&str> = raw["labels"]["nodes"]
                .as_array()?
                .iter()
                .filter_map(|l| l["name"].as_str())
                .collect();
            let lines = facts(&[
                ("Status", name(&raw["state"])),
                ("Team", name(&raw["team"])),
                ("Project", name(&raw["project"])),
                ("Cycle", cycle),
                ("Assignee", name(&raw["assignee"])),
                ("Priority", text(&raw["priorityLabel"])),
                ("Estimate", estimate),
                ("Labels", Some(labels.join(", "))),
                ("Due", text(&raw["dueDate"])),
                ("Created", text(&raw["createdAt"])),
                ("Updated", text(&raw["updatedAt"])),
            ]);
            let discussion: Vec<String> = comments
                .iter()
                .map(|c| {
                    format!(
                        "### {}, {}\n\n{}",
                        c["user"]["name"].as_str().unwrap_or("Someone"),
                        s_of(&c["createdAt"]),
                        js_trim(s_of(&c["body"]))
                    )
                })
                .collect();
            let description = js_trim(raw["description"].as_str().unwrap_or_default());
            Some(Ok(Some(Item {
                title: format!("{}: {}", s_of(&raw["identifier"]), s_of(&raw["title"])),
                markdown: crate::sources::items::links::ticket_markdown(
                    lines,
                    description,
                    &discussion,
                ),
                revision: text(&raw["updatedAt"]),
            })))
        }
        "project" => {
            let what = format!("Linear project {id}");
            let data = got!(linear(s, ITEM_PROJECT, json!({"id": id}), &what, |d| {
                let p = &d["project"];
                p.is_object()
                    && text_of(p, "name")
                    && nullish(p, "description")
                    && nullish(p, "content")
                    && text_of(p, "updatedAt")
                    && named(p, "status")
                    && named(p, "lead")
                    && nullish(p, "startDate")
                    && nullish(p, "targetDate")
                    && p["teams"].is_object()
                    && list_of(&p["teams"]["nodes"], |t| {
                        t.is_object() && text_of(t, "name")
                    })
            }));
            let raw = &data["project"];
            if unchanged(raw) {
                return Some(Ok(None));
            }
            let teams: Vec<&str> = raw["teams"]["nodes"]
                .as_array()?
                .iter()
                .filter_map(|t| t["name"].as_str())
                .collect();
            let mut sections = vec![facts(&[
                ("Status", name(&raw["status"])),
                ("Lead", name(&raw["lead"])),
                ("Teams", Some(teams.join(", "))),
                ("Start", text(&raw["startDate"])),
                ("Target", text(&raw["targetDate"])),
                ("Updated", text(&raw["updatedAt"])),
            ])];
            let summary = js_trim(raw["description"].as_str().unwrap_or_default());
            if !summary.is_empty() {
                sections.push(format!("## Summary\n\n{summary}"));
            }
            let content = js_trim(raw["content"].as_str().unwrap_or_default());
            let content = if content.is_empty() { "None." } else { content };
            sections.push(format!("## Description\n\n{content}"));
            Some(Ok(Some(Item {
                title: s_of(&raw["name"]).to_owned(),
                markdown: sections.join("\n\n"),
                revision: text(&raw["updatedAt"]),
            })))
        }
        _ => {
            let query =
                "query Document($id: String!) { document(id: $id) { title content updatedAt } }";
            let data = got!(linear(
                s,
                query,
                json!({"id": id}),
                &format!("Linear document {id}"),
                |d| {
                    let x = &d["document"];
                    x.is_object()
                        && text_of(x, "title")
                        && nullish(x, "content")
                        && text_of(x, "updatedAt")
                }
            ));
            let raw = &data["document"];
            if unchanged(raw) {
                return Some(Ok(None));
            }
            let title = s_of(&raw["title"]);
            Some(Ok(Some(Item {
                title: if title.is_empty() { "Untitled" } else { title }.to_owned(),
                markdown: js_trim(raw["content"].as_str().unwrap_or_default()).to_owned(),
                revision: text(&raw["updatedAt"]),
            })))
        }
    }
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
