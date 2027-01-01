//! The Atlassian connection as Tasks reads Jira (tickets/jira-access.ts,
//! tickets/jira-provider.ts, sources/jira-tickets.ts, sources/atlassian.ts): the site a call
//! names, the signed-in account, boards and their sprints, saved filters, fields, and the tickets
//! a view's JQL finds; one issue whole for its panel (sources/jira.ts `readJiraIssue`), and Mesa's
//! writes to Jira: an issue's assignee, its move to another status and a comment on it.

pub(super) mod view;

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::shared::net::http::{Response, encode_uri_component as enc};
use crate::sources::fetch::{Got, Sources};
use crate::tickets::scope_id::{self, ScopeId};
use crate::tickets::views;

pub const API: &str = "https://api.atlassian.com";
const PAGE: usize = 50;
pub const TICKETS: usize = 100;

pub(super) fn jira_api(site: &str) -> String {
    format!("{API}/ex/jira/{site}/rest/api/3")
}
/// Issue `key` in the API of `site`, by its id.
pub(super) fn issue_api(site: &str, key: &str) -> String {
    format!("{}/issue/{}", jira_api(site), enc(key))
}
fn agile_api(site: &str) -> String {
    format!("{API}/ex/jira/{site}/rest/agile/1.0")
}

/// `siteOrigin`: a site's web address, with no trailing slash.
fn site_origin(site: &Value) -> String {
    site["url"]
        .as_str()
        .unwrap_or_default()
        .trim_end_matches('/')
        .to_owned()
}

/// `issueUrl`.
fn issue_url(site: &Value, key: &str) -> String {
    format!("{}/browse/{key}", site_origin(site))
}

/// A JS `String(x)` of a JSON value inside `Array.prototype.join`: null is empty.
fn joined(items: &[Value], separator: &str) -> String {
    items
        .iter()
        .map(|v| match v {
            Value::Null => String::new(),
            Value::String(s) => s.clone(),
            Value::Number(n) => {
                crate::shared::formats::js_json::number(n.as_f64().unwrap_or_default()).to_string()
            }
            Value::Bool(b) => b.to_string(),
            Value::Array(a) => joined(a, ","),
            Value::Object(_) => "[object Object]".into(),
        })
        .collect::<Vec<_>>()
        .join(separator)
}

/// `jiraJson`: a 2xx body checked by `shape`, else Jira's own error messages.
fn jira_json(
    response: Response,
    what: &str,
    shape: impl Fn(&Value) -> bool,
) -> Result<Value, Failure> {
    let body = response.json().flatten();
    if !response.ok() {
        let messages = body
            .as_ref()
            .and_then(|b| b.get("errorMessages"))
            .and_then(Value::as_array)
            .map(|m| joined(m, " "))
            .unwrap_or_default();
        let code = if response.status == 404 {
            "not_found"
        } else {
            "internal"
        };
        let tail = if messages.is_empty() {
            String::new()
        } else {
            format!(": {messages}")
        };
        return Err(Failure::new(
            code,
            format!("{what} answered HTTP {}{tail}", response.status),
        ));
    }
    match body {
        Some(b) if shape(&b) => Ok(b),
        _ => Err(Failure::internal(format!(
            "{what} answered an unexpected body"
        ))),
    }
}

/// `readJson`: a 2xx body checked by `shape`, else core's plain errors.
pub fn read_json(
    response: Response,
    what: &str,
    shape: impl Fn(&Value) -> bool,
) -> Result<Value, Failure> {
    if !response.ok() {
        return Err(Failure::internal(format!(
            "{what} answered HTTP {}",
            response.status
        )));
    }
    match response.json().flatten() {
        Some(b) if shape(&b) => Ok(b),
        _ => Err(Failure::internal(format!(
            "{what} answered an unexpected body"
        ))),
    }
}

fn is_str(v: &Value, k: &str) -> bool {
    v.get(k).is_some_and(Value::is_string)
}
fn opt_str(v: &Value, k: &str) -> bool {
    v.get(k).is_none_or(Value::is_string)
}
fn is_num(v: &Value, k: &str) -> bool {
    v.get(k).is_some_and(Value::is_number)
}
fn list_of(v: &Value, k: &str, item: impl Fn(&Value) -> bool) -> bool {
    v.get(k)
        .and_then(Value::as_array)
        .is_some_and(|a| a.iter().all(|x| x.is_object() && item(x)))
}

macro_rules! got {
    ($e:expr) => {
        match $e? {
            Ok(v) => v,
            Err(f) => return Some(Err(f)),
        }
    };
}
pub(crate) use got;

/// `siteOf`: the site `name` (its name or cloud id), or the one site the connection reaches.
pub fn site_of(s: &Sources, name: Option<&str>) -> Got<Value> {
    let sites = got!(s.reached("atlassian"));
    if let Some(name) = name.filter(|n| !n.is_empty()) {
        let found = sites
            .iter()
            .find(|x| x["id"] == name || x["name"].as_str().is_some_and(|n| views::same(n, name)));
        return Some(found.cloned().ok_or_else(|| {
            Failure::new("not_found", format!("Atlassian reaches no site {name}"))
        }));
    }
    if sites.len() == 1 {
        return Some(Ok(sites[0].clone()));
    }
    let names: Vec<&str> = sites.iter().filter_map(|x| x["name"].as_str()).collect();
    Some(Err(Failure::new(
        "usage",
        format!("pass --site: Atlassian reaches {}", names.join(", ")),
    )))
}

/// `atlassianAccount`: the signed-in account.
pub fn me(s: &Sources) -> Got<Value> {
    let response = got!(s.get("atlassian", &format!("{API}/me")));
    let body = read_json(response, "Atlassian /me", |b| {
        is_str(b, "account_id") && is_str(b, "name") && opt_str(b, "email")
    });
    Some(body.map(|b| {
        let mut out = json!({"id": b["account_id"], "name": b["name"]});
        if b["email"].as_str().is_some_and(|e| !e.is_empty()) {
            out["email"] = b["email"].clone();
        }
        out
    }))
}

fn board_shape(b: &Value) -> bool {
    is_num(b, "id")
        && is_str(b, "name")
        && is_str(b, "type")
        && b.get("location")
            .is_none_or(|l| l.is_object() && opt_str(l, "projectKey"))
}

fn to_board(b: &Value) -> Value {
    let mut out = json!({"id": b["id"], "name": b["name"], "type": b["type"]});
    if let Some(p) = b["location"]["projectKey"]
        .as_str()
        .filter(|p| !p.is_empty())
    {
        out["project"] = json!(p);
    }
    out
}

/// The `param` of a query that narrows it to `search`; empty for no words.
fn searched(param: &str, search: Option<&str>) -> String {
    search
        .map(crate::shared::formats::schema::js_trim)
        .filter(|words| !words.is_empty())
        .map(|words| format!("&{param}={}", enc(words)))
        .unwrap_or_default()
}

/// `boards`: the site's boards whose name holds `search`.
pub fn boards(s: &Sources, site: &Value, search: Option<&str>) -> Got<Vec<Value>> {
    let (boards, _) = got!(boards_of(s, site, None, search));
    Some(Ok(boards))
}

/// `boards`, of project `project` alone when given, and whether there are more.
fn boards_of(
    s: &Sources,
    site: &Value,
    project: Option<&str>,
    search: Option<&str>,
) -> Got<(Vec<Value>, bool)> {
    let project = project
        .map(|id| format!("&projectKeyOrId={}", enc(id)))
        .unwrap_or_default();
    let name = searched("name", search);
    let url = format!(
        "{}/board?maxResults={PAGE}{project}{name}",
        agile_api(site["id"].as_str()?)
    );
    let response = got!(s.get("atlassian", &url));
    let body = got!(Some(jira_json(response, "Jira boards", |b| list_of(
        b,
        "values",
        board_shape
    ))));
    let boards = body["values"].as_array()?.iter().map(to_board).collect();
    Some(Ok((boards, body["isLast"] == false)))
}

/// The scopes in `scope` of `site`, and whether there are more: a project's boards, each its
/// team's sprint now, or a board's active and future sprints. A kanban board has no sprint.
pub(super) fn scopes_in(
    s: &Sources,
    site: &Value,
    scope: &ScopeId,
    search: &str,
) -> Got<(Vec<Value>, bool)> {
    let part = |kind: &str, x: &Value| {
        let id = scope_id::id_of("jira", &scope.place, kind, &x["id"].to_string());
        json!({"id": id, "name": x["name"], "kind": kind, "site": site["name"]})
    };
    match scope.kind.as_str() {
        "project" => {
            let (boards, more) = got!(boards_of(s, site, Some(&scope.id), Some(search)));
            let boards = boards.iter().filter(|b| b["type"] != "kanban");
            Some(Ok((boards.map(|b| part("board", b)).collect(), more)))
        }
        "board" => {
            let id = scope.id.parse().ok()?;
            let (sprints, more) = got!(sprints_of(s, site, id, "active,future"));
            Some(Ok((
                sprints.iter().map(|x| part("sprint", x)).collect(),
                more,
            )))
        }
        _ => Some(Ok((Vec::new(), false))),
    }
}

/// `findBoard`: board `id` from up to 10 pages of the list.
pub fn find_board(s: &Sources, site: &Value, id: f64) -> Got<Option<Value>> {
    for page in 0..10 {
        let url = format!(
            "{}/board?startAt={}&maxResults={PAGE}",
            agile_api(site["id"].as_str()?),
            page * PAGE
        );
        let response = got!(s.get("atlassian", &url));
        let body = got!(Some(jira_json(response, "Jira boards", |b| {
            list_of(b, "values", board_shape) && b.get("isLast").is_none_or(Value::is_boolean)
        })));
        let values = body["values"].as_array()?;
        if let Some(found) = values.iter().find(|b| b["id"].as_f64() == Some(id)) {
            return Some(Ok(Some(to_board(found))));
        }
        if body["isLast"] != false || values.is_empty() {
            return Some(Ok(None));
        }
    }
    Some(Ok(None))
}

/// `sprints`: board `id`'s own sprints in `state`.
pub fn sprints(s: &Sources, site: &Value, id: f64, state: &str) -> Got<Vec<Value>> {
    let (sprints, _) = got!(sprints_of(s, site, id, state));
    Some(Ok(sprints))
}

/// `sprints`, and whether there are more.
fn sprints_of(s: &Sources, site: &Value, id: f64, state: &str) -> Got<(Vec<Value>, bool)> {
    let shown = crate::shared::formats::js_json::number(id);
    let url = format!(
        "{}/board/{shown}/sprint?state={state}&maxResults={PAGE}",
        agile_api(site["id"].as_str()?)
    );
    let response = got!(s.get("atlassian", &url));
    let body = jira_json(response, "Jira sprints", |b| {
        list_of(b, "values", |x| {
            is_num(x, "id")
                && is_str(x, "name")
                && opt_str(x, "startDate")
                && x.get("originBoardId").is_none_or(Value::is_number)
        })
    });
    let body = match body {
        Ok(b) => b,
        Err(f)
            if f.message
                .to_lowercase()
                .contains("does not support sprints") =>
        {
            let message = format!(
                "board {shown} has no sprints (a kanban board): follow its saved filter or a JQL query instead"
            );
            return Some(Err(Failure::new("usage", message)));
        }
        Err(f) => return Some(Err(f)),
    };
    let values = body["values"].as_array()?;
    let named = values.iter().any(|x| x.get("originBoardId").is_some());
    let own = values
        .iter()
        .filter(|x| !named || x["originBoardId"].as_f64() == Some(id))
        .map(|x| {
            let mut out = json!({"id": x["id"], "name": x["name"]});
            if let Some(d) = x["startDate"].as_str().filter(|d| !d.is_empty()) {
                out["startDate"] = json!(d);
            }
            out
        })
        .collect();
    Some(Ok((own, body["isLast"] == false)))
}

/// The columns of the board `view` follows, as the board's settings have them.
pub(super) fn columns(s: &Sources, view: &Value) -> Got<Option<Vec<Value>>> {
    let Some(board) = view["board"].as_f64() else {
        return Some(Ok(None));
    };
    let url = format!(
        "{}/board/{}/configuration",
        agile_api(view["site"].as_str()?),
        crate::shared::formats::js_json::number(board)
    );
    let response = got!(s.get("atlassian", &url));
    let body = got!(Some(jira_json(response, "Jira board", |b| {
        list_of(&b["columnConfig"], "columns", |c| {
            is_str(c, "name") && list_of(c, "statuses", |x| is_str(x, "id"))
        })
    })));
    let columns = body["columnConfig"]["columns"].as_array()?.iter().map(|c| {
        let held = c["statuses"].as_array().into_iter().flatten();
        json!({"name": c["name"], "statuses": held.map(|x| &x["id"]).collect::<Vec<_>>()})
    });
    Some(Ok(Some(columns.collect())))
}

fn filter_shape(f: &Value) -> bool {
    is_str(f, "id") && is_str(f, "name")
}

/// `filters`: the saved filters whose name holds `search`.
pub fn filters(s: &Sources, site: &Value, search: Option<&str>) -> Got<Vec<Value>> {
    let name = searched("filterName", search);
    let url = format!(
        "{}/filter/search?maxResults={PAGE}{name}",
        jira_api(site["id"].as_str()?)
    );
    let response = got!(s.get("atlassian", &url));
    let body = got!(Some(jira_json(response, "Jira filters", |b| list_of(
        b,
        "values",
        filter_shape
    ))));
    Some(Ok(body["values"]
        .as_array()?
        .iter()
        .map(|f| json!({"id": f["id"], "name": f["name"]}))
        .collect()))
}

/// `filter`: saved filter `id`'s name.
pub fn filter_name(s: &Sources, site: &Value, id: &str) -> Got<String> {
    let url = format!("{}/filter/{}", jira_api(site["id"].as_str()?), enc(id));
    let response = got!(s.get("atlassian", &url));
    let body = got!(Some(jira_json(response, "Jira filter", |b| b.is_object()
        && filter_shape(b))));
    Some(Ok(body["name"].as_str()?.to_owned()))
}

/// Every field of the site, as Jira gives it.
fn all_fields(s: &Sources, site: &Value) -> Got<Value> {
    let url = format!("{}/field", jira_api(site["id"].as_str()?));
    let response = got!(s.get("atlassian", &url));
    let body = got!(Some(jira_json(response, "Jira fields", |b| {
        b.as_array()
            .is_some_and(|a| a.iter().all(|f| f.is_object() && filter_shape(f)))
    })));
    Some(Ok(body))
}

/// `jiraFields`: the site's fields whose name holds `search`, by name.
pub fn fields(s: &Sources, site: &Value, search: Option<&str>) -> Got<Vec<Value>> {
    let all = got!(all_fields(s, site));
    let words = search
        .map(|w| crate::shared::formats::schema::js_trim(w).to_lowercase())
        .unwrap_or_default();
    let mut found: Vec<Value> = all
        .as_array()?
        .iter()
        .filter(|f| {
            f["name"]
                .as_str()
                .is_some_and(|n| n.to_lowercase().contains(&words))
        })
        .map(|f| json!({"id": f["id"], "name": f["name"]}))
        .collect();
    found.sort_by(|a, b| {
        crate::shared::text::collate::locale_cmp(
            a["name"].as_str().unwrap_or_default(),
            b["name"].as_str().unwrap_or_default(),
        )
    });
    Some(Ok(found))
}

/// The custom field type of Jira Software's Sprint field, whose id each site gives its own.
const SPRINT_FIELD: &str = "com.pyxis.greenhopper.jira:gh-sprint";

/// The id of `site`'s Sprint field, none on a site without Jira Software.
pub(super) fn sprint_field(s: &Sources, site: &Value) -> Got<Option<String>> {
    let all = got!(all_fields(s, site));
    let field = all
        .as_array()?
        .iter()
        .find(|f| f["schema"]["custom"] == SPRINT_FIELD);
    Some(Ok(field.and_then(|f| f["id"].as_str()).map(str::to_owned)))
}

/// A project of `site` as a Tracker scope: its id, which a rename of its key leaves alone.
fn scope(site: &Value, project: &Value) -> Value {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let id = scope_id::id_of("jira", &text(&site["id"]), "project", &text(&project["id"]));
    json!({"id": id, "key": project["key"], "name": project["name"], "site": site["name"]})
}

/// How many pages of 100 projects one read lists at most.
const PROJECT_PAGES: usize = 5;

/// `site`'s projects whose name or key holds `search` as Tracker scopes, by key, and whether
/// there are more.
pub(super) fn scopes(s: &Sources, site: &Value, search: Option<&str>) -> Got<(Vec<Value>, bool)> {
    let words = searched("query", search);
    let mut found = Vec::new();
    for page in 0..PROJECT_PAGES {
        let url = format!(
            "{}/project/search?startAt={}&maxResults=100&orderBy=key{words}",
            jira_api(site["id"].as_str()?),
            page * 100
        );
        let response = got!(s.get("atlassian", &url));
        let body = got!(Some(jira_json(response, "Jira projects", |b| {
            list_of(b, "values", |p| {
                is_str(p, "id") && is_str(p, "key") && is_str(p, "name")
            }) && b.get("isLast").is_none_or(Value::is_boolean)
        })));
        let values = body["values"].as_array()?;
        found.extend(values.iter().map(|p| scope(site, p)));
        if body["isLast"] != false || values.is_empty() {
            return Some(Ok((found, false)));
        }
    }
    Some(Ok((found, true)))
}

/// The sprint a ticket is in, of every one its Sprint field lists: the active one, else a future
/// one. A closed sprint is only a done ticket's: one still open went back to the backlog.
fn sprint(field: &Value, category: &Value) -> Value {
    let all = field.as_array().map_or(&[][..], Vec::as_slice);
    let done: &[&str] = if category == "done" { &["closed"] } else { &[] };
    ["active", "future"]
        .iter()
        .chain(done)
        .find_map(|state| all.iter().rfind(|x| x["state"] == *state))
        .map_or(
            Value::Null,
            |x| json!({"id": x["id"].to_string(), "name": x["name"]}),
        )
}

/// The epic a ticket is in: its parent, when that is one level up (a subtask's parent is not).
fn epic(parent: &Value) -> Value {
    if parent["fields"]["issuetype"]["hierarchyLevel"] != 1 {
        return Value::Null;
    }
    json!({"id": parent["key"], "name": parent["fields"]["summary"]})
}

/// One bounded query for the epics missing from a daily check's first page.
pub(crate) fn parents(s: &Sources, view: &Value, tickets: &[Value]) -> Got<Vec<Value>> {
    let keys: std::collections::BTreeSet<_> = tickets
        .iter()
        .filter_map(|t| t["place"]["epic"]["id"].as_str())
        .filter(|id| crate::cli::checks::jira_key(id) && !tickets.iter().any(|t| t["key"] == *id))
        .collect();
    if keys.is_empty() {
        return Some(Ok(Vec::new()));
    }
    let site = got!(site_of(s, Some(view["site"].as_str()?)));
    let jql = format!(
        "key in ({})",
        keys.iter().copied().collect::<Vec<_>>().join(",")
    );
    let (mut parents, _) = got!(search(s, &site, &jql, None, None));
    for parent in &mut parents {
        parent["id"] = json!(format!("jira:{}", parent["key"].as_str()?));
    }
    Some(Ok(parents))
}

/// `searchTickets`: up to TICKETS tickets `jql` finds, from the page `after` names or the first,
/// and the token of the page after them. `sprints` is the site's Sprint field, when it is wanted.
pub fn search(
    s: &Sources,
    site: &Value,
    jql: &str,
    sprints: Option<&str>,
    after: Option<&str>,
) -> Got<(Vec<Value>, Option<String>)> {
    let field = sprints.map(|f| format!(",{f}")).unwrap_or_default();
    let token = after
        .filter(|a| !a.is_empty())
        .map(|a| format!("&nextPageToken={}", enc(a)))
        .unwrap_or_default();
    let url = format!(
        "{}/search/jql?jql={}&fields=summary,status,assignee,priority,labels,updated,project,parent{field}&maxResults={TICKETS}{token}",
        jira_api(site["id"].as_str()?),
        enc(jql)
    );
    let response = got!(s.get("atlassian", &url));
    let body = got!(Some(jira_json(response, "Jira search", |b| {
        list_of(b, "issues", |i| {
            let f = &i["fields"];
            is_str(i, "key")
                && f.is_object()
                && is_str(f, "summary")
                && f.get("status").is_none_or(status)
                && nullish_of(f, "assignee", person)
                && nullish_of(f, "priority", named)
        }) && b
            .get("nextPageToken")
            .is_none_or(|t| t.is_null() || t.is_string())
    })));
    let tickets = body["issues"]
        .as_array()?
        .iter()
        .map(|i| {
            let f = &i["fields"];
            let key = i["key"].as_str().unwrap_or_default();
            let mut t = json!({
                "key": key,
                "summary": f["summary"],
                "status": f["status"]["name"].as_str().unwrap_or_default(),
                "category": f["status"]["statusCategory"]["key"].as_str().unwrap_or("new"),
            });
            if f["status"]["id"].is_string() {
                t["statusId"] = f["status"]["id"].clone();
            }
            if f["priority"].is_object() {
                t["priority"] = f["priority"]["name"].clone();
            }
            if f["assignee"].is_object() {
                t["assignee"] = f["assignee"]["displayName"].clone();
            }
            if let Some(id) = f["assignee"]["accountId"]
                .as_str()
                .filter(|a| !a.is_empty())
            {
                t["assigneeId"] = json!(id);
            }
            t["url"] = json!(issue_url(site, key));
            t["activity"] = json!({"updated": f["updated"], "labels": f["labels"]});
            t["place"] = json!({
                "scope": scope(site, &f["project"]),
                "sprint": sprint(sprints.map_or(&Value::Null, |id| &f[id]), &t["category"]),
                "epic": epic(&f["parent"]),
            });
            t
        })
        .collect();
    let next = body["nextPageToken"].as_str().filter(|t| !t.is_empty());
    Some(Ok((tickets, next.map(str::to_owned))))
}

/// atlassian.ts `readItem`: a 404 or 403 is missing or not shared, else `readJson`.
pub fn read_item(s: &Sources, url: &str, what: &str, shape: impl Fn(&Value) -> bool) -> Got<Value> {
    let response = got!(s.get("atlassian", url));
    if response.status == 404 || response.status == 403 {
        let message = format!("{what} is missing, or not shared with you");
        return Some(Err(Failure::new("not_found", message)));
    }
    Some(read_json(response, what, shape))
}

/// zod's `.nullish()` of `item` at `k`.
pub fn nullish_of(v: &Value, k: &str, item: impl Fn(&Value) -> bool) -> bool {
    v.get(k).is_none_or(|x| x.is_null() || item(x))
}
fn named(v: &Value) -> bool {
    v.is_object() && is_str(v, "name")
}
fn person(p: &Value) -> bool {
    p.is_object() && is_str(p, "displayName") && opt_str(p, "accountId")
}
fn status(st: &Value) -> bool {
    named(st)
        && st
            .get("statusCategory")
            .is_none_or(|c| c.is_object() && is_str(c, "key"))
}

/// The issue schema's `fields`: what `raw[id]` reads after zod kept only its own keys.
fn parsed_field(raw: &Value, id: &str) -> Value {
    let v = &raw[id];
    if !v.is_object() {
        return v.clone();
    }
    let mut out = serde_json::Map::new();
    let keys: &[&str] = match id {
        "issuetype" | "priority" => &["name"],
        "status" => &["name", "statusCategory"],
        "assignee" | "reporter" => &["displayName", "accountId"],
        _ => return v.clone(),
    };
    for k in keys {
        if let Some(x) = v.get(*k) {
            let x = if *k == "statusCategory" {
                json!({"key": x["key"]})
            } else {
                x.clone()
            };
            out.insert((*k).to_owned(), x);
        }
    }
    Value::Object(out)
}

/// `fieldText`: a Jira field's value as text; `None` for none.
fn field_text(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(s) if s.is_empty() => None,
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(crate::shared::formats::js_json::number(n.as_f64()?).to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Array(a) => joined_text(a, ", "),
        Value::Object(o) => {
            // `v.value ?? v.name ?? v.displayName ?? v.text ?? null`
            let first = ["value", "name", "displayName", "text"]
                .iter()
                .find_map(|k| o.get(*k).filter(|x| !x.is_null()));
            let own = first.and_then(field_text);
            let child = o.get("child").and_then(field_text);
            match (own, child) {
                (Some(own), Some(child)) => Some(format!("{own} / {child}")),
                (Some(own), None) => Some(own),
                // A rich text field (Atlassian Document Format): its text nodes' words.
                _ => o
                    .get("content")
                    .and_then(Value::as_array)
                    .and_then(|c| joined_text(c, " ")),
            }
        }
    }
}

/// `joinedText`.
fn joined_text(values: &[Value], separator: &str) -> Option<String> {
    let texts: Vec<String> = values.iter().filter_map(field_text).collect();
    (!texts.is_empty()).then(|| texts.join(separator))
}

/// `htmlToMarkdown` of a rendered field (`?? ''`), links resolved against `url`.
pub(super) fn markdown(html: &Value, url: &str) -> String {
    defuddle::web::html_to_markdown(html.as_str().unwrap_or_default(), url)
}

/// `readJiraIssue`: issue `key` on `site`, every page of its comments followed, its HTML as
/// Markdown with links resolved against `url`, and the values of `fields`.
fn read_issue(s: &Sources, site: &Value, key: &str, url: &str, fields: &[Value]) -> Got<Value> {
    let base = issue_api(site["id"].as_str()?, key);
    let what = format!("Jira issue {key}");
    let body = got!(read_item(
        s,
        &format!("{base}?expand=renderedFields"),
        &what,
        |b| {
            let f = &b["fields"];
            let text = |k: &str| nullish_of(f, k, Value::is_string);
            b.is_object()
                && opt_str(b, "key")
                && f.is_object()
                && is_str(f, "summary")
                && nullish_of(f, "issuetype", named)
                && nullish_of(f, "status", status)
                && nullish_of(f, "priority", named)
                && nullish_of(f, "assignee", person)
                && nullish_of(f, "reporter", person)
                && nullish_of(f, "labels", |l| {
                    l.as_array().is_some_and(|a| a.iter().all(Value::is_string))
                })
                && text("created")
                && text("updated")
                && nullish_of(b, "renderedFields", |r| {
                    r.is_object() && nullish_of(r, "description", Value::is_string)
                })
        }
    ));
    let mut comments: Vec<Value> = Vec::new();
    let mut total = 1.0;
    while (comments.len() as f64) < total {
        let url = format!(
            "{base}/comment?expand=renderedBody&startAt={}&maxResults=100",
            comments.len()
        );
        let page = got!(read_item(s, &url, &format!("{what}'s comments"), |b| {
            is_num(b, "total")
                && list_of(b, "comments", |c| {
                    nullish_of(c, "author", person)
                        && is_str(c, "created")
                        && nullish_of(c, "renderedBody", Value::is_string)
                })
        }));
        let found = page["comments"].as_array()?;
        if found.is_empty() {
            break;
        }
        comments.extend(found.iter().cloned());
        total = page["total"].as_f64()?;
    }
    let raw = &body["fields"];
    let mut out = json!({"key": key, "summary": raw["summary"]});
    let optional = |out: &mut Value, name: &str, v: &Value| {
        if !v.is_null() {
            out[name] = v.clone();
        }
    };
    optional(&mut out, "type", &raw["issuetype"]["name"]);
    optional(&mut out, "status", &raw["status"]["name"]);
    optional(
        &mut out,
        "category",
        &raw["status"]["statusCategory"]["key"],
    );
    optional(&mut out, "priority", &raw["priority"]["name"]);
    if raw["assignee"].is_object() {
        let mut a = json!({"name": raw["assignee"]["displayName"]});
        if let Some(id) = raw["assignee"].get("accountId") {
            a["accountId"] = id.clone();
        }
        out["assignee"] = a;
    }
    optional(&mut out, "reporter", &raw["reporter"]["displayName"]);
    out["labels"] = raw["labels"]
        .as_array()
        .cloned()
        .map_or(json!([]), Value::Array);
    optional(&mut out, "created", &raw["created"]);
    optional(&mut out, "updated", &raw["updated"]);
    out["description"] = json!(markdown(&body["renderedFields"]["description"], url));
    let mut said = Vec::new();
    for c in &comments {
        said.push(json!({
            "author": c["author"]["displayName"].as_str().unwrap_or("Someone"),
            "created": c["created"],
            "markdown": markdown(&c["renderedBody"], url),
        }));
    }
    out["comments"] = json!(said);
    let mut shown = Vec::new();
    for f in fields {
        let id = f["id"].as_str()?;
        if crate::shared::formats::js_json::PROTO.contains(&id) {
            return None;
        }
        let value = field_text(&parsed_field(raw, id));
        shown.push(json!({"id": id, "name": f["name"], "value": value}));
    }
    out["fields"] = json!(shown);
    Some(Ok(out))
}

/// The row's `show` on `site`: issue `key` whole, with whether it is the person's.
pub fn show(s: &Sources, site: &Value, key: &str, fields: &[Value]) -> Got<Value> {
    let url = issue_url(site, key);
    // Read together, as Promise.all does: both are asked whatever the other answers.
    let issue = read_issue(s, site, key, &url, fields);
    let me = me(s);
    let mut issue = got!(issue);
    let me = got!(me);
    issue["url"] = json!(url);
    issue["site"] = site["id"].clone();
    issue["mine"] = json!(issue["assignee"].get("accountId") == Some(&me["id"]));
    Some(Ok(issue))
}

/// `body` sent to `url`, whose answer says nothing but whether Jira took it.
fn sent(s: &Sources, method: &str, url: &str, body: &str, what: &str) -> Got<()> {
    let response = got!(s.fetch("atlassian", method, url, Some(body)));
    if !response.ok() {
        got!(Some(jira_json(response, what, |_| true)));
    }
    Some(Ok(()))
}

/// The row's `assign` (`assignIssue`): issue `key` assigned to the signed-in person, whose
/// name it answers.
pub fn assign(s: &Sources, site_name: Option<&str>, key: &str) -> Got<String> {
    let site = got!(site_of(s, site_name));
    let me = got!(me(s));
    let url = format!("{}/assignee", issue_api(site["id"].as_str()?, key));
    let body = crate::shared::formats::js_json::compact(&json!({"accountId": me["id"]}));
    got!(sent(s, "PUT", &url, &body, &format!("Assigning {key}")));
    Some(Ok(me["name"].as_str()?.to_owned()))
}

/// The row's `reachable`: issue `key`'s status, and the ones its workflow lets it move to now.
pub fn reachable(s: &Sources, site_name: Option<&str>, key: &str) -> Got<Value> {
    let site = got!(site_of(s, site_name));
    let path = issue_api(site["id"].as_str()?, key);
    let url = format!("{path}?fields=status&expand=transitions");
    let response = got!(s.get("atlassian", &url));
    let body = got!(Some(jira_json(
        response,
        &format!("Jira issue {key}"),
        |b| {
            b["fields"].is_object()
                && b["fields"].get("status").is_some_and(status)
                && list_of(b, "transitions", |t| {
                    is_str(t, "id") && t.get("to").is_some_and(status)
                })
        }
    )));
    let now = &body["fields"]["status"];
    let mut to: Vec<Value> = Vec::new();
    for t in body["transitions"].as_array()? {
        let name = &t["to"]["name"];
        // Two transitions can lead to one status: the first is the one Jira lists first.
        if to.iter().all(|x| x["name"] != *name) {
            let category = t["to"]["statusCategory"]["key"].as_str().unwrap_or("new");
            let status = &t["to"]["id"];
            to.push(json!({"id": t["id"], "statusId": status, "name": name, "category": category}));
        }
    }
    // A status with no category is not known to be To Do.
    let category = now["statusCategory"]["key"].as_str().unwrap_or_default();
    Some(Ok(
        json!({"status": now["name"], "category": category, "to": to}),
    ))
}

/// The row's `move_to`: issue `key` through the transition `to` (of `reachable`).
pub fn move_to(s: &Sources, site_name: Option<&str>, key: &str, to: &Value) -> Got<String> {
    let site = got!(site_of(s, site_name));
    let name = to["name"].as_str()?;
    let body = crate::shared::formats::js_json::compact(&json!({"transition": {"id": to["id"]}}));
    let url = format!("{}/transitions", issue_api(site["id"].as_str()?, key));
    got!(sent(
        s,
        "POST",
        &url,
        &body,
        &format!("Moving {key} to {name}")
    ));
    Some(Ok(name.to_owned()))
}

/// The row's `comment`: `text` as a comment on issue `key`, a paragraph for each blank line; Jira
/// takes its own document format, so Markdown in it stays as typed.
pub fn comment(s: &Sources, site_name: Option<&str>, key: &str, text: &str) -> Got<()> {
    let site = got!(site_of(s, site_name));
    let lines: Vec<&str> = text.lines().collect();
    let paragraphs: Vec<Value> = lines
        .split(|line| line.trim().is_empty())
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut content: Vec<Value> = Vec::new();
            for (at, words) in p.iter().enumerate() {
                if at > 0 {
                    content.push(json!({"type": "hardBreak"}));
                }
                content.push(json!({"type": "text", "text": words}));
            }
            json!({"type": "paragraph", "content": content})
        })
        .collect();
    let body = json!({"body": {"type": "doc", "version": 1, "content": paragraphs}});
    let sent = crate::shared::formats::js_json::compact(&body);
    let url = format!("{}/comment", issue_api(site["id"].as_str()?, key));
    let response = got!(s.fetch("atlassian", "POST", &url, Some(&sent)));
    got!(Some(jira_json(
        response,
        &format!("Commenting on {key}"),
        Value::is_object
    )));
    Some(Ok(()))
}

/// jira.ts `jiraIssue`: issue `r` as an item, its facts, description and comments; none when
/// unchanged since `previous` (its `updated`). `None` when it holds HTML the converter does not
/// vouch for.
pub fn item(
    s: &Sources,
    r: &crate::sources::items::links::ItemRef,
    previous: Option<&str>,
) -> Got<Option<crate::sources::items::links::Item>> {
    let site = r.site.as_deref()?;
    let what = format!("Jira issue {}", r.id);
    if let Some(previous) = previous.filter(|p| !p.is_empty()) {
        let url = format!("{}?fields=updated", issue_api(site, &r.id));
        let current = got!(read_item(s, &url, &what, |b| {
            b["fields"].is_object() && is_str(&b["fields"], "updated")
        }));
        if current["fields"]["updated"] == previous {
            return Some(Ok(None));
        }
    }
    let issue = got!(read_issue(s, &json!({"id": site}), &r.id, &r.url, &[]));
    let text = |k: &str| issue[k].as_str().map(str::to_owned);
    let labels: Vec<&str> = issue["labels"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let facts = crate::sources::items::links::facts(&[
        ("Type", text("type")),
        ("Status", text("status")),
        ("Priority", text("priority")),
        (
            "Assignee",
            issue["assignee"]["name"].as_str().map(str::to_owned),
        ),
        ("Reporter", text("reporter")),
        ("Labels", Some(labels.join(", "))),
        ("Created", text("created")),
        ("Updated", text("updated")),
    ]);
    let discussion: Vec<String> = issue["comments"]
        .as_array()?
        .iter()
        .map(|c| {
            format!(
                "### {}, {}\n\n{}",
                c["author"].as_str().unwrap_or_default(),
                c["created"].as_str().unwrap_or_default(),
                c["markdown"].as_str().unwrap_or_default()
            )
        })
        .collect();
    let markdown = crate::sources::items::links::ticket_markdown(
        facts,
        text("description")?.as_str(),
        &discussion,
    );
    Some(Ok(Some(crate::sources::items::links::Item {
        title: format!("{}: {}", r.id, issue["summary"].as_str()?),
        markdown,
        revision: text("updated").filter(|u| !u.is_empty()),
    })))
}
