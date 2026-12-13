//! ClickUp's row of the ticket providers (tickets/clickup-provider.ts over clickup-view.ts,
//! clickup-tasks.ts and sources/clickup-locations.ts): a view over a List, every List in a
//! Folder or Space, or a saved view, what it lists now, the signed-in account, and the Spaces,
//! Folders, Lists and saved views a view picks from. Reads only; the fan-outs core sends a few at
//! a time are sent one after another here.

use std::sync::OnceLock;

use serde_json::{Map, Value, json};

use crate::jira::got;
use crate::output::Failure;
use crate::schema::js_trim;
use crate::source_calls::{clickup, nullish, text_of};
use crate::source_fetch::{Got, Sources, not_connected};

const KINDS: [&str; 4] = ["list", "folder", "space", "view"];
/// How many pages of 100 tasks one read takes at most.
const PAGES: usize = 3;
/// The view types that show tasks; Docs, chats, forms and the like do not.
const TASK_VIEWS: [&str; 11] = [
    "list", "board", "calendar", "gantt", "table", "timeline", "workload", "box", "map",
    "mind_map", "team",
];
/// Object.prototype's names, which a lookup in a plain object finds too.
const PROTO: [&str; 12] = [
    "constructor",
    "__proto__",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

/// ClickupViewSchema's ID: `^[\w-]+$`.
fn is_id(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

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

/// `workspaces`: the connected Workspaces, or not connected.
fn workspaces(src: &Sources) -> Got<Vec<Value>> {
    match got!(src.sites("clickup")) {
        Some(sites) if !sites.is_empty() => Some(Ok(sites)),
        _ => Some(Err(not_connected("clickup"))),
    }
}

/// The provider's `me`: the signed-in account, read once (`viewer`); callers that share one read
/// share its failure too.
pub fn me(src: &Sources) -> Got<Value> {
    static VIEWER: OnceLock<Got<Value>> = OnceLock::new();
    VIEWER
        .get_or_init(|| crate::source_calls::account(src, "clickup"))
        .clone()
}

/// `clickupLocationLink`: the Workspace, kind and id a ClickUp link names; `Ok(None)` for
/// another link, `None` for a path a plain object's lookup would read oddly.
fn location_link(url: &crate::web_url::WebUrl) -> Option<Option<(String, &'static str, String)>> {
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
    if PROTO.contains(&code) || PROTO.contains(&first) {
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
        let url = match crate::web_url::parse(text_of_kind)? {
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
            let sites = got!(workspaces(src));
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
    if let Some(parsed) = crate::ticket_views::parse_view(&out) {
        return Some(Ok(parsed));
    }
    // parseWith: the first issue, in ClickupViewSchema's order.
    let message = match crate::ticket_views::name_issue(&out) {
        Some(m) => m,
        None if !is_id(&workspace) => "Invalid string: must match pattern /^[\\w-]+$/",
        None => return None,
    };
    Some(Err(Failure::new("usage", message)))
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
    crate::js_json::number(p["id"].as_f64().unwrap_or_default()).to_string()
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

/// The row's `read`: the tasks `view` lists now, up to PAGES pages, the request it sent, and
/// whether there are more; a saved view narrows by its own filters, so whose and closed are
/// kept here.
pub fn read(src: &Sources, view: &Value) -> Got<Value> {
    let who = if view["everyone"] == true {
        None
    } else {
        Some(s(&got!(me(src))["id"]).to_owned())
    };
    let saved = view["kind"] == "view";
    let path = request(view, if saved { None } else { who.as_deref() });
    let what = format!("ClickUp {} {}'s tasks", s(&view["kind"]), s(&view["id"]));
    let mut tasks: Vec<Value> = Vec::new();
    let mut more = false;
    for page in 0..PAGES {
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
    let tickets: Vec<Value> = kept
        .map(|t| {
            let assignees: Vec<Value> = t["assignees"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| {
                    let name = [&p["username"], &p["email"]]
                        .into_iter()
                        .find_map(|n| n.as_str().filter(|n| !n.is_empty()))
                        .unwrap_or("Someone");
                    json!({"id": account_id(p), "name": name})
                })
                .collect();
            let status = &t["status"];
            let mut out = json!({"key": key_of(t), "summary": t["name"], "status": status["status"], "category": category(&status["type"])});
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
            out
        })
        .collect();
    let sent = path[..path.len() - 1].replace("%5B%5D", "[]");
    Some(Ok(
        json!({"tickets": tickets, "query": format!("GET {sent}"), "more": more}),
    ))
}

/// `Number(task_count)` when finite; `None` for a text this reading does not vouch for.
fn task_count(count: &Value) -> Option<Option<f64>> {
    match count {
        Value::Number(n) => Some(n.as_f64()),
        Value::String(text) => {
            let t = js_trim(text);
            let unsigned = t.strip_prefix('+').unwrap_or(t);
            if t.is_empty() {
                Some(Some(0.0))
            } else if crate::lookups::plain_number(unsigned) && !unsigned.starts_with('-') {
                Some(unsigned.parse().ok())
            } else if crate::lookups::plain_number(t) {
                Some(t.parse().ok())
            } else if !t.bytes().any(|b| b.is_ascii_digit()) {
                // NaN, or Infinity: not finite either way.
                Some(None)
            } else {
                // shortcut: hex, exponents and the like go to the original, until a JS Number reader exists.
                None
            }
        }
        _ => Some(None),
    }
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
    if let Some(n) = task_count(&l["task_count"])?.filter(|n| n.is_finite()) {
        out["tasks"] = crate::js_json::number(n);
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

/// The provider's `locations`: each connected Workspace's Spaces, Folders and Lists
/// (`clickupLocations`), archived ones left out.
pub fn locations(src: &Sources) -> Got<Value> {
    let mut out = Vec::new();
    for site in got!(workspaces(src)) {
        let mut spaces = Vec::new();
        for space in got!(spaces_of(src, &site)) {
            let id = s(&space["id"]);
            let what = format!("ClickUp space {}", s(&space["name"]));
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
            let mut shown = json!({"id": space["id"], "name": space["name"]});
            if let Some(color) = space["color"].as_str().filter(|c| !c.is_empty()) {
                shown["color"] = json!(color);
            }
            let folders: Vec<Value> = folders["folders"]
                .as_array()?
                .iter()
                .map(|f| {
                    Some(json!({"id": f["id"], "name": f["name"], "lists": lists_of(&f["lists"])?}))
                })
                .collect::<Option<_>>()?;
            shown["folders"] = json!(folders);
            shown["lists"] = json!(lists_of(&lists["lists"])?);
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
    for site in got!(workspaces(src)) {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn link(text: &str) -> Option<Option<(String, &'static str, String)>> {
        location_link(&crate::web_url::parse(text)?.ok()?)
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
        assert_eq!(task_count(&json!("12")), Some(Some(12.0)));
        assert_eq!(task_count(&json!(" ")), Some(Some(0.0)));
        assert_eq!(task_count(&json!("many")), Some(None));
        assert_eq!(task_count(&json!("0x1")), None);
        assert_eq!(priority_name("urgent"), "Urgent");
    }
}
