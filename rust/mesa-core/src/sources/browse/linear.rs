//! sources/linear-tree.ts: Linear's tree, its node ids `<kind>:<id>...`:
//! `(root) > workspace > team > All issues | project > issue`, and `workspace > Documents >
//! document`. Every list pages by Linear's cursor, 25 at a time, newest first; a search is
//! Linear's own title filter on the issues (or documents) under the node.

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::sources::browse::{PAGE_SIZE, Page, field, names, usage};
use crate::sources::calls::{linear, nullish, text_of};
use crate::sources::fetch::{Got, Sources};
use crate::tickets::jira::got;

const PAGE_INFO: &str = "pageInfo { hasNextPage endCursor }";

/// KINDS: each kind and how many ids follow it.
const KINDS: [(&str, usize); 7] = [
    ("workspace", 1),
    ("team", 2),
    ("issues", 2),
    ("project", 1),
    ("documents", 1),
    ("issue", 1),
    ("document", 1),
];

fn word(part: &str) -> bool {
    !part.is_empty()
        && part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn child(
    kind: &str,
    ids: &[&str],
    title: &str,
    url: String,
    more: bool,
    importable: bool,
) -> Value {
    let id = std::iter::once(kind)
        .chain(ids.iter().copied())
        .collect::<Vec<_>>()
        .join(":");
    let title = if title.is_empty() { "Untitled" } else { title };
    crate::sources::browse::child(id, kind, title, url, more, importable)
}

/// `canonical`: the canonical URL of the item Linear's own `url` opens, else `url`.
fn canonical(url: &str) -> Option<Result<String, Failure>> {
    let parsed = match crate::shared::net::web_url::parse(url)? {
        Err(()) => return Some(Err(Failure::internal("Invalid URL"))),
        Ok(parsed) => parsed,
    };
    Some(Ok(
        match crate::sources::items::links::linear_link(parsed.path) {
            Some((workspace, kind, slug)) => {
                format!("https://linear.app/{workspace}/{kind}/{slug}")
            }
            None => url.to_owned(),
        },
    ))
}

/// `after`: the variables that ask for the page after `cursor`.
fn after(vars: &mut Value, cursor: Option<&str>) {
    vars["first"] = json!(PAGE_SIZE);
    vars["after"] = json!(cursor);
}

/// `linearPage(node)`'s check.
fn page_ok(p: &Value, node: impl Fn(&Value) -> bool) -> bool {
    let info = &p["pageInfo"];
    p.is_object()
        && p["nodes"]
            .as_array()
            .is_some_and(|a| a.iter().all(|n| n.is_object() && node(n)))
        && info.is_object()
        && info["hasNextPage"].is_boolean()
        && nullish(info, "endCursor")
}

/// `paged`'s cursor: the end cursor when there is a next page.
fn next_of(p: &Value) -> Option<String> {
    (p["pageInfo"]["hasNextPage"] == true)
        .then(|| p["pageInfo"]["endCursor"].as_str().map(str::to_owned))
        .flatten()
}

/// `issues`: one page of the issues `filter` keeps, those whose title holds `search`.
fn issues(
    src: &Sources,
    site: &Value,
    filter: Value,
    cursor: Option<&str>,
    search: Option<&str>,
) -> Got<Page> {
    let mut filter = filter;
    if let Some(s) = search {
        filter["title"] = json!({"containsIgnoreCase": s});
    }
    let mut vars = json!({"filter": filter});
    after(&mut vars, cursor);
    let query = format!(
        "query Issues($filter: IssueFilter, $first: Int, $after: String) {{ issues(filter: $filter, first: $first, after: $after, orderBy: updatedAt) {{ nodes {{ identifier title }} {PAGE_INFO} }} }}"
    );
    let data = got!(linear(src, &query, vars, "Linear issues", |d| {
        d.is_object()
            && page_ok(&d["issues"], |n| {
                text_of(n, "identifier") && text_of(n, "title")
            })
    }));
    let page = &data["issues"];
    let children = page["nodes"]
        .as_array()?
        .iter()
        .map(|i| {
            let key = field(i, "identifier");
            let title = format!("{key}: {}", field(i, "title"));
            child(
                "issue",
                &[key],
                &title,
                format!("{}/issue/{key}", field(site, "url")),
                false,
                true,
            )
        })
        .collect();
    Page::more(children, next_of(page))
}

/// `workspaceChildren`: the teams, then on the first page Documents.
fn workspace_children(src: &Sources, site: &Value, cursor: Option<&str>) -> Got<Page> {
    let mut vars = json!({});
    after(&mut vars, cursor);
    let query = format!(
        "query Teams($first: Int, $after: String) {{ teams(first: $first, after: $after) {{ nodes {{ id name key }} {PAGE_INFO} }} }}"
    );
    let data = got!(linear(src, &query, vars, "Linear teams", |d| {
        d.is_object()
            && page_ok(&d["teams"], |n| {
                text_of(n, "id") && text_of(n, "name") && text_of(n, "key")
            })
    }));
    let page = &data["teams"];
    let mut children: Vec<Value> = page["nodes"]
        .as_array()?
        .iter()
        .map(|t| {
            let url = format!("{}/team/{}", field(site, "url"), field(t, "key"));
            child(
                "team",
                &[field(t, "id"), field(t, "key")],
                field(t, "name"),
                url,
                true,
                false,
            )
        })
        .collect();
    if cursor.is_none() {
        let url = field(site, "url").to_owned();
        children.push(child(
            "documents",
            &[field(site, "id")],
            "Documents",
            url,
            true,
            false,
        ));
    }
    Page::more(children, next_of(page))
}

/// `teamChildren`: All issues on the first page, then the team's projects.
fn team_children(
    src: &Sources,
    site: &Value,
    team: &str,
    key: &str,
    cursor: Option<&str>,
) -> Got<Page> {
    let mut vars = json!({"team": team});
    after(&mut vars, cursor);
    let query = format!(
        "query TeamProjects($team: String!, $first: Int, $after: String) {{ team(id: $team) {{ projects(first: $first, after: $after, orderBy: updatedAt) {{ nodes {{ id name url }} {PAGE_INFO} }} }} }}"
    );
    let what = format!("Linear team {key}'s projects");
    let data = got!(linear(src, &query, vars, &what, |d| {
        d.is_object()
            && d["team"].is_object()
            && page_ok(&d["team"]["projects"], |n| {
                text_of(n, "id") && text_of(n, "name") && text_of(n, "url")
            })
    }));
    let page = &data["team"]["projects"];
    let mut children = Vec::new();
    if cursor.is_none() {
        let url = format!("{}/team/{key}/all", field(site, "url"));
        children.push(child(
            "issues",
            &[team, key],
            "All issues",
            url,
            true,
            false,
        ));
    }
    for p in page["nodes"].as_array()? {
        let url = got!(canonical(field(p, "url")));
        children.push(child(
            "project",
            &[field(p, "id")],
            field(p, "name"),
            url,
            true,
            true,
        ));
    }
    Page::more(children, next_of(page))
}

/// `documents`: one page of the workspace's documents, those whose title holds `search`.
fn documents(src: &Sources, cursor: Option<&str>, search: Option<&str>) -> Got<Page> {
    let filter = search.map_or(json!({}), |s| json!({"title": {"containsIgnoreCase": s}}));
    let mut vars = json!({"filter": filter});
    after(&mut vars, cursor);
    let query = format!(
        "query Documents($filter: DocumentFilter, $first: Int, $after: String) {{ documents(filter: $filter, first: $first, after: $after, orderBy: updatedAt) {{ nodes {{ id title url }} {PAGE_INFO} }} }}"
    );
    let data = got!(linear(src, &query, vars, "Linear documents", |d| {
        d.is_object()
            && page_ok(&d["documents"], |n| {
                text_of(n, "id") && text_of(n, "title") && text_of(n, "url")
            })
    }));
    let page = &data["documents"];
    let mut children = Vec::new();
    for doc in page["nodes"].as_array()? {
        let url = got!(canonical(field(doc, "url")));
        children.push(child(
            "document",
            &[field(doc, "id")],
            field(doc, "title"),
            url,
            false,
            true,
        ));
    }
    Page::more(children, next_of(page))
}

/// `workspaceNamed`.
fn workspace_named<'a>(sites: &'a [Value], id: &str) -> Result<&'a Value, Failure> {
    sites.iter().find(|s| field(s, "id") == id).ok_or_else(|| {
        let message = format!(
            "Workspace {id} is not the connected Linear workspace ({}): reconnect with mesa sources connect linear and pick it",
            names(sites)
        );
        Failure::new("not_found", message)
    })
}

/// `linearTree`.
pub fn tree(
    src: &Sources,
    sites: &[Value],
    node: Option<&str>,
    cursor: Option<&str>,
    search: Option<&str>,
) -> Got<Page> {
    let Some(first) = sites.first() else {
        return Page::whole(vec![]);
    };
    let Some(node) = node else {
        if search.is_some() {
            return issues(src, first, json!({}), cursor, search);
        }
        let children = sites
            .iter()
            .map(|s| {
                child(
                    "workspace",
                    &[field(s, "id")],
                    field(s, "name"),
                    field(s, "url").into(),
                    true,
                    false,
                )
            })
            .collect();
        return Page::whole(children);
    };
    let parts: Vec<&str> = node.split(':').collect();
    let (kind, ids) = (parts[0], &parts[1..]);
    if !KINDS.iter().any(|(k, n)| *k == kind && *n == ids.len()) || !ids.iter().all(|p| word(p)) {
        let message =
            format!("{node} is not a Linear node: take ids from mesa sources browse linear");
        return Some(Err(usage(message)));
    }
    let id = ids[0];
    let team = json!({"team": {"id": {"eq": id}}});
    match kind {
        "workspace" => {
            let site = match workspace_named(sites, id) {
                Err(f) => return Some(Err(f)),
                Ok(site) => site,
            };
            if search.is_some() {
                issues(src, site, json!({}), cursor, search)
            } else {
                workspace_children(src, site, cursor)
            }
        }
        "team" if search.is_some() => issues(src, first, team, cursor, search),
        "team" => team_children(src, first, id, ids[1], cursor),
        "issues" => issues(src, first, team, cursor, search),
        "project" => issues(
            src,
            first,
            json!({"project": {"id": {"eq": id}}}),
            cursor,
            search,
        ),
        "documents" => match workspace_named(sites, id) {
            Err(f) => Some(Err(f)),
            Ok(_) => documents(src, cursor, search),
        },
        _ => Page::whole(vec![]),
    }
}
