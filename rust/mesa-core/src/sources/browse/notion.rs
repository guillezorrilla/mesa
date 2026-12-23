//! sources/notion-tree.ts: Notion's tree, its node ids `<kind>:<id>` (the workspace's id, else
//! Notion's 32 hex). The root lists the connected workspace, the workspace its top pages and
//! databases (from search), a page its child pages and databases (from its blocks), a database (a
//! data source) its rows. A search is Notion's own, by title, whatever the node. Pages import.

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::sources::browse::{PAGE_SIZE, Page, field, names, usage};
use crate::sources::calls::{notion, text_of};
use crate::sources::fetch::{Got, Sources};
use crate::tickets::jira::got;

const WEB: &str = "https://www.notion.so";

/// `notionId`: 32 hex, no dashes, lower case.
fn notion_id(id: &str) -> String {
    id.replace('-', "").to_lowercase()
}

fn child(kind: &str, id: &str, title: &str, url: String) -> Value {
    let title = if title.is_empty() { "Untitled" } else { title };
    crate::sources::browse::child(
        format!("{kind}:{id}"),
        kind,
        title,
        url,
        true,
        kind == "page",
    )
}

fn page(id: &str, title: &str) -> Value {
    child(
        "page",
        &notion_id(id),
        title,
        format!("{WEB}/{}", notion_id(id)),
    )
}

fn database(id: &str, database: &str, title: &str) -> Value {
    child(
        "database",
        &notion_id(id),
        title,
        format!("{WEB}/{}", notion_id(database)),
    )
}

/// `richText`: an array of `{plain_text: string}`, or null, or absent.
fn rich_ok(v: &Value, k: &str) -> bool {
    v.get(k).is_none_or(|t| {
        t.is_null()
            || t.as_array()
                .is_some_and(|a| a.iter().all(|x| x.is_object() && text_of(x, "plain_text")))
    })
}

/// `foundSchema`: a page or a data source, as search and a query answer them.
fn found_ok(f: &Value) -> bool {
    let typed = |v: &Value| v.is_object() && text_of(v, "type");
    f.is_object()
        && text_of(f, "object")
        && text_of(f, "id")
        && f.get("parent").is_none_or(|p| {
            p.is_null() || (typed(p) && p.get("database_id").is_none_or(Value::is_string))
        })
        && f.get("properties")
            .is_none_or(|p| p.as_object().is_some_and(|m| m.values().all(typed)))
        && rich_ok(f, "title")
        && f.get("database_parent")
            .is_none_or(|p| p.is_null() || typed(p))
}

/// `listOf`: results each checked, and `next_cursor` a string, null or absent.
fn list_ok(b: &Value, item: impl Fn(&Value) -> bool) -> bool {
    b.is_object()
        && b["results"].as_array().is_some_and(|a| a.iter().all(item))
        && b.get("next_cursor")
            .is_none_or(|c| c.is_null() || c.is_string())
}

fn next_of(b: &Value) -> Option<String> {
    b["next_cursor"].as_str().map(str::to_owned)
}

/// `Object.values(properties)` in JS's key order: array-index keys first, ascending.
fn values_in_order(m: &serde_json::Map<String, Value>) -> Vec<&Value> {
    let index = |k: &str| {
        (k == "0"
            || (!k.starts_with('0') && !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit())))
        .then(|| k.parse::<u64>().ok().filter(|n| *n < 4_294_967_295))
        .flatten()
    };
    let mut indexed: Vec<(u64, &Value)> =
        m.iter().filter_map(|(k, v)| Some((index(k)?, v))).collect();
    indexed.sort_by_key(|(n, _)| *n);
    let rest = m.iter().filter(|(k, _)| index(k).is_none()).map(|(_, v)| v);
    indexed.into_iter().map(|(_, v)| v).chain(rest).collect()
}

/// `asChild`: a page by its title property, else a data source by its title.
fn as_child(f: &Value) -> Option<Value> {
    if f["object"] == "page" {
        let empty = serde_json::Map::new();
        let props = f["properties"].as_object().unwrap_or(&empty);
        let title = values_in_order(props)
            .into_iter()
            .find(|p| p["type"] == "title")
            .map_or(&Value::Null, |p| &p["title"]);
        return Some(page(
            field(f, "id"),
            &crate::sources::items::notion::plain(title)?,
        ));
    }
    let of = f["parent"]["database_id"]
        .as_str()
        .unwrap_or(field(f, "id"));
    Some(database(
        field(f, "id"),
        of,
        &crate::sources::items::notion::plain(&f["title"])?,
    ))
}

fn paging(cursor: Option<&str>, size: usize) -> Value {
    let mut body = json!({"page_size": size});
    if let Some(c) = cursor {
        body["start_cursor"] = json!(c);
    }
    body
}

/// `search`: one page of POST /search, `query`'s matches or everything shared, newest first.
fn search(src: &Sources, cursor: Option<&str>, query: Option<&str>, size: usize) -> Got<Value> {
    let mut body = match query {
        Some(q) => json!({"query": q}),
        None => json!({"sort": {"timestamp": "last_edited_time", "direction": "descending"}}),
    };
    for (k, v) in paging(cursor, size).as_object()? {
        body[k] = v.clone();
    }
    let body = crate::shared::formats::js_json::compact(&body);
    notion(src, "/search", "Notion search", Some(&body), |b| {
        list_ok(b, found_ok)
    })
}

/// `topLevel`: what search finds whose parent is the workspace, out of 100 at a time.
fn top_level(src: &Sources, cursor: Option<&str>) -> Got<Page> {
    let body = got!(search(src, cursor, None, 100));
    let mut children = Vec::new();
    for f in body["results"].as_array()? {
        let parent = if f["object"] == "page" {
            &f["parent"]
        } else {
            &f["database_parent"]
        };
        if parent["type"] == "workspace" {
            children.push(as_child(f)?);
        }
    }
    Page::more(children, next_of(&body))
}

/// `pageChildren`: a page's child pages and databases, from its top-level blocks; a database not
/// shared with Mesa is left out.
fn page_children(src: &Sources, id: &str, cursor: Option<&str>) -> Got<Page> {
    let mut query = format!("page_size={PAGE_SIZE}");
    if let Some(c) = cursor {
        query.push_str(&format!(
            "&start_cursor={}",
            crate::shared::net::http::form_encode(c)
        ));
    }
    let path = format!("/blocks/{id}/children?{query}");
    let what = format!("Notion page {id}'s blocks");
    let body = got!(notion(src, &path, &what, None, |b| list_ok(b, |x| {
        x.is_object()
            && text_of(x, "id")
            && text_of(x, "type")
            && x.get("child_page")
                .is_none_or(|c| c.is_object() && text_of(c, "title"))
    })));
    let mut children = Vec::new();
    for block in body["results"].as_array()? {
        let bid = field(block, "id");
        if block["type"] == "child_page" {
            children.push(page(
                bid,
                block["child_page"]["title"].as_str().unwrap_or_default(),
            ));
        }
        if block["type"] != "child_database" {
            continue;
        }
        let path = format!("/databases/{}", notion_id(bid));
        let what = format!("Notion database {bid}");
        let db = match notion(src, &path, &what, None, |d| {
            d.is_object()
                && rich_ok(d, "title")
                && d["data_sources"].as_array().is_some_and(|a| {
                    a.iter().all(|s| {
                        s.is_object()
                            && text_of(s, "id")
                            && s.get("name").is_none_or(|n| n.is_null() || n.is_string())
                    })
                })
        })? {
            Err(Failure {
                code: "not_found", ..
            }) => continue,
            Err(f) => return Some(Err(f)),
            Ok(db) => db,
        };
        let title = crate::sources::items::notion::plain(&db["title"])?;
        let sources = db["data_sources"].as_array()?;
        for s in sources {
            let name = if sources.len() == 1 {
                title.clone()
            } else {
                format!("{title}: {}", s["name"].as_str().unwrap_or_default())
            };
            children.push(database(field(s, "id"), bid, &name));
        }
    }
    Page::more(children, next_of(&body))
}

/// `rows`: a data source's pages, as Notion's default view orders them.
fn rows(src: &Sources, id: &str, cursor: Option<&str>) -> Got<Page> {
    let path = format!("/data_sources/{id}/query");
    let what = format!("Notion database {id}'s rows");
    let body = crate::shared::formats::js_json::compact(&paging(cursor, PAGE_SIZE));
    let body = got!(notion(src, &path, &what, Some(&body), |b| list_ok(
        b, found_ok
    )));
    let mut children = Vec::new();
    for f in body["results"].as_array()? {
        if f["object"] == "page" {
            children.push(as_child(f)?);
        }
    }
    Page::more(children, next_of(&body))
}

/// `notionTree`.
pub fn tree(
    src: &Sources,
    sites: &[Value],
    node: Option<&str>,
    cursor: Option<&str>,
    search_for: Option<&str>,
) -> Got<Page> {
    if let Some(q) = search_for {
        let body = got!(search(src, cursor, Some(q), PAGE_SIZE));
        let children = body["results"]
            .as_array()?
            .iter()
            .map(as_child)
            .collect::<Option<Vec<_>>>()?;
        return Page::more(children, next_of(&body));
    }
    let Some(node) = node else {
        let children = sites
            .iter()
            .map(|s| child("workspace", field(s, "id"), field(s, "name"), WEB.into()))
            .collect();
        return Page::whole(children);
    };
    let parts: Vec<&str> = node.split(':').collect();
    let (kind, of) = (parts[0], parts.get(1).copied().unwrap_or(""));
    let hex = of.len() == 32
        && of
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    let fits = if kind == "workspace" {
        !of.is_empty()
    } else {
        hex
    };
    if !["workspace", "page", "database"].contains(&kind) || !fits || parts.len() > 2 {
        let message =
            format!("{node} is not a Notion node: take ids from mesa sources browse notion");
        return Some(Err(usage(message)));
    }
    match kind {
        "workspace" => {
            if !sites.iter().any(|s| field(s, "id") == of) {
                let message = format!(
                    "workspace {of} is not the connected Notion workspace ({})",
                    names(sites)
                );
                return Some(Err(Failure::new("not_found", message)));
            }
            top_level(src, cursor)
        }
        "page" => page_children(src, of, cursor),
        _ => rows(src, of, cursor),
    }
}
