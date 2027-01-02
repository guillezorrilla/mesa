//! ClickUp's row of the ticket providers (tickets/clickup-provider.ts over clickup-view.ts,
//! clickup-tasks.ts and sources/clickup-locations.ts): a view over a List, every List in a
//! Folder or Space, or a saved view, what it lists now, the signed-in account, and the Spaces,
//! Folders, Lists and saved views a view picks from; one task whole for its panel, and Mesa's
//! writes to ClickUp, a task's assignees and its status. The fan-outs core sends a few at a time
//! are sent one after another here.

use std::sync::OnceLock;

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;
use crate::shared::formats::schema::js_trim;
use crate::sources::calls::{clickup, clickup_post, nullish, text_of};
use crate::sources::fetch::{Got, Sources};
use crate::sources::items::links::is_clickup_id as is_id;
use crate::tickets::columns;
use crate::tickets::jira::got;
use crate::tickets::label::label;
use crate::tickets::scope_id::{self, ScopeId};

const KINDS: [&str; 4] = ["list", "folder", "space", "view"];
/// How many pages of 100 tasks one read takes at most.
const PAGES: usize = 3;
/// The view types that show tasks; Docs, chats, forms and the like do not.
const TASK_VIEWS: [&str; 11] = [
    "list", "board", "calendar", "gantt", "table", "timeline", "workload", "box", "map",
    "mind_map", "team",
];

fn list_of(v: &Value, item: impl Fn(&Value) -> bool) -> bool {
    v.as_array().is_some_and(|a| a.iter().all(item))
}
/// zod's `.nullish()` of `item`.
fn maybe(v: &Value, k: &str, item: impl Fn(&Value) -> bool) -> bool {
    v.get(k).is_none_or(|x| x.is_null() || item(x))
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// What a person is called: their name, else their email.
fn person_name(person: &Value) -> &str {
    [&person["username"], &person["email"]]
        .into_iter()
        .find_map(|n| n.as_str().filter(|n| !n.is_empty()))
        .unwrap_or("Someone")
}

/// The provider's `me`: the signed-in account, read once (`viewer`); callers that share one read
/// share its failure too.
pub fn me(src: &Sources) -> Got<Value> {
    static VIEWER: OnceLock<Got<Value>> = OnceLock::new();
    VIEWER
        .get_or_init(|| crate::sources::accounts::account(src, "clickup"))
        .clone()
}

/// `clickupLocationLink`: the Workspace, kind and id a ClickUp link names; `Ok(None)` for
/// another link, `None` for a path a plain object's lookup would read oddly.
fn location_link(
    url: &crate::shared::net::web_url::WebUrl,
) -> Option<Option<(String, &'static str, String)>> {
    if url.host != "app.clickup.com" {
        return Some(None);
    }
    let parts: Vec<&str> = url.path.split('/').collect();
    let at = |i: usize| parts.get(i).copied();
    let (workspace, v, code) = (at(1).unwrap_or(""), at(2), at(3).unwrap_or(""));
    let first = at(4).unwrap_or("");
    if workspace.is_empty() || v != Some("v") || first.is_empty() || code == "dc" {
        return Some(None);
    }
    if crate::shared::formats::js_json::PROTO.contains(&code)
        || crate::shared::formats::js_json::PROTO.contains(&first)
    {
        return None;
    }
    let code_of = |c: &str| match c {
        "li" => Some("list"),
        "f" => Some("folder"),
        "s" => Some("space"),
        _ => None,
    };
    let of = |kind: &'static str, id: Option<&str>| {
        id.filter(|i| is_id(i))
            .map(|i| (workspace.to_owned(), kind, i.to_owned()))
    };
    Some(match (code_of(code), code_of(first)) {
        (Some(direct), _) => of(direct, Some(first)),
        (None, Some(inner)) => of(inner, at(5)),
        (None, None) => of("view", Some(first)),
    })
}

/// `clickupLocationOf`: the one location `input` names and its Workspace, from its link, else
/// `--workspace`, else the one Workspace connected.
fn location_of(src: &Sources, input: &Map<String, Value>) -> Got<(String, &'static str, String)> {
    let text = |k: &str| input.get(k).and_then(Value::as_str).map(js_trim);
    let given: Vec<&str> = KINDS
        .into_iter()
        .filter(|k| text(k).is_some_and(|t| !t.is_empty()))
        .collect();
    let [kind] = given[..] else {
        return Some(Err(Failure::new(
            "usage",
            "a ClickUp view follows one of --list, --folder, --space or --view (a link or an id)",
        )));
    };
    let text_of_kind = text(kind)?;
    if text_of_kind.starts_with("https:") || text_of_kind.starts_with("http:") {
        let url = match crate::shared::net::web_url::parse(text_of_kind)? {
            Ok(url) => url,
            // new URL's TypeError, as toFail reads it.
            Err(()) => return Some(Err(Failure::internal("Invalid URL"))),
        };
        return Some(match location_link(&url)? {
            None => Err(Failure::new(
                "usage",
                format!("{text_of_kind} is not a ClickUp List, Folder, Space or view link"),
            )),
            Some((_, linked, _)) if linked != kind => Err(Failure::new(
                "usage",
                format!("{text_of_kind} links a {linked}, not a {kind}"),
            )),
            Some(link) => Ok(link),
        });
    }
    if !is_id(text_of_kind) {
        return Some(Err(Failure::new(
            "usage",
            format!("{text_of_kind} is not a ClickUp {kind} link or id"),
        )));
    }
    let workspace = match text("workspace").filter(|w| !w.is_empty()) {
        Some(w) => w.to_owned(),
        None => {
            let sites = got!(src.reached("clickup"));
            match &sites[..] {
                [only] => s(&only["id"]).to_owned(),
                _ => {
                    return Some(Err(Failure::new(
                        "usage",
                        format!(
                            "ClickUp reaches several Workspaces: pass the {kind}'s link, or --workspace"
                        ),
                    )));
                }
            }
        }
    };
    Some(Ok((workspace, kind, text_of_kind.to_owned())))
}

/// `located`: the location's name and where it is, read from ClickUp, which checks it too.
fn located(src: &Sources, kind: &str, id: &str) -> Got<Map<String, Value>> {
    let what = format!("ClickUp {kind} {id}");
    let named = |v: &Value| v.is_object() && nullish(v, "name");
    let mut out = Map::new();
    match kind {
        "list" => {
            let list = got!(clickup(src, &format!("/v2/list/{id}"), &what, None, |b| {
                b.is_object()
                    && text_of(b, "name")
                    && maybe(b, "folder", |f| {
                        named(f) && maybe(f, "hidden", Value::is_boolean)
                    })
                    && maybe(b, "space", named)
            }));
            let folder = if list["folder"]["hidden"] == true {
                ""
            } else {
                s(&list["folder"]["name"])
            };
            out.insert("title".into(), list["name"].clone());
            let path: Vec<&str> = [s(&list["space"]["name"]), folder]
                .into_iter()
                .filter(|p| !p.is_empty())
                .collect();
            if !path.is_empty() {
                out.insert("path".into(), json!(path.join(" / ")));
            }
        }
        "folder" => {
            let folder = got!(clickup(
                src,
                &format!("/v2/folder/{id}"),
                &what,
                None,
                |b| { b.is_object() && text_of(b, "name") && maybe(b, "space", named) }
            ));
            out.insert("title".into(), folder["name"].clone());
            let space = s(&folder["space"]["name"]);
            if !space.is_empty() {
                out.insert("path".into(), json!(space));
            }
        }
        "space" => {
            let space = got!(clickup(src, &format!("/v2/space/{id}"), &what, None, |b| {
                b.is_object() && text_of(b, "name")
            }));
            out.insert("title".into(), space["name"].clone());
        }
        _ => {
            let body = got!(clickup(src, &format!("/v2/view/{id}"), &what, None, |b| {
                let v = &b["view"];
                b.is_object() && v.is_object() && text_of(v, "name") && text_of(v, "type")
            }));
            out.insert("title".into(), body["view"]["name"].clone());
            out.insert("viewType".into(), body["view"]["type"].clone());
        }
    }
    Some(Ok(out))
}

/// The row's `view`: `input` as a view, its location's name and place read when `check`.
pub fn view(src: &Sources, input: &Map<String, Value>, check: bool) -> Got<Value> {
    let (workspace, kind, id) = got!(location_of(src, input));
    let mut out = json!({"name": input.get("name"), "provider": "clickup", "workspace": workspace, "kind": kind, "id": id});
    if check {
        out.as_object_mut()?.extend(got!(located(src, kind, &id)));
    }
    for k in ["everyone", "showDone"] {
        if input.get(k) == Some(&json!(true)) {
            out[k] = json!(true);
        }
    }
    Some(crate::tickets::views::checked_view(&out).map_err(|m| Failure::new("usage", m)))
}

fn task_ok(t: &Value) -> bool {
    let status = &t["status"];
    let person = |p: &Value| {
        p.is_object() && p["id"].is_number() && nullish(p, "username") && nullish(p, "email")
    };
    t.is_object()
        && text_of(t, "id")
        && nullish(t, "custom_id")
        && text_of(t, "name")
        && nullish(t, "team_id")
        && nullish(t, "parent")
        && status.is_object()
        && text_of(status, "status")
        && nullish(status, "color")
        && nullish(status, "type")
        && maybe(t, "priority", |p| {
            p.is_object() && text_of(p, "priority") && nullish(p, "color")
        })
        && maybe(t, "assignees", |a| list_of(a, person))
        && maybe(t, "tags", |a| {
            list_of(a, |g| {
                g.is_object() && text_of(g, "name") && nullish(g, "tag_bg")
            })
        })
        && maybe(t, "due_date", |d| d.is_string() || d.is_number())
        && nullish(t, "markdown_description")
        && maybe(t, "list", |l| {
            l.is_object() && text_of(l, "name") && l.get("id").is_none_or(Value::is_string)
        })
        && maybe(t, "folder", |f| {
            f.is_object() && nullish(f, "name") && maybe(f, "hidden", Value::is_boolean)
        })
        && maybe(t, "space", |x| x.is_object() && text_of(x, "id"))
}

/// `categoryOfType`: open to do, custom in progress, done and closed done.
fn category(kind: &Value) -> &'static str {
    match kind.as_str() {
        Some("done" | "closed") => "done",
        Some("custom") => "indeterminate",
        _ => "new",
    }
}

/// A ClickUp person's account id, `String(a.id)`.
fn account_id(p: &Value) -> String {
    crate::shared::formats::js_json::number(p["id"].as_f64().unwrap_or_default()).to_string()
}

/// `priorityName`: ClickUp's word, its first UTF-16 unit upper-cased.
fn priority_name(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        // A character past U+FFFF is two units: its first alone does not change.
        Some(c) if c.len_utf16() == 1 => format!("{}{}", c.to_uppercase(), chars.as_str()),
        _ => name.to_owned(),
    }
}

/// `urlOf`: where a task opens in ClickUp, by the key Mesa names it by.
fn url_of(task: &Value, workspace: &str) -> String {
    let key = key_of(task);
    let team = task["team_id"].as_str().unwrap_or(workspace);
    if key == s(&task["id"]) || team.is_empty() {
        format!("https://app.clickup.com/t/{}", s(&task["id"]))
    } else {
        format!("https://app.clickup.com/t/{team}/{key}")
    }
}

/// `keyOfTask`: its custom id when its Workspace has them, else its id.
fn key_of(task: &Value) -> &str {
    task["custom_id"]
        .as_str()
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| s(&task["id"]))
}

/// `readClickupTasks`'s request: its path with its query but the page.
fn request(view: &Value, me: Option<&str>) -> String {
    let id = s(&view["id"]);
    if view["kind"] == "view" {
        return format!("/v2/view/{id}/task?");
    }
    let mut query = Vec::new();
    match s(&view["kind"]) {
        "folder" => query.push(format!("project_ids%5B%5D={id}")),
        "space" => query.push(format!("space_ids%5B%5D={id}")),
        _ => {}
    }
    query.push("subtasks=true".into());
    if view["showDone"] == true {
        query.push("include_closed=true".into());
    }
    if let Some(me) = me {
        query.push(format!("assignees%5B%5D={me}"));
    }
    let path = if view["kind"] == "list" {
        format!("/v2/list/{id}/task")
    } else {
        format!("/v2/team/{}/task", s(&view["workspace"]))
    };
    format!("{path}?{}&", query.join("&"))
}

/// Workspace `site`'s Spaces as Tracker scopes.
pub(super) fn scopes(src: &Sources, site: &Value) -> Got<Vec<Value>> {
    let spaces = got!(spaces_of(src, site));
    let scope = |x: &Value| json!({"id": scope_id::id_of("clickup", s(&site["id"]), "space", s(&x["id"])), "name": x["name"], "site": site["name"]});
    Some(Ok(spaces.iter().map(scope).collect()))
}

/// The row's `read`: the tasks `view` lists now, the request it sent, and whether there are
/// more; a saved view narrows by its own filters, so whose and closed are kept here. With `at` it
/// is that one page, most recently updated first, its Spaces named; else up to PAGES pages.
pub fn read(src: &Sources, view: &Value, at: Option<&str>) -> Got<Value> {
    let who = if view["everyone"] == true {
        None
    } else {
        Some(s(&got!(me(src))["id"]).to_owned())
    };
    let saved = view["kind"] == "view";
    let mut path = request(view, if saved { None } else { who.as_deref() });
    if at.is_some() && !saved {
        path.push_str("order_by=updated&");
    }
    let first = got!(Some(super::service::page_number(at, 0)));
    let last = first + if at.is_some() { 1 } else { PAGES };
    let what = format!("ClickUp {} {}'s tasks", s(&view["kind"]), s(&view["id"]));
    let mut tasks: Vec<Value> = Vec::new();
    let mut more = false;
    for page in first..last {
        let body = got!(clickup(
            src,
            &format!("{path}page={page}"),
            &what,
            None,
            |b| {
                b.is_object()
                    && list_of(&b["tasks"], task_ok)
                    && maybe(b, "last_page", Value::is_boolean)
            }
        ));
        let found = body["tasks"].as_array()?;
        more = match body["last_page"].as_bool() {
            Some(last) => !last,
            None => found.len() >= 100,
        };
        tasks.extend(found.iter().cloned());
        if !more {
            break;
        }
    }
    let kept = tasks.iter().filter(|t| {
        !saved
            || ((who.is_none()
                || t["assignees"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|p| Some(account_id(p)) == who)))
                && (view["showDone"] == true || t["status"]["type"] != "closed"))
    });
    let workspace = s(&view["workspace"]);
    // A task names its Space by id alone.
    let spaces = match at {
        Some(_) => {
            let sites = got!(src.reached("clickup"));
            match sites.iter().find(|x| x["id"] == workspace) {
                Some(site) => got!(scopes(src, site)),
                None => Vec::new(),
            }
        }
        None => Vec::new(),
    };
    let tickets: Vec<Value> = kept
        .map(|t| {
            let assignees: Vec<Value> = t["assignees"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| {
                    json!({"id": account_id(p), "name": person_name(p)})
                })
                .collect();
            let status = &t["status"];
            let mut out = json!({"key": key_of(t), "summary": t["name"], "status": status["status"], "statusId": status["status"], "category": category(&status["type"])});
            if let Some(color) = status["color"].as_str().filter(|c| !c.is_empty()) {
                out["color"] = json!(color);
            }
            if t["priority"].is_object() {
                out["priority"] = json!(priority_name(s(&t["priority"]["priority"])));
            }
            if let Some(first) = assignees.first() {
                out["assignee"] = first["name"].clone();
                out["assigneeId"] = first["id"].clone();
            }
            out["assignees"] = json!(assignees);
            if let Some(parent) = t["parent"].as_str().filter(|p| !p.is_empty()) {
                out["parent"] = json!(parent);
            }
            out["url"] = json!(url_of(t, workspace));
            let tags = t["tags"].as_array().into_iter().flatten();
            let tags: Vec<&Value> = tags.map(|g| &g["name"]).collect();
            out["activity"] = json!({"updated": t["date_updated"], "labels": tags});
            let id = scope_id::id_of("clickup", workspace, "space", s(&t["space"]["id"]));
            let space = spaces.iter().find(|x| x["id"] == id.as_str()).cloned();
            // A Space shared with the person in part is in no list of Spaces: its id stands in.
            let space = space.unwrap_or_else(|| json!({"id": id, "name": t["space"]["id"]}));
            let list = &t["list"];
            let list = list["id"].as_str().map(|id| json!({"id": id, "name": list["name"]}));
            // ClickUp does not say which Lists are sprints, so a task's List is its epic.
            out["place"] = json!({"scope": space, "sprint": null, "epic": list});
            out
        })
        .collect();
    let sent = path[..path.len() - 1].replace("%5B%5D", "[]");
    Some(Ok(
        json!({"tickets": tickets, "query": format!("GET {sent}"), "more": more, "next": more.then(|| last.to_string())}),
    ))
}

fn list_ok(l: &Value) -> bool {
    l.is_object()
        && text_of(l, "id")
        && text_of(l, "name")
        && maybe(l, "task_count", |c| c.is_number() || c.is_string())
}

/// `listOf`: a List, with how many tasks ClickUp counts in it.
fn list_out(l: &Value) -> Option<Value> {
    let mut out = json!({"id": l["id"], "name": l["name"]});
    let tasks = crate::shared::formats::js_json::number_value(&l["task_count"]);
    if !l["task_count"].is_null() && tasks.is_finite() {
        out["tasks"] = crate::shared::formats::js_json::number(tasks);
    }
    Some(out)
}

/// `spacesOf`: Workspace `site`'s Spaces, archived ones left out.
fn spaces_of(src: &Sources, site: &Value) -> Got<Vec<Value>> {
    let path = format!("/v2/team/{}/space?archived=false", s(&site["id"]));
    let what = format!("ClickUp Workspace {}'s spaces", s(&site["name"]));
    let body = got!(clickup(src, &path, &what, None, |b| {
        b.is_object()
            && list_of(&b["spaces"], |x| {
                x.is_object() && text_of(x, "id") && text_of(x, "name") && nullish(x, "color")
            })
    }));
    Some(Ok(body["spaces"].as_array()?.clone()))
}

/// Space `id`'s Folders with their Lists, and its Lists outside any Folder, archived ones left
/// out; `what` names it in an error.
fn lists_in(src: &Sources, id: &str, what: &str) -> Got<(Vec<Value>, Vec<Value>)> {
    let folders = got!(clickup(
        src,
        &format!("/v2/space/{id}/folder?archived=false"),
        &format!("{what}'s folders"),
        None,
        |b| b.is_object()
            && list_of(&b["folders"], |f| {
                f.is_object()
                    && text_of(f, "id")
                    && text_of(f, "name")
                    && maybe(f, "lists", |l| list_of(l, list_ok))
            })
    ));
    let lists = got!(clickup(
        src,
        &format!("/v2/space/{id}/list?archived=false"),
        &format!("{what}'s lists"),
        None,
        |b| b.is_object() && list_of(&b["lists"], list_ok)
    ));
    let lists_of = |v: &Value| -> Option<Vec<Value>> {
        v.as_array().into_iter().flatten().map(list_out).collect()
    };
    let folders = folders["folders"]
        .as_array()?
        .iter()
        .map(|f| Some(json!({"id": f["id"], "name": f["name"], "lists": lists_of(&f["lists"])?})))
        .collect::<Option<_>>()?;
    Some(Ok((folders, lists_of(&lists["lists"])?)))
}

/// The scopes in Space `scope` of Workspace `site`: its Folders, each before its Lists, then its
/// other Lists.
pub(super) fn scopes_in(src: &Sources, site: &Value, scope: &ScopeId) -> Got<Vec<Value>> {
    if scope.kind != "space" {
        return Some(Ok(Vec::new()));
    }
    let (folders, lists) = got!(lists_in(src, &scope.id, "ClickUp space"));
    let id_of = |kind: &str, x: &Value| scope_id::id_of("clickup", &scope.place, kind, s(&x["id"]));
    let part = |kind: &str, x: &Value| json!({"id": id_of(kind, x), "name": x["name"], "kind": kind, "site": site["name"]});
    let mut out = Vec::new();
    for folder in &folders {
        out.push(part("folder", folder));
        for list in folder["lists"].as_array().into_iter().flatten() {
            let mut list = part("list", list);
            list["parent"] = json!(id_of("folder", folder));
            out.push(list);
        }
    }
    out.extend(lists.iter().map(|list| part("list", list)));
    Some(Ok(out))
}

/// The provider's `locations`: each connected Workspace's Spaces, Folders and Lists
/// (`clickupLocations`), archived ones left out.
pub fn locations(src: &Sources) -> Got<Value> {
    let mut out = Vec::new();
    for site in got!(src.reached("clickup")) {
        let mut spaces = Vec::new();
        for space in got!(spaces_of(src, &site)) {
            let id = s(&space["id"]);
            let what = format!("ClickUp space {}", s(&space["name"]));
            let (folders, lists) = got!(lists_in(src, id, &what));
            let mut shown = json!({"id": space["id"], "name": space["name"]});
            if let Some(color) = space["color"].as_str().filter(|c| !c.is_empty()) {
                shown["color"] = json!(color);
            }
            shown["folders"] = json!(folders);
            shown["lists"] = json!(lists);
            spaces.push(shown);
        }
        out.push(json!({"id": site["id"], "name": site["name"], "spaces": spaces}));
    }
    Some(Ok(json!({"workspaces": out})))
}

/// The provider's `savedViews` (`clickupSavedViews`): the saved task views at each Workspace's
/// Everything level and in each of its Spaces.
pub fn saved_views(src: &Sources) -> Got<Value> {
    let mut places = Vec::new();
    for site in got!(src.reached("clickup")) {
        let workspace = site["id"].clone();
        places.push((
            workspace.clone(),
            format!("/v2/team/{}/view", s(&site["id"])),
            "Everything".to_owned(),
        ));
        for space in got!(spaces_of(src, &site)) {
            places.push((
                workspace.clone(),
                format!("/v2/space/{}/view", s(&space["id"])),
                s(&space["name"]).to_owned(),
            ));
        }
    }
    let mut views = Vec::new();
    for (workspace, path, place) in places {
        let body = got!(clickup(
            src,
            &path,
            &format!("ClickUp views in {place}"),
            None,
            |b| {
                b.is_object()
                    && list_of(&b["views"], |v| {
                        v.is_object()
                            && text_of(v, "id")
                            && text_of(v, "name")
                            && text_of(v, "type")
                    })
            }
        ));
        for v in body["views"].as_array()? {
            if TASK_VIEWS.contains(&s(&v["type"])) {
                views.push(json!({"id": v["id"], "name": v["name"], "type": v["type"], "workspace": workspace, "where": place}));
            }
        }
    }
    Some(Ok(json!({"views": views})))
}

/// `clickupIso`: a ClickUp time (Unix ms, text or number) as ISO 8601 (`new Date(Number(ms))`,
/// which drops a fraction), `Some(None)` for none. `None` for toISOString's RangeError (NaN, a
/// time past its range) and a year it writes with six digits, which the original words.
fn iso(ms: &Value) -> Option<Option<String>> {
    let n = match ms {
        Value::Null => return Some(None),
        Value::String(t) if t.is_empty() => return Some(None),
        Value::Number(n) if n.as_f64() == Some(0.0) => return Some(None),
        Value::String(_) | Value::Number(_) => {
            crate::shared::formats::js_json::number_value(ms).trunc()
        }
        _ => return None,
    };
    (0.0..253_402_300_800_000.0)
        .contains(&n)
        .then(|| Some(crate::shared::state::iso(n as i64)))
}

/// The row's `key`: a task id or custom id, or the one a task link names.
pub fn key(input: &str) -> Option<Result<String, Failure>> {
    let text = js_trim(input);
    let mut key = text;
    if text.starts_with("https:") || text.starts_with("http:") {
        // `clickupLink(new URL(text))`; a link URL refuses is the original's TypeError.
        let url = crate::shared::net::web_url::parse(text)?.ok()?;
        if let Some(rest) = url.path.strip_prefix("/t/") {
            let rest = rest.strip_suffix('/').unwrap_or(rest);
            let parts: Vec<&str> = rest.split('/').collect();
            if parts.len() <= 2 && parts.iter().all(|p| is_id(p)) {
                key = parts[parts.len() - 1];
            }
        }
    }
    if !is_id(key) {
        let message = format!("{input} is not a ClickUp task id or custom id");
        return Some(Err(Failure::new("usage", message)));
    }
    Some(Ok(key.to_owned()))
}

/// `linksOf`: the task links `key` may name, its id, or its custom id in `at` or in each
/// connected Workspace (the Workspace, empty for a plain id).
fn links_of(src: &Sources, key: &str, at: Option<&str>) -> Got<Vec<String>> {
    if !key.contains('-') {
        return Some(Ok(vec![String::new()]));
    }
    if let Some(at) = at.filter(|a| !a.is_empty()) {
        return Some(Ok(vec![at.to_owned()]));
    }
    let sites = got!(src.reached("clickup"));
    Some(Ok(sites
        .iter()
        .map(|s| s["id"].as_str().unwrap_or_default().to_owned())
        .collect()))
}

/// `customQuery`: what names a task by its custom id in its Workspace.
fn custom(workspace: &str) -> String {
    if workspace.is_empty() {
        String::new()
    } else {
        format!("custom_task_ids=true&team_id={workspace}")
    }
}

/// `path` with the parts of `query` that say something.
fn with_query(path: String, query: &[&str]) -> String {
    let said: Vec<&str> = query.iter().copied().filter(|q| !q.is_empty()).collect();
    if said.is_empty() {
        path
    } else {
        format!("{path}?{}", said.join("&"))
    }
}

/// `taskPath`: task `key` in `workspace`, with `query`.
fn task_path(key: &str, workspace: &str, query: &str) -> String {
    with_query(format!("/v2/task/{key}"), &[query, &custom(workspace)])
}

/// `task`: task `key` whole from the first Workspace that has it, and that Workspace.
fn task(src: &Sources, key: &str, at: Option<&str>) -> Got<(Value, String)> {
    let mut missing = None;
    for workspace in got!(links_of(src, key, at)) {
        let path = task_path(key, &workspace, "include_markdown_description=true");
        match clickup(src, &path, &format!("ClickUp task {key}"), None, task_ok)? {
            Ok(task) => return Some(Ok((task, workspace))),
            Err(f) if f.code == "not_found" => missing = Some(f),
            Err(f) => return Some(Err(f)),
        }
    }
    Some(Err(missing?))
}

/// The path of the `part` of task `key` in `workspace`, with `query`.
pub(super) fn part_path(key: &str, part: &str, workspace: &str, query: &str) -> String {
    with_query(
        format!("/v2/task/{key}/{part}"),
        &[&custom(workspace), query],
    )
}

/// `clickupComments`: every comment on a task, oldest first, ClickUp answering 25 at a time,
/// newest first.
pub(super) fn comments(src: &Sources, key: &str, workspace: &str, what: &str) -> Got<Vec<Value>> {
    let mut all: Vec<Value> = Vec::new();
    loop {
        let from = all
            .last()
            .map(|l| format!("start={}&start_id={}", s(&l["date"]), s(&l["id"])))
            .unwrap_or_default();
        let path = part_path(key, "comment", workspace, &from);
        let page = got!(clickup(
            src,
            &path,
            &format!("{what}'s comments"),
            None,
            |b| {
                list_of(&b["comments"], |c| {
                    c.is_object()
                        && text_of(c, "id")
                        && text_of(c, "comment_text")
                        && maybe(c, "user", |u| u.is_object() && nullish(u, "username"))
                        && text_of(c, "date")
                })
            }
        ));
        let found = page["comments"].as_array()?;
        let fresh: Vec<Value> = found
            .iter()
            .filter(|c| !all.iter().any(|seen| seen["id"] == c["id"]))
            .cloned()
            .collect();
        let stop = found.len() < 25 || fresh.is_empty();
        all.extend(fresh);
        if stop {
            all.reverse();
            return Some(Ok(all));
        }
    }
}

/// `maybe` of a read: its value, or none when it failed.
fn or_none(read: Got<Value>) -> Option<Option<Value>> {
    Some(read?.ok())
}

/// `peopleOf`: a task's assignees by name and account id.
fn people(task: &Value) -> Vec<Value> {
    task["assignees"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| json!({"name": person_name(a), "accountId": account_id(a)}))
        .collect()
}

/// The row's `show`: task `key` whole, its comments, Space, Folder, List and parent, and whether
/// it is the person's.
pub fn show(src: &Sources, key: &str, at: Option<&str>) -> Got<Value> {
    let (raw, workspace) = got!(task(src, key, at));
    // Read together, as Promise.all does; a Space or parent that fails leaves its name out.
    let said = comments(src, key, &workspace, &format!("ClickUp task {key}"));
    let user = me(src);
    let space = match raw["space"]["id"].as_str() {
        Some(id) if raw["space"].is_object() => or_none(clickup(
            src,
            &format!("/v2/space/{id}"),
            "its Space",
            None,
            |b| text_of(b, "name"),
        ))?,
        _ => None,
    };
    let parent = match raw["parent"].as_str().filter(|p| !p.is_empty()) {
        Some(p) => or_none(clickup(
            src,
            &format!("/v2/task/{p}"),
            "its parent task",
            None,
            task_ok,
        ))?,
        None => None,
    };
    let (said, user) = (got!(said), got!(user));
    let assignees = people(&raw);
    let status = &raw["status"];
    let mut out = json!({
        "key": key_of(&raw),
        "summary": raw["name"],
        "status": status["status"],
        "category": category(&status["type"]),
    });
    if let Some(c) = status["color"].as_str().filter(|c| !c.is_empty()) {
        out["color"] = json!(c);
    }
    if let Some(first) = assignees.first() {
        out["assignee"] = first.clone();
    }
    out["assignees"] = json!(assignees);
    if raw["priority"].is_object() {
        out["priority"] = json!(priority_name(s(&raw["priority"]["priority"])));
        if let Some(c) = raw["priority"]["color"].as_str().filter(|c| !c.is_empty()) {
            out["priorityColor"] = json!(c);
        }
    }
    let labels: Vec<Value> = raw["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| label(&t["name"], &t["tag_bg"]))
        .collect();
    out["labels"] = json!(labels);
    if let Some(due) = iso(&raw["due_date"])? {
        out["due"] = json!(due);
    }
    if let Some(name) = raw["creator"]["username"].as_str() {
        out["reporter"] = json!(name);
    }
    if let Some(created) = iso(&raw["date_created"])? {
        out["created"] = json!(created);
    }
    if let Some(updated) = iso(&raw["date_updated"])? {
        out["updated"] = json!(updated);
    }
    let folder = if raw["folder"]["hidden"] == true {
        &Value::Null
    } else {
        &raw["folder"]["name"]
    };
    let space_name = space.as_ref().map_or(&Value::Null, |x| &x["name"]);
    let path: Vec<&str> = [space_name, folder, &raw["list"]["name"]]
        .into_iter()
        .filter_map(|p| p.as_str().filter(|p| !p.is_empty()))
        .collect();
    out["path"] = json!(path);
    if let Some(p) = &parent {
        out["parent"] = json!({"key": key_of(p), "summary": p["name"]});
    }
    out["description"] = json!(s(&raw["markdown_description"]));
    let mut listed = Vec::new();
    for c in &said {
        listed.push(json!({
            "author": c["user"]["username"].as_str().unwrap_or("Someone"),
            "created": iso(&c["date"])?.unwrap_or_default(),
            "markdown": c["comment_text"],
        }));
    }
    out["comments"] = json!(listed);
    out["url"] = json!(url_of(&raw, &workspace));
    out["mine"] = json!(assignees.iter().any(|a| a["accountId"] == user["id"]));
    Some(Ok(out))
}

/// The row's `place`: the Workspace `at` names, or the first connected.
pub fn place(src: &Sources, at: Option<&str>) -> Got<String> {
    let sites = got!(src.reached("clickup"));
    let site = sites
        .iter()
        .find(|x| at.is_some_and(|a| x["id"] == a))
        .or(sites.first());
    Some(Ok(site
        .and_then(|x| x["name"].as_str())
        .unwrap_or("ClickUp")
        .to_owned()))
}

/// The Workspace task `key` is in; empty for a task's own id, which needs none.
pub(super) fn workspace_of(src: &Sources, key: &str, at: Option<&str>) -> Got<String> {
    let links = got!(links_of(src, key, at));
    Some(Ok(match links.as_slice() {
        [one] => one.clone(),
        _ => got!(task(src, key, at)).1,
    }))
}

/// The row's `comment`: `text` as a comment on task `key`.
pub fn comment(src: &Sources, key: &str, at: Option<&str>, text: &str) -> Got<()> {
    let workspace = got!(workspace_of(src, key, at));
    let path = part_path(key, "comment", &workspace, "");
    let body = json!({"comment_text": text, "notify_all": false});
    let body = crate::shared::formats::js_json::compact(&body);
    got!(clickup_post(
        src,
        &path,
        &format!("Commenting on {key}"),
        &body
    ));
    Some(Ok(()))
}

/// The row's `assign`: the person added beside the task's other assignees, by their name.
pub fn assign(src: &Sources, key: &str, at: Option<&str>) -> Got<String> {
    let workspace = got!(workspace_of(src, key, at));
    let user = got!(me(src));
    let id: f64 = user["id"].as_str()?.parse().ok()?;
    let body = crate::shared::formats::js_json::compact(
        &json!({"assignees": {"add": [crate::shared::formats::js_json::number(id)], "rem": []}}),
    );
    let path = task_path(key, &workspace, "");
    let after = got!(clickup(
        src,
        &path,
        &format!("Assigning {key}"),
        Some(&body),
        task_ok
    ));
    if !people(&after).iter().any(|a| a["accountId"] == user["id"]) {
        return Some(Err(Failure::new(
            "usage",
            format!("ClickUp did not add you to {key}"),
        )));
    }
    Some(Ok(s(&user["name"]).to_owned()))
}

/// The `statuses` of a List, Folder or Space.
fn statuses_ok(b: &Value) -> bool {
    maybe(b, "statuses", |all| {
        list_of(all, |x| {
            x.is_object()
                && text_of(x, "status")
                && text_of(x, "type")
                && x.get("orderindex")
                    .is_some_and(|o| crate::shared::formats::js_json::number_value(o).is_finite())
        })
    })
}

/// The `statuses` of `place` in ClickUp's order: its groups, and the order index within one.
fn ordered(place: &Value) -> Vec<&Value> {
    let mut all: Vec<&Value> = place["statuses"].as_array().into_iter().flatten().collect();
    let at = |x: &Value| {
        let group = match s(&x["type"]) {
            "open" => 0,
            "done" => 2,
            "closed" => 3,
            _ => 1,
        };
        let order = crate::shared::formats::js_json::number_value(&x["orderindex"]);
        (group, order)
    };
    all.sort_by(|a, b| {
        at(a)
            .partial_cmp(&at(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    all
}

/// The statuses of the List, Folder or Space `view` lists the tasks of, a saved view's being where
/// it is kept; none for Everything. A status is told by its name, as a task's is.
pub(super) fn columns(src: &Sources, view: &Value) -> Got<Option<Vec<Value>>> {
    let mut kind = s(&view["kind"]);
    let mut id = s(&view["id"]).to_owned();
    if kind == "view" {
        let path = format!("/v2/view/{id}");
        let body = got!(clickup(src, &path, "ClickUp view", None, Value::is_object));
        let parent = &body["view"]["parent"];
        kind = match parent["type"].as_u64() {
            Some(4) => "space",
            Some(5) => "folder",
            Some(6) => "list",
            _ => "",
        };
        id = parent["id"]
            .as_str()
            .map_or_else(|| parent["id"].to_string(), str::to_owned);
    }
    if !["list", "folder", "space"].contains(&kind) || !is_id(&id) {
        return Some(Ok(None));
    }
    let what = format!("ClickUp {kind} {id}'s statuses");
    let path = format!("/v2/{kind}/{id}");
    let place = got!(clickup(src, &path, &what, None, statuses_ok));
    let of = |x: &Value| {
        columns::of_status(
            &x["status"],
            &x["status"],
            category(&x["type"]),
            &x["color"],
        )
    };
    let all: Vec<Value> = ordered(&place).into_iter().map(of).collect();
    Some(Ok((!all.is_empty()).then_some(all)))
}

/// The row's `reachable`: task `key`'s status, and its List's, that one too, in ClickUp's order; `in` is the
/// Workspace it was found in.
pub fn reachable(src: &Sources, key: &str, at: Option<&str>) -> Got<Value> {
    let (found, workspace) = got!(task(src, key, at));
    let now = &found["status"];
    let mut to: Vec<Value> = Vec::new();
    if let Some(list) = found["list"]["id"].as_str().filter(|l| !l.is_empty()) {
        let path = format!("/v2/list/{list}");
        let what = format!("The List of {key}");
        let read = got!(clickup(src, &path, &what, None, |b| {
            b["statuses"].is_array() && statuses_ok(b)
        }));
        for x in ordered(&read) {
            let mut status = json!({"name": x["status"], "category": category(&x["type"])});
            if x["color"].is_string() {
                status["color"] = x["color"].clone();
            }
            to.push(status);
        }
    }
    Some(Ok(
        json!({"status": now["status"], "category": category(&now["type"]), "in": workspace, "to": to}),
    ))
}

/// The row's `move_to`: task `key` in `workspace` set to the status `to` (of `reachable`).
pub fn move_to(src: &Sources, key: &str, workspace: &str, to: &Value) -> Got<String> {
    let name = s(&to["name"]);
    let body = crate::shared::formats::js_json::compact(&json!({"status": name}));
    let after = got!(clickup(
        src,
        &task_path(key, workspace, ""),
        &format!("Moving {key} to {name}"),
        Some(&body),
        task_ok
    ));
    Some(Ok(s(&after["status"]["status"]).to_owned()))
}

/// `String(ms)` of a ClickUp time when truthy: a task's or page's revision.
fn revision_of(ms: &Value) -> Option<Option<String>> {
    Some(match ms {
        Value::String(t) if !t.is_empty() => Some(t.clone()),
        Value::Number(n) if n.as_f64()? != 0.0 => {
            Some(crate::shared::formats::js_json::compact(ms))
        }
        _ => None,
    })
}

/// clickup-item.ts `clickupItem`: the task or Doc page `r`'s URL names, as an item; none when
/// unchanged since `previous` (its `date_updated`).
pub fn item(
    src: &Sources,
    r: &crate::sources::items::links::ItemRef,
    previous: Option<&str>,
) -> Got<Option<crate::sources::items::links::Item>> {
    use crate::sources::items::links::{Clickup, Item};
    let millis = |v: &Value, k: &str| maybe(v, k, |x| x.is_string() || x.is_number());
    let Some(link) = crate::sources::items::links::clickup_link(&r.url) else {
        let message = format!("{} is not a ClickUp task or Doc page", r.url);
        return Some(Err(Failure::new("usage", message)));
    };
    let (id, workspace) = match link {
        Clickup::Page(workspace, doc, page) => {
            let path = format!(
                "/v3/workspaces/{workspace}/docs/{doc}/pages/{page}?content_format=text/md"
            );
            let raw = got!(clickup(
                src,
                &path,
                &format!("ClickUp Doc page {page}"),
                None,
                |p| {
                    p.is_object()
                        && nullish(p, "name")
                        && nullish(p, "content")
                        && millis(p, "date_updated")
                }
            ));
            let revision = revision_of(&raw["date_updated"])?;
            if revision.is_some() && revision.as_deref() == previous {
                return Some(Ok(None));
            }
            let name = s(&raw["name"]);
            return Some(Ok(Some(Item {
                title: if name.is_empty() { "Untitled" } else { name }.to_owned(),
                markdown: js_trim(s(&raw["content"])).to_owned(),
                revision,
            })));
        }
        Clickup::Task(id, workspace) => (id, workspace.unwrap_or("")),
    };
    let what = format!("ClickUp task {id}");
    let path = task_path(id, workspace, "include_markdown_description=true");
    let raw = got!(clickup(src, &path, &what, None, |t| {
        t.is_object()
            && text_of(t, "id")
            && nullish(t, "custom_id")
            && text_of(t, "name")
            && nullish(t, "markdown_description")
            && maybe(t, "status", |x| x.is_object() && text_of(x, "status"))
            && maybe(t, "list", |x| x.is_object() && text_of(x, "name"))
            && maybe(t, "assignees", |a| {
                list_of(a, |p| p.is_object() && nullish(p, "username"))
            })
            && maybe(t, "tags", |a| {
                list_of(a, |g| g.is_object() && text_of(g, "name"))
            })
            && millis(t, "date_created")
            && millis(t, "date_updated")
    }));
    let revision = revision_of(&raw["date_updated"])?;
    if revision.is_some() && revision.as_deref() == previous {
        return Some(Ok(None));
    }
    let text = |v: &Value| v.as_str().map(str::to_owned);
    let assignees = raw["assignees"].as_array().map(|a| {
        a.iter()
            .filter_map(|p| p["username"].as_str().filter(|u| !u.is_empty()))
            .collect::<Vec<_>>()
            .join(", ")
    });
    let tags = raw["tags"].as_array().map(|a| {
        a.iter()
            .filter_map(|g| g["name"].as_str())
            .collect::<Vec<_>>()
            .join(", ")
    });
    let lines = crate::sources::items::links::facts(&[
        ("Status", text(&raw["status"]["status"])),
        ("List", text(&raw["list"]["name"])),
        ("Assignees", assignees),
        ("Tags", tags),
        ("Created", iso(&raw["date_created"])?),
        ("Updated", iso(&raw["date_updated"])?),
    ]);
    let mut discussion = Vec::new();
    for c in got!(comments(src, id, workspace, &what)) {
        let when = iso(&c["date"])?.unwrap_or_else(|| "undefined".into());
        let who = match &c["user"]["username"] {
            Value::String(u) => u.as_str(),
            _ => "Someone",
        };
        discussion.push(format!(
            "### {who}, {when}\n\n{}",
            js_trim(s(&c["comment_text"]))
        ));
    }
    let description = js_trim(s(&raw["markdown_description"]));
    let title = match raw["custom_id"].as_str().filter(|c| !c.is_empty()) {
        Some(custom) => format!("{custom}: {}", s(&raw["name"])),
        None => s(&raw["name"]).to_owned(),
    };
    Some(Ok(Some(Item {
        title,
        markdown: crate::sources::items::links::ticket_markdown(lines, description, &discussion),
        revision,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(text: &str) -> Option<Option<(String, &'static str, String)>> {
        location_link(&crate::shared::net::web_url::parse(text)?.ok()?)
    }

    #[test]
    fn links_name_a_location() {
        let at = |k: &'static str, id: &str| Some(Some(("9".to_owned(), k, id.to_owned())));
        assert_eq!(link("https://app.clickup.com/9/v/li/12"), at("list", "12"));
        assert_eq!(
            link("https://app.clickup.com/9/v/b/f/34?x=1"),
            at("folder", "34")
        );
        assert_eq!(
            link("https://app.clickup.com/9/v/l/6-56-1"),
            at("view", "6-56-1")
        );
        assert_eq!(link("https://app.clickup.com/9/v/dc/1/2"), Some(None));
        assert_eq!(link("https://app.clickup.com/9/v/b/li"), Some(None));
        assert_eq!(link("https://example.com/9/v/li/12"), Some(None));
        assert_eq!(link("https://app.clickup.com/9/v/toString/1"), None);
    }

    #[test]
    fn counts_read_as_numbers() {
        assert_eq!(priority_name("urgent"), "Urgent");
    }
}
