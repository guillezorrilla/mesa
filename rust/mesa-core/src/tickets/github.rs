//! GitHub's row of the ticket providers (tickets/github-provider.ts, sources/github-repos.ts): a
//! view over one repo's issues, what it lists now, the signed-in user, and the repos, labels and
//! milestones a view picks from; one issue whole for its panel, and the person added to its
//! assignees.

use std::sync::Mutex;

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;
use crate::sources::calls::{github, github_patch};
use crate::sources::fetch::{Got, Sources};
use crate::tickets::columns;
use crate::tickets::jira::got;
use crate::tickets::label::label;

const ISSUES: usize = 100;
const PAGES: usize = 3;
const PAGE: usize = 100;
/// How many rows of a list `pages` reads at most.
const MOST: usize = 1000;
const INSTALL: &str = "https://github.com/apps/mesa-for-tickets/installations/new";

fn owner_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b[0].is_ascii_alphanumeric()
        && b[b.len() - 1].is_ascii_alphanumeric()
        && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-')
}
fn repo_ok(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

/// `isRepoName`: owner/repo.
pub fn is_repo_name(name: &str) -> bool {
    name.split_once('/')
        .is_some_and(|(o, r)| owner_ok(o) && repo_ok(r))
}

/// `repoOfRemote`: the owner/repo a git remote on github.com names.
fn repo_of_remote(url: &str) -> Option<String> {
    let url = crate::shared::formats::schema::js_trim(url);
    for (at, _) in url.match_indices("github.com") {
        let rest = &url[at + 10..];
        let Some(rest) = rest.strip_prefix(':').or_else(|| rest.strip_prefix('/')) else {
            continue;
        };
        let bare = rest.strip_suffix('/').unwrap_or(rest);
        let short = bare.strip_suffix(".git").filter(|s| !s.ends_with('/'));
        for candidate in [short, Some(bare)].into_iter().flatten() {
            if let Some((o, r)) = candidate.split_once('/')
                && owner_ok(o)
                && repo_ok(r)
            {
                return Some(format!("{o}/{r}"));
            }
        }
    }
    None
}

/// `originRepo`: the repo of `project`'s origin remote; the project must be registered.
pub fn origin(
    call: &crate::cli::dispatch::Call,
    project: &str,
) -> Option<Result<Option<String>, std::process::ExitCode>> {
    let file = crate::profile::context::path_of(call, "registry");
    let unread = || {
        let message = format!("{file} does not read");
        Some(Err(crate::cli::output::fail(
            call.json, "internal", &message,
        )))
    };
    if let Err(code) = crate::projects::registry::open_project(call, project) {
        return Some(Err(code));
    }
    let Some(registry) = crate::projects::registry::registry(std::path::Path::new(&file)) else {
        return unread();
    };
    let path = registry
        .iter()
        .find(|e| e["name"] == project)
        .and_then(|e| e["path"].as_str());
    // originRepo's catch: a remote git does not give is no repo.
    let url = path.and_then(|p| crate::git::command::git(p, &["remote", "get-url", "origin"]));
    Some(Ok(url
        .and_then(Result::ok)
        .and_then(|u| repo_of_remote(&u))))
}

fn is_str(v: &Value, k: &str) -> bool {
    v.get(k).is_some_and(Value::is_string)
}
fn nullish(v: &Value, k: &str) -> bool {
    v.get(k).is_none_or(|x| x.is_null() || x.is_string())
}
fn person(p: &Value) -> bool {
    p.is_object() && p["id"].is_number() && is_str(p, "login")
}
fn list(v: &Value, item: impl Fn(&Value) -> bool) -> bool {
    v.as_array().is_some_and(|a| a.iter().all(item))
}

/// `githubIssueSchema`.
pub(crate) fn issue_ok(i: &Value) -> bool {
    let label =
        |l: &Value| l.is_string() || (l.is_object() && is_str(l, "name") && nullish(l, "color"));
    i.is_object()
        && i["number"].is_number()
        && is_str(i, "title")
        && nullish(i, "body")
        && (i["state"] == "open" || i["state"] == "closed")
        && is_str(i, "html_url")
        && i.get("user").is_none_or(|u| u.is_null() || person(u))
        && i.get("assignees")
            .is_none_or(|a| a.is_null() || list(a, person))
        && i.get("labels")
            .is_none_or(|l| l.is_null() || list(l, label))
        && i.get("milestone").is_none_or(|m| {
            m.is_null() || (m.is_object() && m["number"].is_number() && is_str(m, "title"))
        })
        && nullish(i, "created_at")
        && nullish(i, "updated_at")
}

/// `githubPages`: every page of the list at `path`, `rows` of each, up to MOST.
pub(super) fn pages(
    s: &Sources,
    path: &str,
    what: &str,
    rows: &str,
    item: impl Fn(&Value) -> bool,
) -> Got<Vec<Value>> {
    let mut all = Vec::new();
    let mut page = 1;
    while all.len() < MOST {
        let join = if path.contains('?') { '&' } else { '?' };
        let at = format!("{path}{join}per_page={PAGE}&page={page}");
        let body = got!(github(s, &at, what, None, |b| {
            let found = if rows.is_empty() { b } else { &b[rows] };
            (rows.is_empty() || b.is_object()) && list(found, &item)
        }));
        let found = if rows.is_empty() {
            body
        } else {
            body[rows].clone()
        };
        let found = found.as_array()?.clone();
        let n = found.len();
        all.extend(found);
        if n < PAGE {
            break;
        }
        page += 1;
    }
    all.truncate(MOST);
    Some(Ok(all))
}

fn milestone_ok(m: &Value) -> bool {
    m.is_object() && m["number"].is_number() && is_str(m, "title")
}

fn milestones(s: &Sources, repo: &str, state: &str) -> Got<Vec<Value>> {
    let found = got!(pages(
        s,
        &format!("/repos/{repo}/milestones?state={state}"),
        &format!("GitHub {repo}'s milestones"),
        "",
        milestone_ok
    ));
    Some(Ok(found
        .iter()
        .map(|m| json!({"number": m["number"], "title": m["title"]}))
        .collect()))
}

static VIEWER: Mutex<Option<Value>> = Mutex::new(None);

/// `me`: the signed-in user, read once a run; a failed read is not kept.
fn user(s: &Sources) -> Got<Value> {
    if let Some(user) = VIEWER.lock().ok()?.clone() {
        return Some(Ok(user));
    }
    let user = got!(github(s, "/user", "GitHub /user", None, |b| {
        b.is_object()
            && b["id"].is_number()
            && is_str(b, "login")
            && nullish(b, "name")
            && nullish(b, "email")
    }));
    *VIEWER.lock().ok()? = Some(user.clone());
    Some(Ok(user))
}

pub(super) fn id_text(v: &Value) -> String {
    crate::shared::formats::js_json::number(v.as_f64().unwrap_or_default()).to_string()
}

/// The row's `me`.
pub fn me(s: &Sources) -> Got<Value> {
    let u = got!(user(s));
    let name = u["name"]
        .as_str()
        .filter(|n| !n.is_empty())
        .or(u["login"].as_str());
    Some(Ok(json!({"id": id_text(&u["id"]), "name": name})))
}

/// The row's `view`: `input` on its repo, checked against GitHub when `check`.
pub fn view(
    call: &crate::cli::dispatch::Call,
    s: &Sources,
    input: Map<String, Value>,
    check: bool,
) -> Got<Result<Value, std::process::ExitCode>> {
    let text = |k: &str| input.get(k).and_then(Value::as_str);
    let named = text("repo")
        .map(crate::shared::formats::schema::js_trim)
        .filter(|r| !r.is_empty())
        .map(str::to_owned);
    let project = text("project");
    let repo = match (named, project) {
        (Some(r), _) => Some(r),
        (None, Some(p)) => match origin(call, p)? {
            Err(code) => return Some(Ok(Err(code))),
            Ok(r) => r,
        },
        (None, None) => None,
    };
    let Some(repo) = repo else {
        let tail = project
            .map(|p| format!(": {p} has no origin remote on github.com"))
            .unwrap_or_default();
        return Some(Err(Failure::new(
            "usage",
            format!("pass --repo owner/repo{tail}"),
        )));
    };
    if !is_repo_name(&repo) {
        return Some(Err(Failure::new(
            "usage",
            format!("{repo} is not a repo: owner/repo"),
        )));
    }
    if check {
        got!(github(
            s,
            &format!("/repos/{repo}"),
            &format!("GitHub repo {repo}"),
            None,
            Value::is_object
        ));
    }
    let mut out = Map::new();
    for (k, v) in &input {
        if !["project", "repo", "milestone", "provider"].contains(&k.as_str()) {
            out.insert(k.clone(), v.clone());
        }
    }
    out.insert("provider".into(), json!("github"));
    out.insert("repo".into(), json!(repo));
    if let Some(given) = text("milestone") {
        let wanted = crate::shared::formats::schema::js_trim(given).to_lowercase();
        if wanted == "none" {
            out.insert("milestone".into(), json!("none"));
        } else {
            let digits = !wanted.is_empty() && wanted.bytes().all(|b| b.is_ascii_digit());
            // Number(input) of the untrimmed text, as core reads it.
            let number = digits
                .then(|| {
                    crate::shared::formats::schema::js_trim(given)
                        .parse::<f64>()
                        .ok()
                })
                .flatten();
            if let (Some(n), false) = (number, check) {
                out.insert(
                    "milestone".into(),
                    crate::shared::formats::js_json::number(n),
                );
            } else {
                let found = got!(milestones(s, &repo, "all"));
                let hit = found.into_iter().find(|m| {
                    number.is_some_and(|n| m["number"].as_f64() == Some(n))
                        || m["title"]
                            .as_str()
                            .is_some_and(|t| t.to_lowercase() == wanted)
                });
                let Some(hit) = hit else {
                    return Some(Err(Failure::new(
                        "usage",
                        format!("{repo} has no milestone {given}"),
                    )));
                };
                out.insert("milestone".into(), hit["number"].clone());
                out.insert("milestoneTitle".into(), hit["title"].clone());
            }
        }
    }
    Some(Ok(Ok(Value::Object(out))))
}

/// `URLSearchParams`'s encoding of one value.
fn form(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b' ' => out.push('+'),
            b'*' | b'-' | b'.' | b'_' => out.push(b as char),
            _ if b.is_ascii_alphanumeric() => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// A repo as a Tracker scope.
fn scope(repo: &Value) -> Value {
    json!({"id": crate::tickets::scope_id::id_of("github", "", "repo", repo.as_str().unwrap_or_default()), "name": repo})
}

/// The row's `read`: the issues the view lists now, of its repo, or of every repo Mesa's app
/// reads for a view that names none. `at` is the page to start from, most recently updated first.
pub fn read(s: &Sources, view: &Value, at: Option<&str>) -> Got<Value> {
    let repo = view["repo"].as_str();
    let what = format!("GitHub {}'s issues", repo.unwrap_or("repos"));
    let first = got!(Some(crate::tickets::service::page_number(at, 1)));
    let mut query = vec![format!(
        "state={}",
        if view["showDone"] == true {
            "all"
        } else {
            "open"
        }
    )];
    if repo.is_none() {
        let whose = if view["everyone"] == true {
            "all"
        } else {
            "assigned"
        };
        query.push(format!("filter={whose}"));
    } else if view["everyone"] != true {
        let u = got!(user(s));
        query.push(format!("assignee={}", form(u["login"].as_str()?)));
    }
    if at.is_some() {
        query.push("sort=updated".into());
    }
    if let Some(labels) = view["labels"].as_array() {
        let names: Vec<&str> = labels.iter().filter_map(Value::as_str).collect();
        query.push(format!("labels={}", form(&names.join(","))));
    }
    match &view["milestone"] {
        Value::Null => {}
        Value::String(m) => query.push(format!("milestone={}", form(m))),
        m => query.push(format!("milestone={}", id_text(m))),
    }
    let of = repo.map(|r| format!("/repos/{r}")).unwrap_or_default();
    let path = format!("{of}/issues?{}", query.join("&"));
    let mut issues = Vec::new();
    let mut next = None;
    // More than one page only while pull requests fill them.
    for page in first..first + PAGES {
        if issues.len() >= ISSUES {
            break;
        }
        let at = format!("{path}&per_page={ISSUES}&page={page}");
        let found = got!(github(s, &at, &what, None, |b| list(b, |i| {
            issue_ok(i) && (repo.is_some() || is_str(&i["repository"], "full_name"))
        })));
        let found = found.as_array()?;
        issues.extend(
            found
                .iter()
                .filter(|i| i.get("pull_request").is_none())
                .cloned(),
        );
        next = (found.len() == ISSUES).then(|| (page + 1).to_string());
        if next.is_none() {
            break;
        }
    }
    if at.is_none() {
        issues.truncate(ISSUES);
    }
    let tickets: Vec<Value> = issues
        .iter()
        .map(|i| {
            let repo = if repo.is_some() {
                &view["repo"]
            } else {
                &i["repository"]["full_name"]
            };
            let open = i["state"] == "open";
            let assignees: Vec<Value> = i["assignees"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|a| json!({"id": id_text(&a["id"]), "name": a["login"]}))
                .collect();
            let mut t = json!({
                "key": format!("{}#{}", repo.as_str().unwrap_or_default(), id_text(&i["number"])),
                "summary": i["title"],
                "status": if open { "Open" } else { "Closed" },
                "statusId": i["state"],
                "category": if open { "new" } else { "done" },
            });
            if let Some(first) = assignees.first() {
                t["assignee"] = first["name"].clone();
                t["assigneeId"] = first["id"].clone();
            }
            t["assignees"] = json!(assignees);
            t["url"] = i["html_url"].clone();
            let labels = i["labels"].as_array().into_iter().flatten();
            let labels: Vec<&Value> = labels.map(|l| l.get("name").unwrap_or(l)).collect();
            t["activity"] = json!({"updated": i["updated_at"], "labels": labels});
            // GitHub Issues has no sprint and no epic.
            t["place"] = json!({"scope": scope(repo), "sprint": null, "epic": null});
            if i["milestone"].is_object() {
                // Its number counts within its repo.
                let milestone = &i["milestone"];
                let (repo, number) = (
                    repo.as_str().unwrap_or_default(),
                    id_text(&milestone["number"]),
                );
                t["place"]["milestone"] =
                    json!({"id": format!("{repo}#{number}"), "name": milestone["title"]});
            }
            t
        })
        .collect();
    Some(Ok(
        json!({"tickets": tickets, "query": format!("GET {path}"), "more": next.is_some(), "next": next}),
    ))
}

/// An issue is open or closed: no view follows a Project, whose Status field could say more.
pub(super) fn columns() -> Vec<Value> {
    vec![
        columns::of_status(&json!("open"), &json!("Open"), "new", &Value::Null),
        columns::of_status(&json!("closed"), &json!("Closed"), "done", &Value::Null),
    ]
}

/// github-repos.ts `githubRepos`: every repo Mesa's GitHub App reads, once each, by full name.
pub fn github_repos(s: &Sources) -> Got<Vec<Value>> {
    let installations = got!(pages(
        s,
        "/user/installations",
        "GitHub installations",
        "installations",
        |i| {
            i.is_object()
                && i["id"].is_number()
                && i["account"].is_object()
                && is_str(&i["account"], "login")
        }
    ));
    let mut found: Vec<Value> = Vec::new();
    for inst in &installations {
        let path = format!("/user/installations/{}/repositories", id_text(&inst["id"]));
        let what = format!("GitHub installation {}", inst["account"]["login"].as_str()?);
        let rows = got!(pages(s, &path, &what, "repositories", |r| {
            r.is_object()
                && is_str(r, "full_name")
                && r.get("private").is_none_or(Value::is_boolean)
                && is_str(r, "html_url")
        }));
        found.extend(rows);
    }
    let mut repos: Vec<Value> = Vec::new();
    for r in found {
        if !repos.iter().any(|o| o["fullName"] == r["full_name"]) {
            repos.push(json!({"fullName": r["full_name"], "private": r["private"].as_bool().unwrap_or(false), "url": r["html_url"]}));
        }
    }
    repos.sort_by(|a, b| {
        crate::shared::text::collate::locale_cmp(
            a["fullName"].as_str().unwrap_or_default(),
            b["fullName"].as_str().unwrap_or_default(),
        )
    });
    Some(Ok(repos))
}

/// The repos Mesa can read as Tracker scopes, and whether there are more.
pub(super) fn scopes(s: &Sources) -> Got<(Vec<Value>, bool)> {
    let repos = got!(github_repos(s));
    let found = repos.iter().map(|repo| scope(&repo["fullName"])).collect();
    Some(Ok((found, repos.len() >= MOST)))
}

/// `repos`: the repos Mesa can read, `project`'s origin remote's first.
pub fn repos(s: &Sources, origin: Option<&str>) -> Got<Value> {
    let mut repos = got!(github_repos(s));
    for r in &mut repos {
        r["origin"] = json!(origin.is_some_and(|o| r["fullName"] == o));
    }
    let (first, rest): (Vec<Value>, Vec<Value>) =
        repos.into_iter().partition(|r| r["origin"] == true);
    let repos = [first, rest].concat();
    Some(Ok(json!({"repos": repos, "install": INSTALL})))
}

/// `repo`: `repo`'s labels and open milestones.
pub fn repo(s: &Sources, repo: &str) -> Got<Value> {
    if !is_repo_name(repo) {
        return Some(Err(Failure::new(
            "usage",
            format!("{repo} is not a repo: owner/repo"),
        )));
    }
    let labels = got!(pages(
        s,
        &format!("/repos/{repo}/labels"),
        &format!("GitHub {repo}'s labels"),
        "",
        |l| { l.is_object() && is_str(l, "name") && nullish(l, "color") }
    ));
    let open = got!(milestones(s, repo, "open"));
    let labels: Vec<Value> = labels
        .iter()
        .map(|l| label(&l["name"], &l["color"]))
        .collect();
    Some(Ok(
        json!({"repo": repo, "labels": labels, "milestones": open}),
    ))
}

/// `parseGithubKey`: the owner, repo and number a ticket key (owner/repo#123) names.
pub(crate) fn issue_of(key: &str) -> Option<(&str, &str, f64)> {
    let (owner, rest) = crate::shared::formats::schema::js_trim(key).split_once('/')?;
    let (repo, number) = rest.split_once('#')?;
    let digits = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    (owner_ok(owner) && repo_ok(repo) && digits)
        .then(|| (owner, repo, number.parse().unwrap_or_default()))
}

/// The row's `key`: `input` as owner/repo#123, its number as JS prints it.
pub fn key(input: &str) -> Result<String, Failure> {
    let Some((owner, repo, number)) = issue_of(input) else {
        let message = format!("{input} is not a GitHub issue key, owner/repo#123");
        return Err(Failure::new("usage", message));
    };
    Ok(format!(
        "{owner}/{repo}#{}",
        crate::shared::formats::js_json::number(number)
    ))
}

/// `issuePath`: a key's issue in the API.
pub(super) fn issue_path(key: &str) -> Option<String> {
    let (owner, repo, number) = issue_of(key)?;
    Some(format!(
        "/repos/{owner}/{repo}/issues/{}",
        crate::shared::formats::js_json::number(number)
    ))
}

/// `people`: an issue's assignees by login and account id.
fn people(issue: &Value) -> Vec<Value> {
    issue["assignees"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| json!({"name": a["login"], "accountId": id_text(&a["id"])}))
        .collect()
}

/// The row's `show`: issue `key` whole, its comments (`githubComments`) and whether it is the
/// person's.
pub fn show(s: &Sources, key: &str) -> Got<Value> {
    let path = issue_path(key)?;
    // Read together, as Promise.all does: each is asked whatever the others answer.
    let raw = github(s, &path, &format!("GitHub issue {key}"), None, issue_ok);
    let comments = pages(
        s,
        &format!("{path}/comments"),
        &format!("GitHub issue {key}'s comments"),
        "",
        |c| {
            c.is_object()
                && c.get("user").is_none_or(|u| u.is_null() || person(u))
                && is_str(c, "created_at")
                && nullish(c, "body")
        },
    );
    let me = user(s);
    let (raw, comments, me) = (got!(raw), got!(comments), got!(me));
    let open = raw["state"] == "open";
    let assignees = people(&raw);
    let mut out = json!({
        "key": key,
        "summary": raw["title"],
        "status": if open { "Open" } else { "Closed" },
        "category": if open { "new" } else { "done" },
    });
    if let Some(first) = assignees.first() {
        out["assignee"] = first.clone();
    }
    out["assignees"] = json!(assignees);
    // `labelsOf`
    let labels: Vec<Value> = raw["labels"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|l| match l.as_str() {
            Some(name) => json!({"name": name}),
            None => label(&l["name"], &l["color"]),
        })
        .collect();
    out["labels"] = json!(labels);
    if raw["milestone"].is_object() {
        out["milestone"] = raw["milestone"]["title"].clone();
    }
    let (owner, repo, _) = issue_of(key)?;
    out["repository"] = json!(format!("{owner}/{repo}"));
    if let Some(login) = raw["user"]["login"].as_str() {
        out["reporter"] = json!(login);
    }
    if raw["created_at"].is_string() {
        out["created"] = raw["created_at"].clone();
    }
    if raw["updated_at"].is_string() {
        out["updated"] = raw["updated_at"].clone();
    }
    out["description"] = json!(raw["body"].as_str().unwrap_or_default());
    let said: Vec<Value> = comments
        .iter()
        .map(|c| {
            json!({
                "author": c["user"]["login"].as_str().unwrap_or("Someone"),
                "created": c["created_at"],
                "markdown": c["body"].as_str().unwrap_or_default(),
            })
        })
        .collect();
    out["comments"] = json!(said);
    out["url"] = raw["html_url"].clone();
    let mine = id_text(&me["id"]);
    out["mine"] = json!(assignees.iter().any(|a| a["accountId"] == mine.as_str()));
    Some(Ok(out))
}

/// The row's `assign`: the person added beside the issue's other
/// assignees, by the name the answer gives.
pub fn assign(s: &Sources, key: &str) -> Got<String> {
    let path = issue_path(key)?;
    let me = got!(user(s));
    let login = me["login"].as_str()?;
    let body = crate::shared::formats::js_json::compact(&json!({"assignees": [login]}));
    let what = format!("Assigning {key}");
    let after = got!(github(
        s,
        &format!("{path}/assignees"),
        &what,
        Some(&body),
        issue_ok
    ));
    // GitHub drops, without an error, an assignee who cannot be assigned in the repo.
    let added = after["assignees"]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| x["login"] == login));
    if !added {
        let (owner, repo, _) = issue_of(key)?;
        let message = format!(
            "GitHub did not add you to {key}: only people with access to {owner}/{repo} can be assigned"
        );
        return Some(Err(Failure::new("usage", message)));
    }
    let name = me["name"]
        .as_str()
        .filter(|n| !n.is_empty())
        .unwrap_or(login);
    Some(Ok(name.to_owned()))
}

/// The row's `reachable`: issue `key`'s state, and the other one.
pub fn reachable(s: &Sources, key: &str) -> Got<Value> {
    let what = format!("GitHub issue {key}");
    let raw = got!(github(s, &issue_path(key)?, &what, None, issue_ok));
    if raw.get("pull_request").is_some() {
        let message = format!("{key} is a pull request: Mesa moves GitHub issues");
        return Some(Err(Failure::new("usage", message)));
    }
    let open = json!({"id": "open", "name": "Open", "category": "new"});
    let closed = json!({"id": "closed", "name": "Closed", "category": "done"});
    let (now, other) = if raw["state"] == "open" {
        (open, closed)
    } else {
        (closed, open)
    };
    Some(Ok(
        json!({"status": now["name"], "category": now["category"], "to": [other]}),
    ))
}

/// The row's `move_to`: issue `key` closed or opened again, as `to` (of `reachable`) says.
pub fn move_to(s: &Sources, key: &str, to: &Value) -> Got<String> {
    let name = to["name"].as_str()?;
    let body = crate::shared::formats::js_json::compact(&json!({"state": to["id"]}));
    let what = format!("Moving {key} to {name}");
    let after = got!(github_patch(s, &issue_path(key)?, &what, &body, issue_ok));
    if after["state"] != to["id"] {
        let message = format!("GitHub did not move {key} to {name}");
        return Some(Err(Failure::internal(message)));
    }
    Some(Ok(name.to_owned()))
}

/// The row's `comment`: `text` as a comment on issue `key`.
pub fn comment(s: &Sources, key: &str, text: &str) -> Got<()> {
    let path = format!("{}/comments", issue_path(key)?);
    let body = crate::shared::formats::js_json::compact(&json!({"body": text}));
    let what = format!("Commenting on {key}");
    got!(github(s, &path, &what, Some(&body), Value::is_object));
    Some(Ok(()))
}

/// github-issue.ts `githubIssue`: issue `r` (owner/repo/123) as an item, its facts, body and
/// comments; none when unchanged since `previous` (its `updated_at`).
pub fn item(
    s: &Sources,
    r: &crate::sources::items::links::ItemRef,
    previous: Option<&str>,
) -> Got<Option<crate::sources::items::links::Item>> {
    // parseGithubItem: owner/repo/123.
    let joined = r.id.rsplit_once('/').map(|(repo, n)| format!("{repo}#{n}"));
    let parsed = joined.as_deref().and_then(issue_of);
    let Some((owner, repo, number)) = parsed else {
        return Some(Err(Failure::new(
            "usage",
            format!("{} is not a GitHub issue", r.id),
        )));
    };
    let n =
        crate::shared::formats::js_json::compact(&crate::shared::formats::js_json::number(number));
    let key = format!("{owner}/{repo}#{n}");
    let path = format!("/repos/{owner}/{repo}/issues/{n}");
    let raw = got!(github(
        s,
        &path,
        &format!("GitHub issue {key}"),
        None,
        issue_ok
    ));
    if raw.get("pull_request").is_some() {
        let message = format!("{key} is a pull request: Mesa imports GitHub issues");
        return Some(Err(Failure::new("usage", message)));
    }
    let revision = raw["updated_at"].as_str().filter(|u| !u.is_empty());
    if revision.is_some() && revision == previous {
        return Some(Ok(None));
    }
    let text = |v: &Value| v.as_str().map(str::to_owned);
    let assignees = raw["assignees"].as_array().map(|a| {
        a.iter()
            .filter_map(|p| p["login"].as_str())
            .collect::<Vec<_>>()
            .join(", ")
    });
    let labels: Vec<&str> = raw["labels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| l.as_str().or_else(|| l["name"].as_str()))
        .collect();
    let open = raw["state"] == "open";
    let facts = crate::sources::items::links::facts(&[
        (
            "State",
            Some(if open { "Open" } else { "Closed" }.to_owned()),
        ),
        ("Assignees", assignees),
        ("Labels", Some(labels.join(", "))),
        ("Milestone", text(&raw["milestone"]["title"])),
        ("Opened by", text(&raw["user"]["login"])),
        ("Created", text(&raw["created_at"])),
        ("Updated", text(&raw["updated_at"])),
    ]);
    let comments = got!(pages(
        s,
        &format!("{path}/comments"),
        &format!("GitHub issue {key}'s comments"),
        "",
        |c| {
            c.is_object()
                && c.get("user").is_none_or(|u| u.is_null() || person(u))
                && is_str(c, "created_at")
                && nullish(c, "body")
        },
    ));
    let trim = crate::shared::formats::schema::js_trim;
    let discussion: Vec<String> = comments
        .iter()
        .map(|c| {
            format!(
                "### {}, {}\n\n{}",
                c["user"]["login"].as_str().unwrap_or("Someone"),
                c["created_at"].as_str().unwrap_or_default(),
                trim(c["body"].as_str().unwrap_or_default())
            )
        })
        .collect();
    let body = trim(raw["body"].as_str().unwrap_or_default());
    Some(Ok(Some(crate::sources::items::links::Item {
        title: format!("{key}: {}", raw["title"].as_str()?),
        markdown: crate::sources::items::links::ticket_markdown(facts, body, &discussion),
        revision: revision.map(str::to_owned),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remotes_name_their_repo() {
        assert_eq!(
            repo_of_remote("git@github.com:harbor-co/tide.git\n").as_deref(),
            Some("harbor-co/tide")
        );
        assert_eq!(
            repo_of_remote("https://github.com/harbor-co/tide/").as_deref(),
            Some("harbor-co/tide")
        );
        assert_eq!(repo_of_remote("https://gitlab.com/harbor-co/tide"), None);
        assert!(is_repo_name("a-b/c.d") && !is_repo_name("-a/b") && !is_repo_name("a/b/c"));
        assert_eq!(key(" a-b/c.d#007 ").ok().as_deref(), Some("a-b/c.d#7"));
        assert!(key("a/b#").is_err() && key("a/b/c#1").is_err() && key("-a/b#1").is_err());
    }
}
