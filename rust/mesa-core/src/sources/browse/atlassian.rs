//! sources/atlassian-tree.ts with atlassian-nodes.ts, confluence-tree.ts and jira-tree.ts:
//! Atlassian's tree. The root lists the connected sites, a site its Confluence and Jira, and below
//! them spaces and pages (a page of 25 by `_links.next`'s cursor), projects (by startAt) and
//! issues (by nextPageToken). A search is CQL on page titles, JQL on issue text, or both on every
//! site under the node, its cursor base64url JSON of each search's own.

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::shared::net::http::encode_uri_component as enc;
use crate::sources::browse::{PAGE_SIZE, Page, field, names, usage};
use crate::sources::fetch::{Got, Sources};
use crate::tickets::jira::{API, got, read_json};

/// An `AtlassianNode`: `<kind>:<cloud id>`, then a space's or page's id and key, or a project's or
/// issue's key.
struct Node {
    kind: &'static str,
    site: String,
    id: Option<String>,
    key: Option<String>,
}

const KINDS: [&str; 7] = [
    "site",
    "confluence",
    "jira",
    "space",
    "page",
    "project",
    "issue",
];

fn node(kind: &str, site: &str, id: Option<&str>, key: Option<&str>) -> Node {
    Node {
        kind: KINDS
            .iter()
            .find(|k| **k == kind)
            .copied()
            .unwrap_or("site"),
        site: site.to_owned(),
        id: id.map(str::to_owned),
        key: key.map(str::to_owned),
    }
}

/// `nodeId`.
fn node_id(n: &Node) -> String {
    match (&n.id, &n.key) {
        (Some(id), Some(key)) => format!("{}:{}:{id}:{key}", n.kind, n.site),
        (None, Some(key)) => format!("{}:{}:{key}", n.kind, n.site),
        _ => format!("{}:{}", n.kind, n.site),
    }
}

/// `parseNode`: usage for any id nodeId does not make.
fn parse(id: &str) -> Result<Node, Failure> {
    let parts: Vec<&str> = id.split(':').collect();
    let (kind, site) = (parts[0], parts.get(1).copied().unwrap_or(""));
    let rest = parts.get(2..).unwrap_or(&[]);
    let bad = || {
        usage(format!(
            "{id} is not an Atlassian node: take ids from mesa sources browse atlassian"
        ))
    };
    if site.is_empty() {
        return Err(bad());
    }
    match kind {
        "site" | "confluence" | "jira" if rest.is_empty() => Ok(node(kind, site, None, None)),
        "space" | "page" => {
            let of = rest.first().copied().unwrap_or("");
            let key = rest.get(1..).unwrap_or(&[]).join(":");
            let digits = !of.is_empty() && of.bytes().all(|b| b.is_ascii_digit());
            if digits && !key.is_empty() {
                Ok(node(kind, site, Some(of), Some(&key)))
            } else {
                Err(bad())
            }
        }
        "project" | "issue" if !rest.join(":").is_empty() => {
            Ok(node(kind, site, None, Some(&rest.join(":"))))
        }
        _ => Err(bad()),
    }
}

/// `childOf`: pages and issues import, the rest only contain them.
fn child_of(n: &Node, title: &str, url: String, more: bool) -> Value {
    let importable = n.kind == "page" || n.kind == "issue";
    crate::sources::browse::child(node_id(n), n.kind, title, url, more, importable)
}

/// `siteNamed`.
fn site_named<'a>(sites: &'a [Value], id: &str) -> Result<&'a Value, Failure> {
    sites.iter().find(|s| field(s, "id") == id).ok_or_else(|| {
        let message = format!(
            "site {id} is not one of the connected Atlassian sites ({})",
            names(sites)
        );
        Failure::new("not_found", message)
    })
}

/// `siteOrigin`: the site's address without trailing slashes.
fn origin(site: &Value) -> &str {
    field(site, "url").trim_end_matches('/')
}

/// `quoted`: a JQL or CQL string literal.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// A site's two products, Confluence and Jira.
fn products(site: &Value) -> Vec<Value> {
    let id = field(site, "id");
    vec![
        child_of(
            &node("confluence", id, None, None),
            "Confluence",
            format!("{}/wiki", origin(site)),
            true,
        ),
        child_of(
            &node("jira", id, None, None),
            "Jira",
            format!("{}/jira", origin(site)),
            true,
        ),
    ]
}

/// `atlassianTree`.
pub fn tree(
    src: &Sources,
    sites: &[Value],
    at: Option<&str>,
    cursor: Option<&str>,
    search: Option<&str>,
) -> Got<Page> {
    if let Some(search) = search {
        return search_under(src, sites, at, search, cursor);
    }
    let Some(at) = at else {
        let children = sites
            .iter()
            .map(|s| {
                let n = node("site", field(s, "id"), None, None);
                child_of(&n, field(s, "name"), field(s, "url").to_owned(), true)
            })
            .collect();
        return Page::whole(children);
    };
    let at = match parse(at) {
        Err(f) => return Some(Err(f)),
        Ok(at) => at,
    };
    let site = match site_named(sites, &at.site) {
        Err(f) => return Some(Err(f)),
        Ok(site) => site,
    };
    let key = at.key.as_deref().unwrap_or_default();
    match at.kind {
        "site" => Page::whole(products(site)),
        "confluence" => spaces(src, site, cursor),
        "space" | "page" => pages(src, site, &at, cursor),
        "jira" => projects(src, site, cursor),
        "project" => issues(
            src,
            site,
            &format!("project = {} ORDER BY updated DESC", quoted(key)),
            cursor,
        ),
        _ => Page::whole(vec![]),
    }
}

/// `searchUnder`.
fn search_under(
    src: &Sources,
    sites: &[Value],
    at: Option<&str>,
    search: &str,
    cursor: Option<&str>,
) -> Got<Page> {
    let each = |under: &[&Value]| {
        let nodes: Vec<String> = under
            .iter()
            .flat_map(|s| products(s))
            .map(|p| p["id"].as_str().unwrap_or_default().to_owned())
            .collect();
        search_each(src, sites, &nodes, search, cursor)
    };
    let Some(at) = at else {
        return each(&sites.iter().collect::<Vec<_>>());
    };
    let at = match parse(at) {
        Err(f) => return Some(Err(f)),
        Ok(at) => at,
    };
    let site = match site_named(sites, &at.site) {
        Err(f) => return Some(Err(f)),
        Ok(site) => site,
    };
    let title = format!("type = page and title ~ {}", quoted(search));
    let text = format!("text ~ {} ORDER BY updated DESC", quoted(search));
    let key = at.key.as_deref().unwrap_or_default();
    match at.kind {
        "site" => each(&[site]),
        "confluence" => search_pages(src, site, &title, cursor),
        "space" => search_pages(
            src,
            site,
            &format!("space = {} and {title}", quoted(key)),
            cursor,
        ),
        "page" => {
            let id = at.id.as_deref().unwrap_or_default();
            search_pages(src, site, &format!("ancestor = {id} and {title}"), cursor)
        }
        "jira" => issues(src, site, &text, cursor),
        "project" => issues(
            src,
            site,
            &format!("project = {} AND {text}", quoted(key)),
            cursor,
        ),
        _ => Page::whole(vec![]),
    }
}

/// `searchEach`: one search under each of `nodes`, one after another; the cursor holds each one's
/// own, for those with more to come.
fn search_each(
    src: &Sources,
    sites: &[Value],
    nodes: &[String],
    search: &str,
    cursor: Option<&str>,
) -> Got<Page> {
    let pending = match cursor {
        Some(c) => match read_cursor(c)? {
            Err(f) => return Some(Err(f)),
            Ok(pairs) => pairs,
        },
        None => nodes.iter().map(|n| (n.clone(), String::new())).collect(),
    };
    let mut children = Vec::new();
    let mut more = Vec::new();
    for (n, at) in pending {
        let next = (!at.is_empty()).then_some(at.as_str());
        let page = got!(search_under(src, sites, Some(&n), search, next));
        children.extend(page.children);
        if let Some(c) = page.cursor {
            more.push(json!([n, c]));
        }
    }
    let cursor = (!more.is_empty()).then(|| {
        crate::shared::formats::base64url::encode(
            crate::shared::formats::js_json::compact(&Value::Array(more)).as_bytes(),
        )
    });
    Page::more(children, cursor)
}

/// `readCursor`: `[node, cursor]` pairs; usage for any other text. A cursor outside base64url's
/// own alphabet, which Buffer reads its lenient way, is the original's.
fn read_cursor(cursor: &str) -> Option<Result<Vec<(String, String)>, Failure>> {
    let bad = || {
        Some(Err(usage(format!(
            "{cursor} is not a cursor of this search"
        ))))
    };
    let bytes = crate::shared::formats::base64url::decode(cursor)?;
    let Some(value) = crate::shared::formats::js_json::parse(&String::from_utf8_lossy(&bytes))?
    else {
        return bad();
    };
    let Some(pairs) = value.as_array() else {
        return bad();
    };
    let mut out = Vec::new();
    for p in pairs {
        match p.as_array().map(Vec::as_slice) {
            Some([Value::String(n), Value::String(c)]) => out.push((n.clone(), c.clone())),
            _ => return bad(),
        }
    }
    Some(Ok(out))
}

/// `_links`: absent, or an object whose `next` is absent or a string.
fn links_ok(b: &Value) -> bool {
    b.get("_links")
        .is_none_or(|l| l.is_object() && l.get("next").is_none_or(Value::is_string))
}

fn opt_str(v: &Value, k: &str) -> bool {
    v.get(k).is_none_or(Value::is_string)
}
fn is_str(v: &Value, k: &str) -> bool {
    v.get(k).is_some_and(Value::is_string)
}

/// `new URL(next, 'https://next.invalid').searchParams.get('cursor')`, for a path or an https link
/// of plain ASCII; any other is the original's.
fn next_cursor(next: &str) -> Option<Option<String>> {
    if next
        .bytes()
        .any(|b| !(b'!'..=b'~').contains(&b) || b == b'\\')
    {
        return None;
    }
    let path = next.starts_with('/') && !next.starts_with("//");
    if !path && !matches!(crate::shared::net::web_url::parse(next), Some(Ok(_))) {
        return None;
    }
    let query = next
        .split('#')
        .next()?
        .split_once('?')
        .map_or("", |(_, q)| q);
    Some(crate::shared::net::http::form_param(query, "cursor").filter(|c| !c.is_empty()))
}

/// `listed`: one page of a Confluence list at `url`, its results and the next page's cursor.
fn listed(
    src: &Sources,
    url: &str,
    cursor: Option<&str>,
    what: &str,
    item: impl Fn(&Value) -> bool,
) -> Got<(Vec<Value>, Option<String>)> {
    let after = cursor.map_or(String::new(), |c| format!("&cursor={}", enc(c)));
    let join = if url.contains('?') { '&' } else { '?' };
    let response = got!(src.get("atlassian", &format!("{url}{join}limit={PAGE_SIZE}{after}")));
    let body = got!(Some(read_json(response, what, |b| {
        b.is_object()
            && links_ok(b)
            && b["results"]
                .as_array()
                .is_some_and(|a| a.iter().all(|x| x.is_object() && item(x)))
    })));
    let next = match body["_links"]["next"].as_str().filter(|n| !n.is_empty()) {
        None => None,
        Some(n) => next_cursor(n)?,
    };
    Some(Ok((body["results"].as_array()?.clone(), next)))
}

/// `confluenceApi`.
pub fn confluence_api(site: &Value) -> String {
    format!("{API}/ex/confluence/{}/wiki/api/v2", field(site, "id"))
}

/// `page`: a Confluence page as a child.
fn page(site: &Value, key: &str, id: &str, title: &str) -> Value {
    let url = format!("{}/wiki/spaces/{key}/pages/{id}", origin(site));
    child_of(
        &node("page", field(site, "id"), Some(id), Some(key)),
        title,
        url,
        true,
    )
}

/// `spaces`: the site's spaces.
fn spaces(src: &Sources, site: &Value, cursor: Option<&str>) -> Got<Page> {
    let url = format!("{}/spaces", confluence_api(site));
    let (results, next) = got!(listed(src, &url, cursor, "Confluence spaces", |x| {
        is_str(x, "id") && is_str(x, "key") && is_str(x, "name")
    }));
    let children = results
        .iter()
        .map(|r| {
            let key = field(r, "key");
            let n = node("space", field(site, "id"), Some(field(r, "id")), Some(key));
            let url = format!("{}/wiki/spaces/{key}", origin(site));
            child_of(&n, field(r, "name"), url, true)
        })
        .collect();
    Page::more(children, next)
}

/// `pages`: a space's top pages, or a page's children; pages only.
fn pages(src: &Sources, site: &Value, under: &Node, cursor: Option<&str>) -> Got<Page> {
    let id = under.id.as_deref().unwrap_or_default();
    let api = confluence_api(site);
    let url = if under.kind == "space" {
        format!("{api}/spaces/{id}/pages?depth=root")
    } else {
        format!("{api}/pages/{id}/direct-children")
    };
    let what = format!("Confluence {} {id}'s pages", under.kind);
    let (results, next) = got!(listed(src, &url, cursor, &what, |x| {
        is_str(x, "id") && opt_str(x, "title") && opt_str(x, "type")
    }));
    let key = under.key.as_deref().unwrap_or_default();
    let children = results
        .iter()
        .filter(|r| r["type"].as_str().unwrap_or("page") == "page")
        .map(|r| {
            page(
                site,
                key,
                field(r, "id"),
                r["title"].as_str().unwrap_or(field(r, "id")),
            )
        })
        .collect();
    Page::more(children, next)
}

/// `PAGE_PATH`: a page's space key and id in a search result's URL.
fn page_path(url: &str) -> Option<(&str, &str)> {
    url.match_indices("/spaces/").find_map(|(at, _)| {
        let rest = &url[at + 8..];
        let end = rest.find('/')?;
        let key = &rest[..end];
        let after = rest[end..].strip_prefix("/pages/")?;
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        (!key.is_empty() && digits > 0).then(|| (key, &after[..digits]))
    })
}

/// `searchPages`: the pages a CQL query finds on the site.
fn search_pages(src: &Sources, site: &Value, cql: &str, cursor: Option<&str>) -> Got<Page> {
    let url = format!(
        "{API}/ex/confluence/{}/wiki/rest/api/search?cql={}",
        field(site, "id"),
        enc(cql)
    );
    let (results, next) = got!(listed(src, &url, cursor, "Confluence search", |x| {
        opt_str(x, "title")
            && opt_str(x, "url")
            && x.get("content").is_none_or(|c| {
                c.is_object() && is_str(c, "id") && is_str(c, "type") && is_str(c, "title")
            })
    }));
    let children = results
        .iter()
        .filter_map(|r| {
            let (key, id) = page_path(r["url"].as_str().unwrap_or_default())?;
            (r["content"]["type"] == "page")
                .then(|| page(site, key, id, field(&r["content"], "title")))
        })
        .collect();
    Page::more(children, next)
}

fn jira_api(site: &Value) -> String {
    format!("{API}/ex/jira/{}/rest/api/3", field(site, "id"))
}

/// jira-tree.ts `projects`: the site's projects, the cursor the next startAt.
fn projects(src: &Sources, site: &Value, cursor: Option<&str>) -> Got<Page> {
    if let Some(c) = cursor
        && !c.bytes().all(|b| b.is_ascii_digit())
    {
        return Some(Err(usage(format!(
            "{c} is not a cursor of Jira's projects"
        ))));
    }
    let start = cursor.map_or(0.0, crate::shared::formats::js_json::number_of);
    let url = format!(
        "{}/project/search?startAt={}&maxResults={PAGE_SIZE}",
        jira_api(site),
        crate::shared::formats::js_json::number_text(start)
    );
    let response = got!(src.get("atlassian", &url));
    let body = got!(Some(read_json(response, "Jira projects", |b| {
        b.is_object()
            && b["values"].as_array().is_some_and(|a| {
                a.iter()
                    .all(|x| x.is_object() && is_str(x, "key") && is_str(x, "name"))
            })
            && b["startAt"].is_number()
            && b.get("isLast").is_none_or(Value::is_boolean)
    })));
    let values = body["values"].as_array()?;
    let children = values
        .iter()
        .map(|p| {
            let key = field(p, "key");
            let url = format!("{}/browse/{key}", origin(site));
            child_of(
                &node("project", field(site, "id"), None, Some(key)),
                field(p, "name"),
                url,
                true,
            )
        })
        .collect();
    let next = body["startAt"].as_f64()? + values.len() as f64;
    let last = body["isLast"] == true || values.is_empty();
    Page::more(
        children,
        (!last).then(|| crate::shared::formats::js_json::number_text(next)),
    )
}

/// jira-tree.ts `issues`: the issues a JQL query finds; each a leaf.
fn issues(src: &Sources, site: &Value, jql: &str, cursor: Option<&str>) -> Got<Page> {
    let token = cursor.map_or(String::new(), |c| format!("&nextPageToken={}", enc(c)));
    let url = format!(
        "{}/search/jql?jql={}&fields=summary&maxResults={PAGE_SIZE}{token}",
        jira_api(site),
        enc(jql)
    );
    let response = got!(src.get("atlassian", &url));
    let body = got!(Some(read_json(response, "Jira search", |b| {
        b.is_object()
            && b["issues"].as_array().is_some_and(|a| {
                a.iter().all(|x| {
                    x.is_object()
                        && is_str(x, "key")
                        && x["fields"].is_object()
                        && is_str(&x["fields"], "summary")
                })
            })
            && b.get("nextPageToken")
                .is_none_or(|t| t.is_null() || t.is_string())
            && b.get("isLast").is_none_or(Value::is_boolean)
    })));
    let children = body["issues"]
        .as_array()?
        .iter()
        .map(|i| {
            let key = field(i, "key");
            let title = format!("{key}: {}", field(&i["fields"], "summary"));
            let url = format!("{}/browse/{key}", origin(site));
            child_of(
                &node("issue", field(site, "id"), None, Some(key)),
                &title,
                url,
                false,
            )
        })
        .collect();
    let next = (body["isLast"] != true)
        .then(|| body["nextPageToken"].as_str().map(str::to_owned))
        .flatten();
    Page::more(children, next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nodes_and_paths_read_as_core_reads_them() {
        assert_eq!(node_id(&parse("page:c1:42:A:B").unwrap()), "page:c1:42:A:B");
        assert_eq!(node_id(&parse("issue:c1:K-1").unwrap()), "issue:c1:K-1");
        for bad in [
            "",
            "site",
            "site:",
            "site:c1:x",
            "space:c1:x:K",
            "space:c1:1",
            "project:c1",
            "nope:c1",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        assert_eq!(
            page_path("/x/spaces/A/x/spaces/K/pages/12/T"),
            Some(("K", "12"))
        );
        assert_eq!(page_path("/spaces/K/pages/x"), None);
        assert_eq!(quoted("a\"b\\c"), "\"a\\\"b\\\\c\"");
    }
}
