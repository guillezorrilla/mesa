//! The Atlassian connection as the Tickets tab reads Jira (tickets/jira-access.ts,
//! tickets/jira-provider.ts, sources/jira-tickets.ts, sources/atlassian.ts): the site a call
//! names, the signed-in account, boards and their sprints, saved filters, fields, and the tickets
//! a view's JQL finds. Reads only.

use serde_json::{Value, json};

use crate::http::{Response, encode_uri_component as enc};
use crate::output::Failure;
use crate::source_fetch::{Got, Sources, not_connected};

const API: &str = "https://api.atlassian.com";
const PAGE: usize = 50;
pub const TICKETS: usize = 100;

fn jira_api(site: &str) -> String {
    format!("{API}/ex/jira/{site}/rest/api/3")
}
fn agile_api(site: &str) -> String {
    format!("{API}/ex/jira/{site}/rest/agile/1.0")
}

/// `siteOrigin`: a site's web address, with no trailing slash.
pub fn site_origin(site: &Value) -> String {
    site["url"]
        .as_str()
        .unwrap_or_default()
        .trim_end_matches('/')
        .to_owned()
}

/// `issueUrl`.
pub fn issue_url(site: &Value, key: &str) -> String {
    format!("{}/browse/{key}", site_origin(site))
}

/// A JS `String(x)` of a JSON value inside `Array.prototype.join`: null is empty.
fn joined(items: &[Value], separator: &str) -> String {
    items
        .iter()
        .map(|v| match v {
            Value::Null => String::new(),
            Value::String(s) => s.clone(),
            Value::Number(n) => crate::js_json::number(n.as_f64().unwrap_or_default()).to_string(),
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

/// `same`: names compared trimmed and lowercased.
fn same(a: &str, b: &str) -> bool {
    crate::ticket_views::same(a, b)
}

/// `connected`: the Atlassian connection's sites, or not connected.
pub fn connected(s: &Sources) -> Got<Vec<Value>> {
    match got!(s.sites("atlassian")) {
        Some(sites) if !sites.is_empty() => Some(Ok(sites)),
        _ => Some(Err(not_connected("atlassian"))),
    }
}

/// `siteOf`: the site `name` (its name or cloud id), or the one site the connection reaches.
pub fn site_of(s: &Sources, name: Option<&str>) -> Got<Value> {
    let sites = got!(connected(s));
    if let Some(name) = name.filter(|n| !n.is_empty()) {
        let found = sites
            .iter()
            .find(|x| x["id"] == name || x["name"].as_str().is_some_and(|n| same(n, name)));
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

/// `boards`: the site's boards whose name holds `search`.
pub fn boards(s: &Sources, site: &Value, search: Option<&str>) -> Got<Vec<Value>> {
    let words = search.map(crate::schema::js_trim).unwrap_or_default();
    let name = if words.is_empty() {
        String::new()
    } else {
        format!("&name={}", enc(words))
    };
    let url = format!(
        "{}/board?maxResults={PAGE}{name}",
        agile_api(site["id"].as_str()?)
    );
    let response = got!(s.get("atlassian", &url));
    let body = got!(Some(jira_json(response, "Jira boards", |b| list_of(
        b,
        "values",
        board_shape
    ))));
    Some(Ok(body["values"]
        .as_array()?
        .iter()
        .map(to_board)
        .collect()))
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
    let shown = crate::js_json::number(id);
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
    Some(Ok(values
        .iter()
        .filter(|x| !named || x["originBoardId"].as_f64() == Some(id))
        .map(|x| {
            let mut out = json!({"id": x["id"], "name": x["name"]});
            if let Some(d) = x["startDate"].as_str().filter(|d| !d.is_empty()) {
                out["startDate"] = json!(d);
            }
            out
        })
        .collect()))
}

fn filter_shape(f: &Value) -> bool {
    is_str(f, "id") && is_str(f, "name")
}

/// `filters`: the saved filters whose name holds `search`.
pub fn filters(s: &Sources, site: &Value, search: Option<&str>) -> Got<Vec<Value>> {
    let words = search.map(crate::schema::js_trim).unwrap_or_default();
    let name = if words.is_empty() {
        String::new()
    } else {
        format!("&filterName={}", enc(words))
    };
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

/// `jiraFields`: the site's fields whose name holds `search`, by name.
pub fn fields(s: &Sources, site: &Value, search: Option<&str>) -> Got<Vec<Value>> {
    let url = format!("{}/field", jira_api(site["id"].as_str()?));
    let response = got!(s.get("atlassian", &url));
    let body = got!(Some(jira_json(response, "Jira fields", |b| {
        b.as_array()
            .is_some_and(|a| a.iter().all(|f| f.is_object() && filter_shape(f)))
    })));
    let words = search
        .map(|w| crate::schema::js_trim(w).to_lowercase())
        .unwrap_or_default();
    let mut found: Vec<Value> = body
        .as_array()?
        .iter()
        .filter(|f| {
            f["name"]
                .as_str()
                .is_some_and(|n| n.to_lowercase().contains(&words))
        })
        .map(|f| json!({"id": f["id"], "name": f["name"]}))
        .collect();
    let mut unsure = false;
    found.sort_by(|a, b| {
        let (a, b) = (
            a["name"].as_str().unwrap_or_default(),
            b["name"].as_str().unwrap_or_default(),
        );
        crate::collate::locale_cmp(a, b).unwrap_or_else(|| {
            unsure = true;
            std::cmp::Ordering::Equal
        })
    });
    // An order collate.rs cannot vouch for is the original's.
    (!unsure).then_some(Ok(found))
}

/// `searchTickets`: the first TICKETS tickets `jql` finds.
pub fn search(s: &Sources, site: &Value, jql: &str) -> Got<Vec<Value>> {
    let url = format!(
        "{}/search/jql?jql={}&fields=summary,status,assignee,priority&maxResults={TICKETS}",
        jira_api(site["id"].as_str()?),
        enc(jql)
    );
    let response = got!(s.get("atlassian", &url));
    let status_ok = |st: &Value| {
        st.is_object()
            && is_str(st, "name")
            && st
                .get("statusCategory")
                .is_none_or(|c| c.is_object() && is_str(c, "key"))
    };
    let person = |p: &Value| {
        p.is_null() || (p.is_object() && is_str(p, "displayName") && opt_str(p, "accountId"))
    };
    let body = got!(Some(jira_json(response, "Jira search", |b| {
        list_of(b, "issues", |i| {
            let f = &i["fields"];
            is_str(i, "key")
                && f.is_object()
                && is_str(f, "summary")
                && f.get("status").is_none_or(status_ok)
                && f.get("assignee").is_none_or(person)
                && f.get("priority")
                    .is_none_or(|p| p.is_null() || (p.is_object() && is_str(p, "name")))
        })
    })));
    Some(Ok(body["issues"]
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
            t
        })
        .collect()))
}
