//! sources/github-tree.ts: GitHub's tree, `(root) > repo > issue`. The root lists the repos Mesa's
//! GitHub App reads, whole; a repo its open issues (pull requests left out), 25 to a page by
//! GitHub's `page`, the cursor its number. A search keeps the repos or issues whose name holds it.

use serde_json::Value;

use crate::sources::browse::{PAGE_SIZE, Page, child, holds, usage};
use crate::sources::fetch::{Got, Sources};
use crate::tickets::jira::got;

/// `issues`: one page of `repo`'s open issues.
fn issues(src: &Sources, repo: &str, cursor: Option<&str>, search: Option<&str>) -> Got<Page> {
    let page = cursor.map_or(1.0, crate::shared::formats::js_json::number_of);
    if !(page.fract() == 0.0 && page >= 1.0 && page.is_finite()) {
        let shown = cursor.unwrap_or("undefined");
        return Some(Err(usage(format!("{shown} is not a GitHub cursor"))));
    }
    let page_text = crate::shared::formats::js_json::number_text(page);
    let path = format!("/repos/{repo}/issues?state=open&per_page={PAGE_SIZE}&page={page_text}");
    let what = format!("GitHub {repo}'s issues");
    let found = got!(crate::sources::calls::github(
        src,
        &path,
        &what,
        None,
        |b| {
            b.as_array()
                .is_some_and(|a| a.iter().all(crate::tickets::github::issue_ok))
        }
    ));
    let found = found.as_array()?;
    let (owner, name) = repo.split_once('/')?;
    let children = found
        .iter()
        .filter(|i| i.get("pull_request").is_none())
        .filter(|i| holds(i["title"].as_str().unwrap_or_default(), search))
        .map(|i| {
            let number = crate::shared::formats::js_json::number_text(
                i["number"].as_f64().unwrap_or(f64::NAN),
            );
            let title = format!("#{number} {}", i["title"].as_str().unwrap_or_default());
            let url = format!("https://github.com/{owner}/{name}/issues/{number}");
            child(
                format!("issue:{owner}/{name}#{number}"),
                "issue",
                &title,
                url,
                false,
                true,
            )
        })
        .collect();
    let next = (found.len() == PAGE_SIZE)
        .then(|| crate::shared::formats::js_json::number_text(page + 1.0));
    Page::more(children, next)
}

/// `githubTree`.
pub fn tree(
    src: &Sources,
    node: Option<&str>,
    cursor: Option<&str>,
    search: Option<&str>,
) -> Got<Page> {
    if let Some(node) = node {
        let name = node.strip_prefix("repo:").unwrap_or_default();
        if !crate::tickets::github::is_repo_name(name) {
            let message =
                format!("{node} is not a GitHub node: take ids from mesa sources browse github");
            return Some(Err(usage(message)));
        }
        return issues(src, name, cursor, search);
    }
    let repos = got!(crate::tickets::github::github_repos(src));
    let children = repos
        .iter()
        .filter(|r| holds(r["fullName"].as_str().unwrap_or_default(), search))
        .map(|r| {
            let full = r["fullName"].as_str().unwrap_or_default();
            let url = r["url"].as_str().unwrap_or_default().to_owned();
            child(format!("repo:{full}"), "repo", full, url, true, false)
        })
        .collect::<Vec<Value>>();
    Page::whole(children)
}
