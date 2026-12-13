//! sources/confluence.ts `confluencePage`: a Confluence page as an item, its title, its ancestors'
//! titles (each page's `parentId`, up to DEPTH pages, stopping at a parent that is not a page or
//! that the person cannot see) and its body as Markdown (html_markdown.rs). Reads only.

use serde_json::Value;

use crate::item_links::{Item, ItemRef};
use crate::jira::{got, nullish_of, read_item};
use crate::source_fetch::{Got, Sources};

/// How far up the page tree the ancestors go.
const DEPTH: usize = 10;

/// `revisionSchema`: `version`, when there, a positive safe integer `number`.
fn revision_ok(p: &Value) -> bool {
    p.is_object()
        && p.get("version").is_none_or(|v| {
            v.is_object()
                && v["number"]
                    .as_f64()
                    .is_some_and(|n| n > 0.0 && n.fract() == 0.0 && n <= 9_007_199_254_740_991.0)
        })
}

/// `pageSchema`.
fn page_ok(p: &Value) -> bool {
    revision_ok(p)
        && p["title"].is_string()
        && nullish_of(p, "parentId", Value::is_string)
        && nullish_of(p, "parentType", Value::is_string)
        && nullish_of(p, "body", |b| {
            b.is_object() && nullish_of(b, "view", |v| v.is_object() && v["value"].is_string())
        })
}

fn revision(p: &Value) -> Option<String> {
    let n = p["version"]["number"].as_f64()?;
    Some(crate::js_json::number(n).to_string())
}

/// `confluencePage`: page `r`, none when unchanged since `previous` (its version). `None` when
/// its body holds HTML the converter does not vouch for.
pub fn page(s: &Sources, r: &ItemRef, previous: Option<&str>) -> Got<Option<Item>> {
    let api = crate::atlassian_tree::confluence_api(&serde_json::json!({"id": r.site.as_deref()?}));
    let what = |id: &str| format!("Confluence page {id}");
    if let Some(previous) = previous.filter(|p| !p.is_empty()) {
        let current = got!(read_item(
            s,
            &format!("{api}/pages/{}", r.id),
            &what(&r.id),
            revision_ok
        ));
        if revision(&current).as_deref() == Some(previous) {
            return Some(Ok(None));
        }
    }
    let url = format!("{api}/pages/{}?body-format=view", r.id);
    let page = got!(read_item(s, &url, &what(&r.id), page_ok));
    let mut ancestors: Vec<String> = Vec::new();
    let mut parent = page.clone();
    while ancestors.len() < DEPTH && parent["parentType"] == "page" {
        let Some(id) = parent["parentId"].as_str().filter(|id| !id.is_empty()) else {
            break;
        };
        parent = match read_item(s, &format!("{api}/pages/{id}"), &what(id), page_ok)? {
            Ok(p) => p,
            Err(f) if f.code == "not_found" => break,
            Err(f) => return Some(Err(f)),
        };
        ancestors.insert(0, parent["title"].as_str()?.to_owned());
    }
    let html = page["body"]["view"]["value"].as_str().unwrap_or_default();
    let body = crate::html_markdown::to_markdown(html, &r.url)?;
    let lines = if ancestors.is_empty() {
        String::new()
    } else {
        format!("Ancestors: {}", ancestors.join(" > "))
    };
    let markdown: Vec<String> = [lines, body]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect();
    Some(Ok(Some(Item {
        title: page["title"].as_str()?.to_owned(),
        markdown: markdown.join("\n\n"),
        revision: revision(&page),
    })))
}
