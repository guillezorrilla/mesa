//! What landed on a project's forge, for the `pr` rules that wait for it: the pull requests merged in the
//! last days and the tags there are. Neither is among the open pull requests `forges` lists.

use serde_json::{Value, json};

use crate::automations::triggers::forges::{PrRef, event};
use crate::automations::triggers::limits;
use crate::prs::reach::bitbucket::twg;
use crate::prs::reach::github::{at, gh_graphql, nodes, repo_vars};
use crate::shared::formats::https_url::https_url;
use crate::shared::formats::schema::iso_offset_ms;

/// How long a merge stays news: one the Mac slept through for longer starts nothing.
const DAYS: i64 = 7;

/// Whether a merge at `at` is still news.
pub(super) fn recent(at: &str) -> bool {
    let since = crate::shared::state::now_ms() - DAYS * 86_400_000;
    iso_offset_ms(at).is_some_and(|at| at >= since)
}

/// A `merged` event for each pull request of `repo` merged in the last days, a fork's too: its change is in
/// the project now. It names no branch, as that one is done with.
/// shortcut: the 100 pull requests changed last; page the read if a project merges more between two ticks.
pub(super) fn merged(provider: &str, repo: &str) -> Result<Vec<Value>, &'static str> {
    const MERGED: &str = "query($owner: String!, $name: String!) { repository(owner: $owner, name: $name) { pullRequests(states: MERGED, first: 100, orderBy: {field: UPDATED_AT, direction: DESC}) { nodes { number url mergedAt baseRefName author { login } labels(first: 50) { nodes { name } } } } } }";
    let why = |(reason, _)| reason;
    let (raw, [number, url, into, when]) = if provider == "github" {
        let (owner, name) = repo_vars(repo);
        let raw = gh_graphql(repo, MERGED, &[("owner", owner), ("name", name)], &[]);
        let raw = raw.map_err(why)?;
        let found = nodes(at(&raw, &["repository", "pullRequests"]).map_err(why)?);
        let found = found.cloned().map(Value::Array);
        (found, ["/number", "/url", "/baseRefName", "/mergedAt"])
    } else {
        let days = format!("{DAYS}d");
        let query = ["bitbucket", "pull-requests", "query", "--repo", repo];
        let which = ["--state", "MERGED", "--merged-since", &days];
        let raw = twg(&[&query[..], &which, &["--limit", "100"]].concat()).map_err(why)?;
        // twg wraps the list once there is more of it.
        let found = raw.get("values").unwrap_or(&raw).clone();
        let keys = [
            "/id",
            "/links/html/href",
            "/destination/branch/name",
            "/merged_on",
        ];
        (Some(found), keys)
    };
    let raw = raw.ok_or("invalid-data")?;
    let mut events = Vec::new();
    for pr in raw.as_array().ok_or("invalid-data")? {
        let text = |key: &str| pr.pointer(key).and_then(Value::as_str);
        let number = pr.pointer(number).and_then(Value::as_f64);
        let (Some(number), Some(when), Some(url)) = (number, text(when), text(url)) else {
            return Err("invalid-data");
        };
        if !recent(when) || !https_url(url) {
            continue;
        }
        let url = json!(url);
        let on = PrRef {
            number,
            url: &url,
            branch: "",
        };
        let mut e = event("merged", &on, String::new(), url.clone());
        e.insert("when".into(), json!(when));
        e.insert("pull".into(), limits::facts(provider, pr));
        if let Some(into) = text(into).and_then(|b| crate::shared::text::untrusted::short(b, 160)) {
            e.insert("into".into(), json!(into));
        }
        events.push(e.into());
    }
    Ok(events)
}

/// A `released` event for each tag on the origin of the project at `path`, `repo` at its forge: a
/// release there has a tag, and a tag alone counts as one.
pub(super) fn released(provider: &str, repo: &str, path: &str) -> Result<Vec<Value>, &'static str> {
    let tags = crate::code::tags(path).ok_or("git-tags")?;
    let page = match provider {
        "github" => format!("https://github.com/{repo}/releases/tag"),
        _ => format!("https://bitbucket.org/{repo}/commits/tag"),
    };
    let page = url::Url::parse(&page).map_err(|_| "invalid-data")?;
    let event = |tag: String| {
        let mut url = page.clone();
        if let Ok(mut path) = url.path_segments_mut() {
            path.push(&tag);
        }
        json!({"event": "released", "id": format!("released:{tag}"), "tag": tag, "url": url.as_str()})
    };
    Ok(tags.into_iter().map(event).collect())
}
