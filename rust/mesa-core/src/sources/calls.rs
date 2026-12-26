//! Each source's API call (sources/notion.ts, github.ts, linear.ts, clickup.ts): its headers, its
//! answer for a missing item, and its error words.

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::sources::fetch::{Got, Request, Sources, scope};
use crate::tickets::jira::{got, read_json};

pub const GITHUB_API: &str = "https://api.github.com";
pub const LINEAR_API: &str = "https://api.linear.app/graphql";
pub const CLICKUP_API: &str = "https://api.clickup.com/api";
pub const NOTION_API: &str = "https://api.notion.com/v1";
const NOTION_VERSION: &str = "2026-03-11";

pub fn text_of(v: &Value, k: &str) -> bool {
    v.get(k).is_some_and(Value::is_string)
}
/// zod's `.nullish()` string.
pub fn nullish(v: &Value, k: &str) -> bool {
    v.get(k).is_none_or(|x| x.is_null() || x.is_string())
}
pub(super) fn filled<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v[k].as_str().filter(|s| !s.is_empty())
}

/// `notionCall`: a GET, or a POST of `body`.
pub fn notion(
    s: &Sources,
    path: &str,
    what: &str,
    body: Option<&str>,
    shape: impl Fn(&Value) -> bool,
) -> Got<Value> {
    let url = format!("{NOTION_API}{path}");
    let mut headers = vec![("notion-version", NOTION_VERSION)];
    if body.is_some() {
        headers.push(("content-type", "application/json"));
    }
    let method = if body.is_some() { "POST" } else { "GET" };
    let response = got!(s.request(
        "notion",
        &Request {
            method,
            url: &url,
            headers: &headers,
            body
        }
    ));
    if response.status == 404 {
        let message = format!(
            "{what} is missing, or not shared with Mesa: share it with Mesa in Notion's Connections menu"
        );
        return Some(Err(Failure::new("not_found", message)));
    }
    Some(read_json(response, what, shape))
}

/// `githubCall`: a GET, or a POST of `body`.
pub fn github(
    s: &Sources,
    path: &str,
    what: &str,
    body: Option<&str>,
    shape: impl Fn(&Value) -> bool,
) -> Got<Value> {
    let method = if body.is_some() { "POST" } else { "GET" };
    github_sent(s, method, path, what, body, shape)
}

/// A PATCH of `body`, answered as `github` answers.
pub fn github_patch(
    s: &Sources,
    path: &str,
    what: &str,
    body: &str,
    shape: impl Fn(&Value) -> bool,
) -> Got<Value> {
    github_sent(s, "PATCH", path, what, Some(body), shape)
}

fn github_sent(
    s: &Sources,
    method: &str,
    path: &str,
    what: &str,
    body: Option<&str>,
    shape: impl Fn(&Value) -> bool,
) -> Got<Value> {
    let response = got!(github_answer(s, method, path, what, body));
    Some(read_json(response, what, shape))
}

/// The list at `path`, and the number of its last page, or of the one after when GitHub does not
/// count them; none on the last.
pub fn github_listed(s: &Sources, path: &str, what: &str) -> Got<(Value, Option<u64>)> {
    let response = got!(github_answer(s, "GET", path, what, None));
    let links = response.header("link").unwrap_or_default();
    let further = page_in(&links, "last").or_else(|| page_in(&links, "next"));
    let body = got!(Some(read_json(response, what, Value::is_array)));
    Some(Ok((body, further)))
}

/// The `page` of the `rel` address in a Link header.
fn page_in(links: &str, rel: &str) -> Option<u64> {
    let named = format!("rel=\"{rel}\"");
    let link = links.split(',').find(|link| link.contains(&named))?;
    let url = link.split_once('<')?.1.split_once('>')?.0;
    let mut query = url.split_once('?')?.1.split('&');
    query
        .find_map(|part| part.strip_prefix("page="))?
        .parse()
        .ok()
}

/// GitHub's answer, one that is missing said so.
fn github_answer(
    s: &Sources,
    method: &str,
    path: &str,
    what: &str,
    body: Option<&str>,
) -> Got<crate::shared::net::http::Response> {
    let url = format!("{GITHUB_API}{path}");
    let mut headers = vec![
        ("accept", "application/vnd.github+json"),
        ("x-github-api-version", "2022-11-28"),
        ("user-agent", "Mesa"),
    ];
    if body.is_some() {
        headers.push(("content-type", "application/json"));
    }
    let response = got!(s.request(
        "github",
        &Request {
            method,
            url: &url,
            headers: &headers,
            body
        }
    ));
    if response.status == 404 {
        let message = format!(
            "{what} is missing, or in a repo Mesa cannot read: give Mesa access to it on GitHub"
        );
        return Some(Err(Failure::new("not_found", message)));
    }
    Some(Ok(response))
}

/// `clickupCall`: a GET, or a PUT of `put`.
pub fn clickup(
    s: &Sources,
    path: &str,
    what: &str,
    put: Option<&str>,
    shape: impl Fn(&Value) -> bool,
) -> Got<Value> {
    let method = if put.is_some() { "PUT" } else { "GET" };
    clickup_sent(s, method, path, what, put, shape)
}

/// A POST of `body`, answered as `clickup` answers.
pub fn clickup_post(s: &Sources, path: &str, what: &str, body: &str) -> Got<Value> {
    clickup_sent(s, "POST", path, what, Some(body), Value::is_object)
}

fn clickup_sent(
    s: &Sources,
    method: &str,
    path: &str,
    what: &str,
    body: Option<&str>,
    shape: impl Fn(&Value) -> bool,
) -> Got<Value> {
    let url = format!("{CLICKUP_API}{path}");
    let response = got!(s.fetch("clickup", method, &url, body));
    if response.status == 404 || response.status == 401 {
        let message = format!(
            "{what} is missing, or in a Workspace Mesa was not given: reconnect ClickUp and pick that Workspace"
        );
        return Some(Err(Failure::new("not_found", message)));
    }
    Some(read_json(response, what, shape))
}

/// Linear's `missingScope`.
fn missing_scope(message: &str, code: Option<&str>) -> bool {
    let lower = message.to_lowercase();
    let word = |w: &str| {
        lower.match_indices(w).any(|(i, _)| {
            let b = lower.as_bytes();
            let edge =
                |c: Option<&u8>| c.is_none_or(|c| !(c.is_ascii_alphanumeric() || *c == b'_'));
            edge(i.checked_sub(1).and_then(|j| b.get(j))) && edge(b.get(i + w.len()))
        })
    };
    let scope_then_required = lower.match_indices("scope").any(|(i, _)| {
        let b = lower.as_bytes();
        let edge = |c: Option<&u8>| c.is_none_or(|c| !(c.is_ascii_alphanumeric() || *c == b'_'));
        edge(i.checked_sub(1).and_then(|j| b.get(j)))
            && edge(b.get(i + 5))
            && lower[i + 5..].match_indices("required").any(|(k, _)| {
                let at = i + 5 + k;
                edge(b.get(at - 1)) && edge(b.get(at + 8))
            })
    });
    word("invalid scope")
        || scope_then_required
        || (code == Some("FORBIDDEN") && (word("scope") || word("scopes")))
}

/// `linearCall`: one GraphQL query, its `data` checked by `shape`.
pub fn linear(
    s: &Sources,
    query: &str,
    variables: Value,
    what: &str,
    shape: impl Fn(&Value) -> bool,
) -> Got<Value> {
    let body =
        crate::shared::formats::js_json::compact(&json!({"query": query, "variables": variables}));
    let response = got!(s.fetch("linear", "POST", LINEAR_API, Some(&body)));
    let parsed = response.json().flatten();
    let error_ok = |e: &Value| {
        e.is_object()
            && text_of(e, "message")
            && e.get("extensions")
                .is_none_or(|x| x.is_null() || (x.is_object() && nullish(x, "code")))
    };
    let well = parsed.as_ref().filter(|b| {
        // zod's `data: z.unknown()` wants the key there, even as null.
        b.get("data").is_some()
            && b.get("errors")
                .is_none_or(|e| e.is_null() || e.as_array().is_some_and(|a| a.iter().all(error_ok)))
    });
    let errors: Vec<(String, Option<String>)> = well
        .and_then(|b| b["errors"].as_array())
        .map(|a| {
            a.iter()
                .map(|e| {
                    (
                        e["message"].as_str().unwrap_or_default().to_owned(),
                        e["extensions"]["code"].as_str().map(str::to_owned),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    if errors.iter().any(|(m, _)| {
        m.get(..16)
            .is_some_and(|p| p.eq_ignore_ascii_case("entity not found"))
            && m[16..]
                .chars()
                .next()
                .is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
    }) {
        let message = format!(
            "{what} is missing, or not in the connected Linear workspace: reconnect Linear and pick its workspace"
        );
        return Some(Err(Failure::new("not_found", message)));
    }
    if errors.iter().any(|(m, c)| missing_scope(m, c.as_deref())) {
        return Some(Err(scope("linear")));
    }
    if errors
        .iter()
        .any(|(_, c)| c.as_deref() == Some("RATELIMITED"))
    {
        return Some(Err(Failure::internal(
            "Linear is rate limiting Mesa: try again in a minute",
        )));
    }
    let why = errors
        .first()
        .map(|(m, _)| m.clone())
        .or_else(|| (!response.ok()).then(|| format!("HTTP {}", response.status)));
    if let Some(why) = why {
        return Some(Err(Failure::internal(format!("{what} answered {why}"))));
    }
    // Non-ASCII in a message is fine; anything zod would coerce is not here.
    match well.map(|b| &b["data"]) {
        Some(data) if shape(data) => Some(Ok(data.clone())),
        _ => Some(Err(Failure::internal(format!(
            "{what} answered an unexpected body"
        )))),
    }
}
