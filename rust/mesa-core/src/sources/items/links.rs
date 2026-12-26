//! sources/links.ts `resolveLink`: what a pasted link or key names, an item of a connected source
//! (a Jira issue, a Confluence page, a Notion page, a ClickUp task or Doc page, a Linear issue,
//! project or document, a GitHub issue) or a public web page, given the sites each connection
//! reaches. A link URL would read in a way shared/net/web_url.rs does not vouch for is the original's.

use serde_json::Value;

use crate::cli::output::Failure;
use crate::sources::fetch::{Got, Sources, not_connected};

/// `ItemRef`: where an item comes from, its folder id under raw/<source>/, its canonical URL, and
/// the Atlassian site's cloud id.
#[derive(Clone)]
pub struct ItemRef {
    pub source: &'static str,
    pub id: String,
    pub url: String,
    pub site: Option<String>,
}

/// An item fetched (`Item` past its ref): its title, its content as Markdown, and its revision.
pub struct Item {
    pub title: String,
    pub markdown: String,
    pub revision: Option<String>,
}

/// The `- Label: value` lines of the facts that have a value, as each item's fetch lists them.
pub fn facts(pairs: &[(&str, Option<String>)]) -> String {
    pairs
        .iter()
        .filter_map(|(label, value)| {
            let value = value.as_deref().filter(|v| !v.is_empty())?;
            Some(format!("- {label}: {value}"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A ticket's sections: its facts, its description (`None.` for none), and its comments.
pub fn ticket_markdown(facts: String, description: &str, discussion: &[String]) -> String {
    let description = if description.is_empty() {
        "None."
    } else {
        description
    };
    let mut sections = vec![facts, format!("## Description\n\n{description}")];
    if !discussion.is_empty() {
        sections.push(format!("## Comments\n\n{}", discussion.join("\n\n")));
    }
    sections.join("\n\n")
}

/// The sites each connected source reaches (`reachedSites`), in SOURCE_IDS' order.
pub type Reached = Vec<(&'static str, Vec<Value>)>;

/// `reachedSites`: each source's connection read once, in order; one with none left out.
pub fn reached(src: &Sources) -> Got<Reached> {
    let mut out = Vec::new();
    for (source, _) in crate::sources::connection::SOURCES {
        match src.sites(source)? {
            Err(f) => return Some(Err(f)),
            Ok(Some(sites)) => out.push((source, sites)),
            Ok(None) => {}
        }
    }
    Some(Ok(out))
}

fn sites_of<'a>(sites: &'a Reached, source: &str) -> Option<&'a Vec<Value>> {
    sites.iter().find(|(s, _)| *s == source).map(|(_, v)| v)
}

fn usage(message: String) -> Failure {
    Failure::new("usage", message)
}

fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}

/// `KEY`: a Jira issue key, LC-12.
pub fn is_jira_key(text: &str) -> bool {
    let Some((project, n)) = text.rsplit_once('-') else {
        return false;
    };
    let mut head = project.bytes();
    head.next().is_some_and(|b| b.is_ascii_uppercase())
        && project.len() > 1
        && head.all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        && !n.is_empty()
        && n.bytes().all(|b| b.is_ascii_digit())
}

/// A ClickUp id's characters (`ID` in clickup.ts).
pub fn is_clickup_id(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// `siteOrigin`: a site's URL without trailing slashes.
fn origin(site: &Value) -> &str {
    field(site, "url").trim_end_matches('/')
}

fn jira_ref(site: &Value, key: &str) -> ItemRef {
    ItemRef {
        source: "jira",
        id: key.to_owned(),
        url: format!("{}/browse/{key}", origin(site)),
        site: Some(field(site, "id").to_owned()),
    }
}

fn github_ref(owner: &str, repo: &str, number: f64) -> ItemRef {
    let n =
        crate::shared::formats::js_json::compact(&crate::shared::formats::js_json::number(number));
    ItemRef {
        source: "github",
        id: format!("{owner}/{repo}/{n}"),
        url: format!("https://github.com/{owner}/{repo}/issues/{n}"),
        site: None,
    }
}

/// `resolveLink`: the item `link` names; `None` for a link the original reads.
pub fn resolve(link: &str, sites: &Reached) -> Option<Result<ItemRef, Failure>> {
    let text = crate::shared::formats::schema::js_trim(link);
    if let Some((provider, key)) = crate::tickets::item::qualified(text) {
        if key.is_empty() {
            return Some(Err(usage(format!("{text} names no ticket key"))));
        }
        return ticket_key(provider, key, sites);
    }
    if is_jira_key(text) {
        let provider = match bare_key_provider(text, sites) {
            Ok(p) => p,
            Err(f) => return Some(Err(f)),
        };
        return ticket_key(provider, text, sites);
    }
    if let Some((owner, repo, number)) = crate::tickets::github::issue_of(text) {
        if sites_of(sites, "github").is_none() {
            return Some(Err(not_connected("github")));
        }
        return Some(Ok(github_ref(owner, repo, number)));
    }
    let url = match web_link(text)? {
        Err(f) => return Some(Err(f)),
        Ok(url) => url,
    };
    let host = url.host.as_str();
    let path = url.path;
    if ["www.notion.so", "notion.so", "app.notion.com"].contains(&host) {
        return notion_ref(&url, text, sites_of(sites, "notion").is_some());
    }
    if host == "app.clickup.com" {
        if sites_of(sites, "clickup").is_none() {
            return Some(Err(not_connected("clickup")));
        }
        return Some(match clickup_ref(path) {
            Some(r) => Ok(r),
            None => Err(usage(format!(
                "{text} is not a ClickUp task or Doc page: Mesa imports /t/<task id> and /<workspace>/v/dc/<doc>/<page> links"
            ))),
        });
    }
    if host == "linear.app" {
        return linear_ref(path, text, sites_of(sites, "linear"));
    }
    if sites_of(sites, "github").is_some()
        && ["github.com", "www.github.com"].contains(&host)
        && let Some((owner, repo, number)) = github_issue_path(path)
    {
        return Some(Ok(github_ref(owner, repo, number)));
    }
    let atlassian = sites_of(sites, "atlassian");
    let mut found = None;
    for site in atlassian.into_iter().flatten() {
        // `new URL(site.url).host`: a site URL this reading cannot vouch for is the original's.
        let site_host = crate::shared::net::web_url::parse(text_of(site, "url")?)?
            .ok()?
            .host;
        if site_host == host {
            found = Some(site);
            break;
        }
    }
    let Some(site) = found else {
        if !host.ends_with(".atlassian.net") {
            return web_ref(&url).map(Ok);
        }
        let Some(atlassian) = atlassian else {
            return Some(Err(not_connected("atlassian")));
        };
        let names: Vec<&str> = atlassian.iter().map(|s| field(s, "name")).collect();
        return Some(Err(Failure::new(
            "not_found",
            format!(
                "{host} is not one of the connected Atlassian sites ({}): reconnect with mesa sources connect atlassian and choose it",
                names.join(", ")
            ),
        )));
    };
    if let Some(key) = path.strip_prefix("/browse/") {
        let key = key.strip_suffix('/').unwrap_or(key);
        if is_jira_key(key) {
            return Some(Ok(jira_ref(site, key)));
        }
    }
    if let Some(rest) = path.strip_prefix("/wiki/spaces/") {
        let parts: Vec<&str> = rest.splitn(4, '/').collect();
        let id_ok = |id: &str| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit());
        if parts.len() >= 3 && !parts[0].is_empty() && parts[1] == "pages" && id_ok(parts[2]) {
            let (space, id) = (parts[0], parts[2]);
            return Some(Ok(ItemRef {
                source: "confluence",
                id: id.to_owned(),
                url: format!("{}/wiki/spaces/{space}/pages/{id}", origin(site)),
                site: Some(field(site, "id").to_owned()),
            }));
        }
    }
    Some(Err(usage(format!(
        "{text} is not a Jira issue or a Confluence page: Mesa imports /browse/<KEY> and /wiki/spaces/<space>/pages/<id> links"
    ))))
}

fn text_of<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v[k].as_str()
}

/// An http(s) link as `new URL` reads it, else core's usage error for one that is not a link or
/// not a web link; `None` when the reading is the original's.
fn web_link(text: &str) -> Option<Result<crate::shared::net::web_url::WebUrl<'_>, Failure>> {
    let not_link = || usage(format!("{text} is not a link or a ticket key"));
    let Some(colon) = text.find(':') else {
        return Some(Err(not_link()));
    };
    let scheme = &text[..colon];
    let mut bytes = scheme.bytes();
    let scheme_ok = bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        && bytes.all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(&b));
    let printable = text.bytes().all(|b| (b'!'..=b'~').contains(&b));
    if !scheme_ok {
        // No scheme: a relative URL with no base, which URL refuses.
        return Some(Err(not_link()));
    }
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        // A scheme URL takes without a host (mailto:, urn:), a web link it is not.
        let special = ["ftp", "ws", "wss", "file"].contains(&scheme.as_str());
        return (!special && printable).then(|| {
            Err(usage(format!(
                "{text} is not a web link: Mesa imports http and https links"
            )))
        });
    }
    match crate::shared::net::web_url::parse(text)? {
        Err(()) => Some(Err(not_link())),
        Ok(url) => Some(Ok(url)),
    }
}

/// `{source: 'web', id: webId(url), url: url.href}` for a link with no user, whose path and query
/// URL keeps as written; `None` for any other, the original's.
fn web_ref(url: &crate::shared::net::web_url::WebUrl) -> Option<ItemRef> {
    let (scheme, rest) = url.raw.split_once(':')?;
    let rest = rest.trim_start_matches('/');
    let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    if authority.contains('@') {
        return None;
    }
    let after = &rest[authority.len()..];
    let before_hash = &after[..after.find('#').unwrap_or(after.len())];
    let query = before_hash.find('?').map(|at| &before_hash[at..]);
    let encoded = |s: &str| s.bytes().any(|b| b" \"<>\x60{}'".contains(&b));
    if encoded(url.path) || query.is_some_and(encoded) {
        return None;
    }
    let search = query.filter(|q| q.len() > 1).unwrap_or("");
    let href = format!(
        "{}://{}{}{}",
        scheme.to_ascii_lowercase(),
        url.host,
        url.path,
        query.unwrap_or("")
    );
    let id = crate::shared::text::slug::truncated(&format!("{}{}{search}", url.host, url.path), 80);
    Some(ItemRef {
        source: "web",
        id,
        url: href,
        site: None,
    })
}

/// `bareKeyProvider`: Jira while Atlassian is connected; else the one of Linear and ClickUp that is.
fn bare_key_provider(key: &str, sites: &Reached) -> Result<&'static str, Failure> {
    if sites_of(sites, "atlassian").is_some() {
        return Ok("jira");
    }
    let found: Vec<&'static str> = ["linear", "clickup"]
        .into_iter()
        .filter(|s| sites_of(sites, s).is_some())
        .collect();
    if found.len() > 1 {
        return Err(usage(format!(
            "{key} could be a Linear or a ClickUp key: pass linear:{key}, clickup:{key} or its link"
        )));
    }
    Ok(found.first().copied().unwrap_or("jira"))
}

/// `TICKET_KEYS`: the item each tracker's own key names.
fn ticket_key(provider: &str, key: &str, sites: &Reached) -> Option<Result<ItemRef, Failure>> {
    match provider {
        "jira" => {
            if !is_jira_key(key) {
                return Some(Err(usage(format!("{key} is not a Jira issue key"))));
            }
            let atlassian: &[Value] = sites_of(sites, "atlassian").map_or(&[], |v| v);
            Some(match atlassian {
                [] => Err(not_connected("atlassian")),
                [only] => Ok(jira_ref(only, key)),
                all => {
                    let names: Vec<&str> = all.iter().map(|s| field(s, "name")).collect();
                    Err(usage(format!(
                        "{key} could be on any of {}: paste the issue's URL instead",
                        names.join(", ")
                    )))
                }
            })
        }
        "github" => {
            if crate::tickets::github::issue_of(key).is_none() {
                return Some(Err(usage(format!(
                    "{key} is not a GitHub issue key: owner/repo#123"
                ))));
            }
            resolve(key, sites)
        }
        "linear" => {
            let Some(workspace) = sites_of(sites, "linear").and_then(|s| s.first()) else {
                return Some(Err(not_connected("linear")));
            };
            if !crate::tickets::linear::is_identifier(key) {
                return Some(Err(usage(format!(
                    "{key} is not a Linear issue identifier"
                ))));
            }
            resolve(&format!("{}/issue/{key}", field(workspace, "url")), sites)
        }
        _ => {
            let Some(workspaces) = sites_of(sites, "clickup") else {
                return Some(Err(not_connected("clickup")));
            };
            let custom = key.contains('-');
            if custom && workspaces.len() > 1 {
                let names: Vec<&str> = workspaces.iter().map(|s| field(s, "name")).collect();
                return Some(Err(usage(format!(
                    "{key} could be in any of {}: paste the task's link instead",
                    names.join(", ")
                ))));
            }
            let prefix = match workspaces.first() {
                Some(only) if custom => format!("{}/", field(only, "id")),
                _ => String::new(),
            };
            resolve(&format!("https://app.clickup.com/t/{prefix}{key}"), sites)
        }
    }
}

/// `ISSUE_PATH` in github.ts: /owner/repo/issues/123.
fn github_issue_path(path: &str) -> Option<(&str, &str, f64)> {
    let rest = path.strip_prefix('/')?;
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    let mut parts = rest.split('/');
    let (owner, repo, issues, number) =
        (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || issues != "issues" {
        return None;
    }
    crate::tickets::github::issue_of(&format!("{owner}/{repo}#{number}"))
        .map(|(_, _, n)| (owner, repo, n))
}

/// `clickupLink` then `clickupRef`: a task (`/t/<id>`, `/t/<workspace>/<custom id>`) or a Doc page.
pub fn clickup_ref(path: &str) -> Option<ItemRef> {
    let trimmed = path.strip_suffix('/').unwrap_or(path);
    let parts: Vec<&str> = trimmed.split('/').skip(1).collect();
    let web = "https://app.clickup.com";
    match parts.as_slice() {
        ["t", id] if is_clickup_id(id) => Some(ItemRef {
            source: "clickup",
            id: (*id).to_owned(),
            url: format!("{web}/t/{id}"),
            site: None,
        }),
        ["t", workspace, id] if is_clickup_id(workspace) && is_clickup_id(id) => {
            let custom = id.contains('-');
            let at = if custom {
                format!("{workspace}/")
            } else {
                String::new()
            };
            Some(ItemRef {
                source: "clickup",
                id: (*id).to_owned(),
                url: format!("{web}/t/{at}{id}"),
                site: None,
            })
        }
        [workspace, "v", "dc", doc, page]
            if [workspace, doc, page].iter().all(|p| is_clickup_id(p)) =>
        {
            Some(ItemRef {
                source: "clickup",
                id: format!("{doc}.{page}"),
                url: format!("{web}/{workspace}/v/dc/{doc}/{page}"),
                site: None,
            })
        }
        _ => None,
    }
}

/// `clickupLink` of an item's canonical URL: a task's id and its Workspace (custom ids only), or
/// a Doc page's Workspace, doc and page.
pub enum Clickup<'a> {
    Task(&'a str, Option<&'a str>),
    Page(&'a str, &'a str, &'a str),
}

pub fn clickup_link(url: &str) -> Option<Clickup<'_>> {
    let parsed = crate::shared::net::web_url::parse(url)?.ok()?;
    let path = parsed.path;
    let trimmed = path.strip_suffix('/').unwrap_or(path);
    let parts: Vec<&str> = trimmed.split('/').skip(1).collect();
    match parts.as_slice() {
        ["t", id] if is_clickup_id(id) => Some(Clickup::Task(id, None)),
        ["t", w, id] if is_clickup_id(w) && is_clickup_id(id) => {
            Some(Clickup::Task(id, id.contains('-').then_some(*w)))
        }
        [w, "v", "dc", doc, page] if [w, doc, page].iter().all(|p| is_clickup_id(p)) => {
            Some(Clickup::Page(w, doc, page))
        }
        _ => None,
    }
}

/// `LINK` in linear.ts: the workspace, the kind and the slug a Linear link's path names.
pub fn linear_link(path: &str) -> Option<(&str, &'static str, String)> {
    let word = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    };
    let mut parts = path.strip_prefix('/')?.splitn(4, '/');
    let (workspace, kind, slug) = (parts.next()?, parts.next()?, parts.next()?);
    if !word(workspace) || !word(slug) {
        return None;
    }
    match kind {
        "issue" => crate::tickets::linear::is_identifier(slug)
            .then(|| (workspace, "issue", slug.to_ascii_uppercase())),
        "project" => Some((workspace, "project", slug.to_owned())),
        "document" => Some((workspace, "document", slug.to_owned())),
        _ => None,
    }
}

/// `linearRefIn`: a Linear link's item, in the connected workspace its URL key names.
fn linear_ref(
    path: &str,
    text: &str,
    sites: Option<&Vec<Value>>,
) -> Option<Result<ItemRef, Failure>> {
    let Some(sites) = sites else {
        return Some(Err(not_connected("linear")));
    };
    let Some((workspace, kind, slug)) = linear_link(path) else {
        return Some(Err(usage(format!(
            "{text} is not a Linear issue, project or document: Mesa imports /<workspace>/issue/<ID>, /project/<slug> and /document/<slug> links"
        ))));
    };
    let wanted = format!("https://linear.app/{workspace}").to_lowercase();
    if !sites
        .iter()
        .any(|s| text_of(s, "url").is_some_and(|u| u.to_lowercase() == wanted))
    {
        let names: Vec<&str> = sites.iter().map(|s| self::field(s, "name")).collect();
        return Some(Err(Failure::new(
            "not_found",
            format!(
                "{workspace} is not the connected Linear workspace ({}): reconnect with mesa sources connect linear and pick it",
                names.join(", ")
            ),
        )));
    }
    let id = if kind == "issue" {
        slug.clone()
    } else {
        format!("{kind}.{}", slug.rsplit('-').next().unwrap_or(&slug))
    };
    Some(Ok(ItemRef {
        source: "linear",
        id,
        url: format!("https://linear.app/{workspace}/{kind}/{slug}"),
        site: None,
    }))
}

/// `notionRef`: the page a Notion link opens over a database (`?p=`), else the one its path ends in.
fn notion_ref(
    url: &crate::shared::net::web_url::WebUrl,
    text: &str,
    connected: bool,
) -> Option<Result<ItemRef, Failure>> {
    if !connected {
        return Some(Err(not_connected("notion")));
    }
    let raw = url.raw;
    let query = raw
        .split_once('?')
        .map(|(_, q)| &q[..q.find('#').unwrap_or(q.len())])
        .unwrap_or("");
    // `searchParams.get('p')`: the first p's value; one URL would decode is the original's.
    let p = query
        .split('&')
        .find_map(|pair| match pair.split_once('=') {
            Some(("p", v)) => Some(v),
            None if pair == "p" => Some(""),
            _ => None,
        })
        .unwrap_or("");
    let last = url.path.rsplit('/').next().unwrap_or("");
    if query.contains(['%', '+']) || last.contains('%') {
        return None;
    }
    let id_of = |part: &str| {
        let plain = part.replace('-', "");
        let tail = plain.get(plain.len().checked_sub(32)?..)?;
        tail.bytes()
            .all(|b| b.is_ascii_hexdigit())
            .then(|| tail.to_ascii_lowercase())
    };
    Some(match id_of(p).or_else(|| id_of(last)) {
        Some(id) => Ok(ItemRef {
            source: "notion",
            url: format!("https://www.notion.so/{id}"),
            id,
            site: None,
        }),
        None => Err(usage(format!(
            "{text} is not a Notion page: Mesa imports links that end in its id"
        ))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn reached() -> Reached {
        vec![
            (
                "atlassian",
                vec![json!({"id": "c1", "name": "Harbor", "url": "https://harbor.atlassian.net/"})],
            ),
            ("github", vec![]),
        ]
    }

    fn id(link: &str) -> String {
        match resolve(link, &reached()) {
            Some(Ok(r)) => format!("{} {} {}", r.source, r.id, r.url),
            Some(Err(f)) => format!("{} {}", f.code, f.message),
            None => "none".into(),
        }
    }

    #[test]
    fn resolves_links_as_links_ts_does() {
        assert_eq!(
            id(" LC-12 "),
            "jira LC-12 https://harbor.atlassian.net/browse/LC-12"
        );
        assert_eq!(
            id("a/b#007"),
            "github a/b/7 https://github.com/a/b/issues/7"
        );
        assert_eq!(
            id("https://github.com/a/b/issues/3/"),
            "github a/b/3 https://github.com/a/b/issues/3"
        );
        assert_eq!(
            id("https://Example.com/A_b?x=1#h"),
            "web example-com-a-b-x-1 https://example.com/A_b?x=1"
        );
        assert_eq!(id("hello"), "usage hello is not a link or a ticket key");
        assert_eq!(
            id("mailto:x"),
            "usage mailto:x is not a web link: Mesa imports http and https links"
        );
        assert_eq!(
            id("https://harbor.atlassian.net/wiki/spaces/S/pages/42/Title"),
            "confluence 42 https://harbor.atlassian.net/wiki/spaces/S/pages/42"
        );
        assert!(
            id("https://other.atlassian.net/browse/X-1")
                .starts_with("not_found other.atlassian.net is not one")
        );
        assert!(id("linear:ENG-1").starts_with("not_found Linear is not connected"));
        assert_eq!(id("jira:"), "usage jira: names no ticket key");
    }
}
