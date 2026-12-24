//! Each source's API call (sources/notion.ts, github.ts, linear.ts, clickup.ts): its headers, its
//! answer for a missing item, and its error words; and the signed-in account `sources list` shows.

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::sources::fetch::{Got, Request, Sources, scope};
use crate::tickets::jira::{self, got, read_json};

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
fn filled<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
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

/// notion.ts `me`: Mesa's bot in the workspace.
fn notion_me(s: &Sources) -> Got<Value> {
    notion(s, "/users/me", "Notion /users/me", None, |b| {
        let bot = &b["bot"];
        text_of(b, "id")
            && nullish(b, "name")
            && bot.is_object()
            && text_of(bot, "workspace_id")
            && nullish(bot, "workspace_name")
            && bot.get("owner").is_none_or(|o| {
                o.is_object()
                    && text_of(o, "type")
                    && o.get("user")
                        .is_none_or(|u| u.is_object() && nullish(u, "name"))
            })
    })
}

/// github.ts `githubUser`.
fn github_user(s: &Sources) -> Got<Value> {
    github(s, "/user", "GitHub /user", None, |b| {
        b.is_object()
            && b["id"].is_number()
            && text_of(b, "login")
            && nullish(b, "name")
            && nullish(b, "email")
    })
}

/// `SOURCES[id].sites`: the sites a token reaches (Atlassian's one row per id, `distinctSites`).
pub fn sites(s: &Sources, source: &str) -> Got<Vec<Value>> {
    let site = |id: &Value, name: &Value, url: String| json!({"id": id, "name": name, "url": url});
    Some(Ok(match source {
        "atlassian" => {
            let url = format!("{}/oauth/token/accessible-resources", jira::API);
            let response = got!(s.get("atlassian", &url));
            let all = got!(Some(read_json(
                response,
                "Atlassian accessible-resources",
                |b| {
                    b.as_array().is_some_and(|a| {
                        a.iter().all(|x| {
                            x.is_object()
                                && text_of(x, "id")
                                && text_of(x, "name")
                                && text_of(x, "url")
                        })
                    })
                }
            )));
            let mut out: Vec<Value> = Vec::new();
            for x in all.as_array()? {
                if !out.iter().any(|o| o["id"] == x["id"]) {
                    out.push(site(&x["id"], &x["name"], x["url"].as_str()?.to_owned()));
                }
            }
            out
        }
        "notion" => {
            let bot = got!(notion_me(s))["bot"].clone();
            let name = bot["workspace_name"].as_str().unwrap_or("Notion");
            vec![site(
                &bot["workspace_id"],
                &json!(name),
                "https://www.notion.so".into(),
            )]
        }
        "clickup" => {
            let body = got!(clickup(s, "/v2/team", "ClickUp /v2/team", None, |b| {
                b.is_object()
                    && b["teams"].as_array().is_some_and(|a| {
                        a.iter()
                            .all(|t| t.is_object() && text_of(t, "id") && text_of(t, "name"))
                    })
            }));
            let teams = body["teams"].as_array()?;
            teams
                .iter()
                .map(|t| {
                    let url = format!(
                        "https://app.clickup.com/{}",
                        t["id"].as_str().unwrap_or_default()
                    );
                    site(&t["id"], &t["name"], url)
                })
                .collect()
        }
        "linear" => {
            let data = got!(linear(
                s,
                "query Organization { organization { id name urlKey } }",
                json!({}),
                "Linear organization",
                |d| {
                    let o = &d["organization"];
                    d.is_object()
                        && o.is_object()
                        && text_of(o, "id")
                        && text_of(o, "name")
                        && text_of(o, "urlKey")
                }
            ));
            let o = &data["organization"];
            let url = format!("https://linear.app/{}", o["urlKey"].as_str()?);
            vec![site(&o["id"], &o["name"], url)]
        }
        "github" => {
            let login = got!(github_user(s))["login"].clone();
            let url = format!("https://github.com/{}", login.as_str()?);
            vec![site(&login, &login, url)]
        }
        _ => return None,
    }))
}

/// `SOURCES[id].account`: the signed-in account.
pub fn account(s: &Sources, source: &str) -> Got<Value> {
    match source {
        "atlassian" => jira::me(s),
        "notion" => {
            let me = got!(notion_me(s));
            let name = me["bot"]["owner"]["user"]["name"]
                .as_str()
                .or(me["name"].as_str())
                .unwrap_or("Notion");
            Some(Ok(json!({"id": me["id"], "name": name})))
        }
        "github" => {
            let user = got!(github_user(s));
            let id = crate::shared::formats::js_json::number(user["id"].as_f64()?).to_string();
            let mut out =
                json!({"id": id, "name": filled(&user, "name").or(user["login"].as_str())});
            if let Some(email) = filled(&user, "email") {
                out["email"] = json!(email);
            }
            Some(Ok(out))
        }
        "linear" => {
            let data = got!(linear(
                s,
                "query Viewer { viewer { id name email } }",
                json!({}),
                "Linear viewer",
                |d| {
                    let v = &d["viewer"];
                    d.is_object()
                        && v.is_object()
                        && text_of(v, "id")
                        && text_of(v, "name")
                        && nullish(v, "email")
                }
            ));
            let v = &data["viewer"];
            let mut out = json!({"id": v["id"], "name": v["name"]});
            if let Some(email) = filled(v, "email") {
                out["email"] = json!(email);
            }
            Some(Ok(out))
        }
        "clickup" => {
            let body = got!(clickup(s, "/v2/user", "ClickUp /v2/user", None, |b| {
                let u = &b["user"];
                b.is_object()
                    && u.is_object()
                    && u["id"].is_number()
                    && nullish(u, "username")
                    && nullish(u, "email")
            }));
            let u = &body["user"];
            let id = crate::shared::formats::js_json::number(u["id"].as_f64()?).to_string();
            let mut out = json!({"id": id, "name": filled(u, "username").or(filled(u, "email")).unwrap_or("ClickUp")});
            if let Some(email) = filled(u, "email") {
                out["email"] = json!(email);
            }
            Some(Ok(out))
        }
        _ => None,
    }
}
