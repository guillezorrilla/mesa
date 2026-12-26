//! sources/browse.ts `browseNode` and `descendants`, with service.ts `browse`: a node's children in
//! a source's tree (the Picker), one page of them or every node under it up to DESCENDANTS_CAP,
//! over the source's authorized fetch and the sites its connection reaches. Reads only.

pub mod atlassian;
pub mod clickup;
pub mod github;
pub mod linear;
pub mod notion;

use std::collections::VecDeque;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, usage_error};
use crate::sources::fetch::{Got, Sources, not_connected};
use crate::tickets::jira::got;

/// BROWSE_PAGE_SIZE: how many children one page of a browse asks a source for.
pub const PAGE_SIZE: usize = 25;
/// DESCENDANTS_CAP.
const CAP: usize = 200;

/// `BrowsePage`: one page of a node's children; `cursor` asks for the next.
pub struct Page {
    pub children: Vec<Value>,
    pub cursor: Option<String>,
}

impl Page {
    pub fn whole(children: Vec<Value>) -> Got<Page> {
        Some(Ok(Page {
            children,
            cursor: None,
        }))
    }

    /// A page with a next one only when `cursor` is truthy.
    pub fn more(children: Vec<Value>, cursor: Option<String>) -> Got<Page> {
        let cursor = cursor.filter(|c| !c.is_empty());
        Some(Ok(Page { children, cursor }))
    }
}

/// A `BrowseChild`, its fields in core's order.
pub fn child(
    id: String,
    kind: &str,
    title: &str,
    url: String,
    more: bool,
    importable: bool,
) -> Value {
    json!({"id": id, "kind": kind, "title": title, "url": url, "hasChildren": more, "importable": importable})
}

/// `holds`: whether `title` holds `search`, ignoring case; every title without one.
pub fn holds(title: &str, search: Option<&str>) -> bool {
    search.is_none_or(|s| title.to_lowercase().contains(&s.to_lowercase()))
}

pub fn usage(message: String) -> Failure {
    Failure::new("usage", message)
}

/// A site's field as the connection keeps it.
pub fn field<'a>(site: &'a Value, key: &str) -> &'a str {
    site[key].as_str().unwrap_or_default()
}

/// The connected sites' names, as a not_found names them.
pub fn names(sites: &[Value]) -> String {
    sites
        .iter()
        .map(|s| field(s, "name"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `SOURCES[source].tree`.
fn tree(
    src: &Sources,
    source: &str,
    sites: &[Value],
    node: Option<&str>,
    cursor: Option<&str>,
    search: Option<&str>,
) -> Got<Page> {
    match source {
        "atlassian" => crate::sources::browse::atlassian::tree(src, sites, node, cursor, search),
        "notion" => crate::sources::browse::notion::tree(src, sites, node, cursor, search),
        "clickup" => crate::sources::browse::clickup::tree(src, sites, node, cursor, search),
        "linear" => crate::sources::browse::linear::tree(src, sites, node, cursor, search),
        "github" => crate::sources::browse::github::tree(src, node, cursor, search),
        _ => None,
    }
}

/// `descendants`: every node under `node`, breadth first, each page followed, up to CAP; true
/// when it stopped with more left.
fn descendants(
    src: &Sources,
    source: &str,
    sites: &[Value],
    node: Option<&str>,
) -> Got<(Vec<Value>, bool)> {
    let mut found: Vec<Value> = Vec::new();
    let mut open = VecDeque::from([node.map(str::to_owned)]);
    while let Some(next) = open.pop_front() {
        let mut cursor: Option<String> = None;
        loop {
            let page = got!(tree(
                src,
                source,
                sites,
                next.as_deref(),
                cursor.as_deref(),
                None
            ));
            for c in page.children {
                if found.len() == CAP {
                    return Some(Ok((found, true)));
                }
                if c["hasChildren"] == true {
                    open.push_back(c["id"].as_str().map(str::to_owned));
                }
                found.push(c);
            }
            cursor = page.cursor;
            if cursor.is_none() {
                break;
            }
        }
    }
    Some(Ok((found, false)))
}

/// `mesa sources browse <source> [node]`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let source = call.arg("source");
    let node = call.one("node");
    let flag = |name: &str| call.values.value(name).filter(|v| !v.is_empty());
    let (cursor, search) = (flag("cursor"), flag("search"));
    if let Err(code) = crate::profile::config::loaded(call) {
        return Some(code);
    }
    let src = Sources::of(call)?;
    let sites = match src.sites(source)? {
        Err(f) => return Some(f.answer(json)),
        Ok(None) => return Some(not_connected(source).answer(json)),
        Ok(Some(sites)) => sites,
    };
    let mut data = json!({"node": node});
    if call.values.given("descendants") {
        if cursor.is_some() || search.is_some() {
            let message = "descendants takes no cursor or search: it walks them all";
            return Some(usage_error(json, message));
        }
        let (children, capped) = match descendants(&src, source, &sites, node)? {
            Err(f) => return Some(f.answer(json)),
            Ok(found) => found,
        };
        data["children"] = Value::Array(children);
        if capped {
            data["capped"] = json!(true);
        }
    } else {
        let page = match tree(&src, source, &sites, node, cursor, search)? {
            Err(f) => return Some(f.answer(json)),
            Ok(page) => page,
        };
        data["children"] = Value::Array(page.children);
        if let Some(c) = page.cursor {
            data["cursor"] = json!(c);
        }
    }
    let children = data["children"].as_array().map_or(&[][..], Vec::as_slice);
    let cells: Vec<Vec<&str>> = children
        .iter()
        .map(|c| {
            ["kind", "title", "id", "url"]
                .map(|k| c[k].as_str().unwrap_or_default())
                .to_vec()
        })
        .collect();
    let mut lines = crate::cli::columns::columns(&cells);
    if let Some(c) = data["cursor"].as_str() {
        lines.push(format!("more: --cursor {c}"));
    }
    if data["capped"] == true {
        lines.push(format!("stopped at {CAP}"));
    }
    Some(crate::cli::output::say_data(json, &data, &lines.join("\n")))
}
