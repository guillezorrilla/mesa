//! sources/clickup-tree.ts: ClickUp's tree, its node ids `<kind>:<workspace>:<id>...`:
//! `(root) > workspace > space > folder > list > task`, `space > list`, and `workspace > Docs > doc >
//! page > page ...`. A list's tasks page by ClickUp's `page` (the cursor its number), the Docs by
//! ClickUp's cursor; the rest come whole. ClickUp has no text search: a search reads the tasks
//! (or Docs, or pages) under the node and keeps those whose name holds it.

use serde_json::Value;

use crate::cli::output::Failure;
use crate::sources::browse::{PAGE_SIZE, Page, field, holds, names, usage};
use crate::sources::calls::{clickup, nullish, text_of};
use crate::sources::fetch::{Got, Sources};
use crate::tickets::jira::got;

const WEB: &str = "https://app.clickup.com";

/// KINDS: each kind and how many ids follow its Workspace.
const KINDS: [(&str, usize); 8] = [
    ("workspace", 0),
    ("space", 1),
    ("folder", 1),
    ("list", 1),
    ("task", 1),
    ("docs", 0),
    ("doc", 1),
    ("page", 2),
];

fn word(part: &str) -> bool {
    !part.is_empty()
        && part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// A parsed node: its kind, Workspace and ids.
struct Node<'a> {
    kind: &'a str,
    workspace: &'a str,
    ids: Vec<&'a str>,
}

fn parse(id: &str) -> Result<Node<'_>, Failure> {
    let parts: Vec<&str> = id.split(':').collect();
    let (kind, workspace) = (parts[0], parts.get(1).copied().unwrap_or(""));
    let ids: Vec<&str> = parts.get(2..).unwrap_or(&[]).to_vec();
    let fits = KINDS.iter().any(|(k, n)| *k == kind && *n == ids.len());
    if fits && word(workspace) && ids.iter().all(|p| word(p)) {
        return Ok(Node {
            kind,
            workspace,
            ids,
        });
    }
    Err(usage(format!(
        "{id} is not a ClickUp node: take ids from mesa sources browse clickup"
    )))
}

fn child(
    kind: &str,
    workspace: &str,
    ids: &[&str],
    title: &str,
    url: String,
    more: bool,
    importable: bool,
) -> Value {
    let id = [kind, workspace]
        .iter()
        .chain(ids)
        .copied()
        .collect::<Vec<_>>()
        .join(":");
    let title = if title.is_empty() { "Untitled" } else { title };
    crate::sources::browse::child(id, kind, title, url, more, importable)
}

/// `named`.
fn named(v: &Value) -> bool {
    v.is_object() && text_of(v, "id") && text_of(v, "name")
}

fn list_of(b: &Value, key: &str, item: impl Fn(&Value) -> bool) -> bool {
    b.is_object() && b[key].as_array().is_some_and(|a| a.iter().all(item))
}

/// `pageOf`: the page number a cursor names, 0 for none.
fn page_of(cursor: Option<&str>) -> Result<f64, Failure> {
    let page = cursor.map_or(0.0, crate::shared::formats::js_json::number_of);
    if page.is_finite() && page.fract() == 0.0 && page >= 0.0 {
        return Ok(page);
    }
    let shown = cursor.unwrap_or("undefined");
    Err(usage(format!("{shown} is not a ClickUp cursor")))
}

/// `tasks`: one page of the tasks at `path`, those whose name (or custom id) holds `search`.
fn tasks(
    src: &Sources,
    workspace: &str,
    path: &str,
    filter: &str,
    cursor: Option<&str>,
    search: Option<&str>,
) -> Got<Page> {
    let page = match page_of(cursor) {
        Err(f) => return Some(Err(f)),
        Ok(page) => page,
    };
    let number = crate::shared::formats::js_json::number_text;
    let at = format!("{path}?page={}&include_closed=true{filter}", number(page));
    let what = format!("ClickUp tasks at {path}");
    let body = got!(clickup(src, &at, &what, None, |b| {
        list_of(b, "tasks", |t| named(t) && nullish(t, "custom_id"))
            && b.get("last_page").is_none_or(Value::is_boolean)
    }));
    let all = body["tasks"].as_array()?;
    let children = all
        .iter()
        .filter(|t| {
            let custom = t["custom_id"].as_str().unwrap_or_default();
            holds(field(t, "name"), search) || holds(custom, search)
        })
        .map(|t| {
            let id = field(t, "id");
            let title = match t["custom_id"].as_str().filter(|c| !c.is_empty()) {
                Some(c) => format!("{c}: {}", field(t, "name")),
                None => field(t, "name").to_owned(),
            };
            child(
                "task",
                workspace,
                &[id],
                &title,
                format!("{WEB}/t/{id}"),
                false,
                true,
            )
        })
        .collect();
    let last = body["last_page"].as_bool().unwrap_or(all.is_empty());
    Page::more(children, (!last).then(|| number(page + 1.0)))
}

fn list_child(workspace: &str, list: &Value) -> Value {
    let id = field(list, "id");
    let url = format!("{WEB}/{workspace}/v/li/{id}");
    child(
        "list",
        workspace,
        &[id],
        field(list, "name"),
        url,
        true,
        false,
    )
}

fn workspace_children(src: &Sources, workspace: &str) -> Got<Page> {
    let path = format!("/v2/team/{workspace}/space?archived=false");
    let what = format!("ClickUp Workspace {workspace}'s spaces");
    let body = got!(clickup(src, &path, &what, None, |b| list_of(
        b, "spaces", named
    )));
    let mut children: Vec<Value> = body["spaces"]
        .as_array()?
        .iter()
        .map(|s| {
            let id = field(s, "id");
            let url = format!("{WEB}/{workspace}/v/s/{id}");
            child(
                "space",
                workspace,
                &[id],
                field(s, "name"),
                url,
                true,
                false,
            )
        })
        .collect();
    let url = format!("{WEB}/{workspace}/docs");
    children.push(child("docs", workspace, &[], "Docs", url, true, false));
    Page::whole(children)
}

/// `spaceChildren`: a space's folders, then its lists outside any folder.
fn space_children(src: &Sources, workspace: &str, space: &str) -> Got<Page> {
    let what = format!("ClickUp space {space}");
    let path = format!("/v2/space/{space}/folder?archived=false");
    let folders = got!(clickup(
        src,
        &path,
        &format!("{what}'s folders"),
        None,
        |b| { list_of(b, "folders", named) }
    ));
    let path = format!("/v2/space/{space}/list?archived=false");
    let lists = got!(clickup(src, &path, &format!("{what}'s lists"), None, |b| {
        list_of(b, "lists", named)
    }));
    let mut children: Vec<Value> = folders["folders"]
        .as_array()?
        .iter()
        .map(|f| {
            let id = field(f, "id");
            let url = format!("{WEB}/{workspace}/v/f/{id}");
            child(
                "folder",
                workspace,
                &[id],
                field(f, "name"),
                url,
                true,
                false,
            )
        })
        .collect();
    children.extend(
        lists["lists"]
            .as_array()?
            .iter()
            .map(|l| list_child(workspace, l)),
    );
    Page::whole(children)
}

/// `docs`: one page of the Workspace's Docs, those whose name holds `search`.
fn docs(src: &Sources, workspace: &str, cursor: Option<&str>, search: Option<&str>) -> Got<Page> {
    let mut query = format!("limit={PAGE_SIZE}");
    if let Some(c) = cursor {
        query.push_str(&format!(
            "&cursor={}",
            crate::shared::net::http::form_encode(c)
        ));
    }
    let path = format!("/v3/workspaces/{workspace}/docs?{query}");
    let what = format!("ClickUp Workspace {workspace}'s Docs");
    let body = got!(clickup(src, &path, &what, None, |b| {
        list_of(b, "docs", named) && nullish(b, "next_cursor")
    }));
    let children = body["docs"]
        .as_array()?
        .iter()
        .filter(|d| holds(field(d, "name"), search))
        .map(|d| {
            let id = field(d, "id");
            let url = format!("{WEB}/{workspace}/v/dc/{id}");
            child("doc", workspace, &[id], field(d, "name"), url, true, false)
        })
        .collect();
    Page::more(children, body["next_cursor"].as_str().map(str::to_owned))
}

/// `listedSchema`: a page, its name nullish and its pages nullish, each one again.
fn listed_ok(p: &Value) -> bool {
    p.is_object()
        && text_of(p, "id")
        && nullish(p, "name")
        && p.get("pages")
            .is_none_or(|ps| ps.is_null() || ps.as_array().is_some_and(|a| a.iter().all(listed_ok)))
}

/// `all`: every page, each before the pages under it.
fn all_of(pages: &[Value]) -> Vec<&Value> {
    pages
        .iter()
        .flat_map(|p| {
            let under = p["pages"].as_array().map_or(&[][..], Vec::as_slice);
            std::iter::once(p).chain(all_of(under))
        })
        .collect()
}

/// `docPages`: a Doc's pages under `page` (its top pages when none), or with `search` every page
/// under it whose name holds it.
fn doc_pages(
    src: &Sources,
    workspace: &str,
    doc: &str,
    page: Option<&str>,
    search: Option<&str>,
) -> Got<Page> {
    let path = format!("/v3/workspaces/{workspace}/docs/{doc}/page_listing");
    let what = format!("ClickUp Doc {doc}'s pages");
    let listing = got!(clickup(src, &path, &what, None, |b| {
        b.as_array().is_some_and(|a| a.iter().all(listed_ok))
    }));
    let listing = listing.as_array()?;
    let under: &[Value] = match page {
        None => listing,
        Some(id) => all_of(listing)
            .into_iter()
            .find(|p| field(p, "id") == id)
            .and_then(|p| p["pages"].as_array())
            .map_or(&[][..], Vec::as_slice),
    };
    let shown: Vec<&Value> = match search {
        Some(_) => all_of(under)
            .into_iter()
            .filter(|p| holds(p["name"].as_str().unwrap_or_default(), search))
            .collect(),
        None => under.iter().collect(),
    };
    let children = shown
        .iter()
        .map(|p| {
            let id = field(p, "id");
            let url = format!("{WEB}/{workspace}/v/dc/{doc}/{id}");
            let more = p["pages"].as_array().is_some_and(|a| !a.is_empty());
            let name = p["name"].as_str().unwrap_or_default();
            child("page", workspace, &[doc, id], name, url, more, true)
        })
        .collect();
    Page::whole(children)
}

/// `workspaceNamed`.
fn workspace_named(sites: &[Value], id: &str) -> Result<(), Failure> {
    if sites.iter().any(|s| field(s, "id") == id) {
        return Ok(());
    }
    let message = format!(
        "Workspace {id} is not one of the connected ClickUp Workspaces ({}): reconnect with mesa sources connect clickup and pick it",
        names(sites)
    );
    Err(Failure::new("not_found", message))
}

/// `searchUnder`.
fn search_under(
    src: &Sources,
    sites: &[Value],
    node: Option<&str>,
    search: &str,
    cursor: Option<&str>,
) -> Got<Page> {
    let Some(node) = node else {
        return search_each(src, sites, search, cursor);
    };
    let at = match parse(node).and_then(|at| workspace_named(sites, at.workspace).map(|()| at)) {
        Err(f) => return Some(Err(f)),
        Ok(at) => at,
    };
    let ws = at.workspace;
    let team = format!("/v2/team/{ws}/task");
    let find = Some(search);
    match at.kind {
        "workspace" => tasks(src, ws, &team, "", cursor, find),
        "space" | "folder" | "list" => {
            let scope = match at.kind {
                "space" => "&space_ids%5B%5D=",
                "folder" => "&project_ids%5B%5D=",
                _ => "&list_ids%5B%5D=",
            };
            tasks(
                src,
                ws,
                &team,
                &format!("{scope}{}", at.ids[0]),
                cursor,
                find,
            )
        }
        "docs" => docs(src, ws, cursor, find),
        "doc" | "page" => doc_pages(src, ws, at.ids[0], at.ids.get(1).copied(), find),
        _ => Page::whole(vec![]),
    }
}

/// `searchEach`: from the root, each Workspace in turn, the cursor `<index>.<its cursor>`.
fn search_each(src: &Sources, sites: &[Value], search: &str, cursor: Option<&str>) -> Got<Page> {
    let dot = cursor.and_then(|c| c.find('.'));
    let at = match cursor {
        None => 0.0,
        Some(c) => match page_of(Some(&c[..dot.unwrap_or(c.len())])) {
            Err(f) => return Some(Err(f)),
            Ok(at) => at,
        },
    };
    let Some(site) = (at < sites.len() as f64).then(|| &sites[at as usize]) else {
        return Page::whole(vec![]);
    };
    let inner = cursor
        .zip(dot)
        .map(|(c, d)| &c[d + 1..])
        .filter(|i| !i.is_empty());
    let node = format!("workspace:{}", field(site, "id"));
    let page = got!(search_under(src, sites, Some(&node), search, inner));
    let number = crate::shared::formats::js_json::number_text;
    let next = match page.cursor {
        Some(c) => Some(format!("{}.{c}", number(at))),
        None => (at + 1.0 < sites.len() as f64).then(|| number(at + 1.0)),
    };
    Page::more(page.children, next)
}

/// `clickupTree`.
pub fn tree(
    src: &Sources,
    sites: &[Value],
    node: Option<&str>,
    cursor: Option<&str>,
    search: Option<&str>,
) -> Got<Page> {
    if let Some(search) = search {
        return search_under(src, sites, node, search, cursor);
    }
    let Some(node) = node else {
        let children = sites
            .iter()
            .map(|s| {
                child(
                    "workspace",
                    field(s, "id"),
                    &[],
                    field(s, "name"),
                    field(s, "url").into(),
                    true,
                    false,
                )
            })
            .collect();
        return Page::whole(children);
    };
    let at = match parse(node).and_then(|at| workspace_named(sites, at.workspace).map(|()| at)) {
        Err(f) => return Some(Err(f)),
        Ok(at) => at,
    };
    let ws = at.workspace;
    let id = at.ids.first().copied().unwrap_or_default();
    match at.kind {
        "workspace" => workspace_children(src, ws),
        "space" => space_children(src, ws, id),
        "folder" => {
            let path = format!("/v2/folder/{id}/list?archived=false");
            let what = format!("ClickUp folder {id}'s lists");
            let body = got!(clickup(src, &path, &what, None, |b| list_of(
                b, "lists", named
            )));
            Page::whole(
                body["lists"]
                    .as_array()?
                    .iter()
                    .map(|l| list_child(ws, l))
                    .collect(),
            )
        }
        "list" => tasks(src, ws, &format!("/v2/list/{id}/task"), "", cursor, None),
        "docs" => docs(src, ws, cursor, None),
        "doc" | "page" => doc_pages(src, ws, id, at.ids.get(1).copied(), None),
        _ => Page::whole(vec![]),
    }
}
