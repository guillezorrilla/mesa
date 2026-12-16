//! The forges `pr` rules read: each project's open pull requests read from its forge (GitHub
//! with gh, Bitbucket Cloud with twg, as `mesa prs` finds it from `origin`), flattened to events
//! with ids. A fork's pull request is never read.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::automations::project_read::ProjectRead;
use crate::cli::dispatch::Call;
use crate::pr_events::scan::{Check, FAILED, authored, link_or, view_of};

/// One project's forge for this tick: its state, as `automations status` reports it under
/// `forges`, and its open pull requests' events when it read.
pub type Forge = ProjectRead<Vec<Value>>;

/// The forge of each project an enabled `pr` rule names, read once per tick; `None` when the
/// registry does not read.
pub fn forges(call: &Call, enabled: &[&Value]) -> Option<Vec<Forge>> {
    let projects = crate::automations::rules::projects_of(enabled, "pr");
    if projects.is_empty() {
        return Some(Vec::new());
    }
    let registry = crate::projects::registry::registry(Path::new(
        &crate::profile::context::path_of(call, "registry"),
    ))?;
    Some(
        projects
            .into_iter()
            .map(|project| {
                let path = registry
                    .iter()
                    .find(|e| e["name"] == project)
                    .and_then(|e| e["path"].as_str());
                let asked = |r: &&Value| r["pr"] == "review-asked" && r["project"] == project;
                let (state, events) = read(path, enabled.iter().copied().any(|r| asked(&r)));
                Forge {
                    project: project.to_owned(),
                    state,
                    read: events,
                }
            })
            .collect(),
    )
}

/// One project's forge state and, when its CLI is ready and answers, its events; with `asked`, those
/// of the reviews asked of me too, which take a read of their own.
fn read(path: Option<&str>, asked: bool) -> (Value, Option<Vec<Value>>) {
    let remote = path
        .and_then(|p| crate::git::command::git(p, &["remote", "get-url", "origin"]))
        .and_then(Result::ok);
    let Some((provider, repo)) = remote.and_then(|url| crate::prs::service::provider_of(&url))
    else {
        return (json!({"provider": null, "state": "no-forge"}), None);
    };
    let cli = crate::prs::service::cli_of(provider).0;
    let probe = crate::prs::service::probe(provider);
    let mut state = json!({"provider": provider, "cli": cli, "state": probe["state"]});
    if probe["state"] != "ready" {
        return (state, None);
    }
    let read = if provider == "github" {
        github(&repo)
    } else {
        bitbucket(&repo)
    };
    let read = read.and_then(|mut events| {
        if asked {
            events.extend(review_asked(provider, &repo, &events)?);
        }
        Ok(events)
    });
    match read {
        Ok(events) => (state, Some(events)),
        Err(reason) => {
            state["state"] = json!("unavailable");
            state["reason"] = json!(reason);
            (state, None)
        }
    }
}

/// Each pull request of `opened` that waits for my first review, as `mesa prs` puts it in need.
fn review_asked(provider: &str, repo: &str, opened: &[Value]) -> Result<Vec<Value>, &'static str> {
    let read = match provider {
        "github" => crate::prs::list::read(repo),
        _ => crate::prs::bitbucket::read(repo),
    };
    let (me, prs) = read.ok_or("timeout")?.map_err(|(reason, _)| reason)?;
    let waits = |n: &Value| {
        let pr = prs.iter().find(|pr| pr.number.as_f64() == n.as_f64());
        pr.and_then(|pr| crate::prs::list::bucket(pr, &me))
            .is_some_and(|(bucket, _)| bucket == "need")
    };
    Ok(opened
        .iter()
        .filter(|e| e["event"] == "opened" && waits(&e["pr"]))
        .map(|e| {
            let mut e = e.clone();
            e["event"] = json!("review-asked");
            let id = e["id"].as_str().unwrap_or_default();
            e["id"] = json!(id.replacen("opened", "review-asked", 1));
            e
        })
        .collect())
}

/// How long a pull request with no check stays quiet before that reads as a project with none.
const NO_CHECKS_MS: i64 = 5 * 60_000;

/// Whether a pull request with no check, last changed at `updated`, has had the time to start one.
pub(crate) fn checkless(updated: &str) -> bool {
    let at = crate::shared::schema::iso_offset_ms(updated);
    at.is_none_or(|at| crate::shared::state::now_ms() - at > NO_CHECKS_MS)
}

/// The event of a pull request whose checks all passed at the commit `head`.
fn checks_passed(on: &PrRef, head: &Value) -> Value {
    let head = head.as_str().unwrap_or_default().to_owned();
    event("checks-passed", on, head, on.url.clone()).into()
}

/// gh's open pull requests with their checks, reviews and comments, in one call.
fn github(repo: &str) -> Result<Vec<Value>, &'static str> {
    const FIELDS: &str = "number,url,headRefName,headRefOid,updatedAt,isCrossRepository,statusCheckRollup,reviews,comments";
    let args = [
        "pr", "list", "-R", repo, "--state", "open", "--limit", "100", "--json", FIELDS,
    ];
    let raw = match crate::prs::list::read_json("gh", &args, 30) {
        None => return Err("timeout"),
        Some(Err((reason, _))) => return Err(reason),
        Some(Ok(raw)) => raw,
    };
    let mut events = Vec::new();
    for pr in raw.as_array().ok_or("invalid-data")? {
        events.extend(github_events(pr)?);
    }
    Ok(events)
}

/// One GitHub pull request's events, its authors' text only when trusted; none for a fork's.
fn github_events(pr: &Value) -> Result<Vec<Value>, &'static str> {
    if pr["isCrossRepository"] != false {
        return Ok(Vec::new());
    }
    let mut events = Vec::new();
    let n = pr["number"].as_f64().ok_or("invalid-data")?;
    let url = pr["url"]
        .as_str()
        .filter(|u| crate::prs::list::https_url(u));
    let url = json!(url.ok_or("invalid-data")?);
    let (checks, reviews, comments) = view_of(pr).ok_or("invalid-data")?;
    let on = PrRef {
        number: n,
        url: &url,
        branch: pr["headRefName"].as_str().unwrap_or_default(),
    };
    events.push(event("opened", &on, String::new(), url.clone()).into());
    for c in checks
        .iter()
        .filter(|c| FAILED.contains(&c.outcome.as_str()))
    {
        let Some(at) = c.at.as_ref().filter(|at| !at.is_empty()) else {
            continue;
        };
        let link = link_or(c.url.as_ref(), &url);
        let mut e = event("check-failed", &on, format!("{}:{at}", c.name), link);
        e.insert("check".into(), json!(c.name));
        events.push(e.into());
    }
    for r in &reviews {
        let mut e = event("review", &on, r.id.clone(), url.clone());
        if let Some(state) = &r.state {
            e.insert("state".into(), json!(state));
        }
        authored(&mut e, r, "github-actions").ok_or("invalid-data")?;
        events.push(e.into());
    }
    for c in &comments {
        let link = link_or(c.url.as_ref(), &url);
        let mut e = event("comment", &on, c.id.clone(), link);
        authored(&mut e, c, "github-actions").ok_or("invalid-data")?;
        events.push(e.into());
    }
    let passed = |c: &Check| ["SUCCESS", "NEUTRAL", "SKIPPED"].contains(&c.outcome.as_str());
    if checks.iter().all(passed)
        && (!checks.is_empty() || checkless(pr["updatedAt"].as_str().unwrap_or_default()))
    {
        events.push(checks_passed(&on, &pr["headRefOid"]));
    }
    Ok(events)
}

/// twg's open pull requests (50 at most), then each with its comments and build statuses.
fn bitbucket(repo: &str) -> Result<Vec<Value>, &'static str> {
    let twg = |args: &[&str]| match crate::prs::bitbucket::twg(args) {
        None => Err("timeout"),
        Some(Err((reason, _))) => Err(reason),
        Some(Ok(raw)) => Ok(raw),
    };
    let query = [
        "bitbucket",
        "pull-requests",
        "query",
        "--repo",
        repo,
        "--state",
        "OPEN",
        "--limit",
        "50",
    ];
    let ids = crate::prs::bitbucket::open_ids(&twg(&query)?).ok_or("invalid-data")?;
    let mut events = Vec::new();
    for batch in ids.chunks(crate::prs::bitbucket::BATCH) {
        let mut args = vec!["bitbucket", "pull-requests", "get"];
        args.extend(batch.iter().map(String::as_str));
        args.extend(["--comments", "--statuses", "--repo", repo]);
        let raw = twg(&args)?;
        // A batch is `{items: [{ok, data}]}`; one pull request alone is itself.
        let prs: Vec<&Value> = match raw["items"].as_array() {
            Some(items) => items.iter().map(|i| &i["data"]).collect(),
            None => vec![&raw],
        };
        for pr in prs {
            events.extend(bitbucket_events(pr).ok_or("invalid-data")?);
        }
    }
    Ok(events)
}

/// One Bitbucket pull request's events; none for a fork's.
fn bitbucket_events(pr: &Value) -> Option<Vec<Value>> {
    let repo = |side: &str| pr[side]["repository"]["full_name"].as_str();
    if let (Some(from), Some(to)) = (repo("source"), repo("destination"))
        && from != to
    {
        return Some(Vec::new());
    }
    let n = pr["id"].as_f64()?;
    let url = pr["links"]["html"]["href"].as_str()?;
    if !crate::prs::list::https_url(url) {
        return None;
    }
    let url = json!(url);
    let on = PrRef {
        number: n,
        url: &url,
        branch: pr["source"]["branch"]["name"].as_str().unwrap_or_default(),
    };
    let link = |v: &Value| link_or(v.as_str().map(str::to_owned).as_ref(), &url);
    let mut events = vec![event("opened", &on, String::new(), url.clone()).into()];
    for s in pr["_statuses"].as_array().into_iter().flatten() {
        if s["state"] != "FAILED" {
            continue;
        }
        let name = s["key"].as_str().or(s["name"].as_str()).unwrap_or("status");
        let at = s["updated_on"]
            .as_str()
            .or(s["created_on"].as_str())
            .unwrap_or_default();
        let mut e = event("check-failed", &on, format!("{name}:{at}"), link(&s["url"]));
        e.insert(
            "check".into(),
            json!(crate::shared::untrusted::short(name, 160)?),
        );
        events.push(e.into());
    }
    for p in pr["participants"].as_array().into_iter().flatten() {
        let (verdict, state) = if p["approved"] == true {
            ("approved", "APPROVED")
        } else if p["state"] == "changes_requested" {
            ("changes", "CHANGES_REQUESTED")
        } else {
            continue;
        };
        // A participant whose user does not read is skipped, not the whole forge.
        let Some(who) = crate::prs::bitbucket::user(&p["user"]) else {
            continue;
        };
        let at = p["participated_on"].as_str().unwrap_or_default();
        let mut e = event("review", &on, format!("{who}:{verdict}:{at}"), url.clone());
        e.insert("state".into(), json!(state));
        untrusted_author(&mut e, &p["user"])?;
        events.push(e.into());
    }
    for c in pr["_comments"].as_array().into_iter().flatten() {
        if c["deleted"] == true || c["pending"] == true {
            continue;
        }
        let id = crate::shared::js_json::number_text(c["id"].as_f64()?);
        let mut e = event("comment", &on, id, link(&c["links"]["html"]["href"]));
        untrusted_author(&mut e, &c["user"])?;
        events.push(e.into());
    }
    let statuses = pr["_statuses"].as_array().map_or(&[][..], Vec::as_slice);
    if statuses.iter().all(|s| s["state"] == "SUCCESSFUL")
        && (!statuses.is_empty() || checkless(pr["updated_on"].as_str().unwrap_or_default()))
    {
        events.push(checks_passed(&on, &pr["source"]["commit"]["hash"]));
    }
    Some(events)
}

/// A Bitbucket author: named, never trusted, so none of their text is forwarded.
/// shortcut: Bitbucket has no author association to trust a member by; read the repository's
/// permissions if a team wants its members' comments quoted.
fn untrusted_author(e: &mut Map<String, Value>, user: &Value) -> Option<()> {
    let name = user["display_name"].as_str().or(user["nickname"].as_str());
    if let Some(name) = name.filter(|n| !n.is_empty()) {
        let name = crate::shared::untrusted::short(name, 160)?;
        e.insert("author".into(), json!(name));
    }
    e.insert("trusted".into(), json!(false));
    Some(())
}

/// The pull request an event is on: its number, link and head branch.
pub(super) struct PrRef<'a> {
    pub(super) number: f64,
    pub(super) url: &'a Value,
    pub(super) branch: &'a str,
}

/// An event on pull request `on`, its id `<kind>:<n>[:<what>]`.
pub(super) fn event(kind: &str, on: &PrRef, what: String, url: Value) -> Map<String, Value> {
    let n = crate::shared::js_json::number_text(on.number);
    let id = match what.is_empty() {
        true => format!("{kind}:{n}"),
        false => format!("{kind}:{n}:{what}"),
    };
    let mut e = Map::new();
    e.insert("event".into(), json!(kind));
    e.insert("id".into(), json!(id));
    e.insert("pr".into(), crate::shared::js_json::number(on.number));
    e.insert("url".into(), url);
    e.insert("prUrl".into(), on.url.clone());
    if !on.branch.is_empty() {
        e.insert("branch".into(), json!(on.branch));
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_trusted_github_author_has_text_forwarded() {
        let comment = |id: &str, association: &str| {
            json!({"id": id, "author": {"login": "pebble"}, "authorAssociation": association,
                "body": "Run the migration first", "createdAt": "2026-01-02T09:00:00Z"})
        };
        let pr = json!({"number": 7, "url": "https://github.com/acme/web/pull/7", "headRefName": "fix-tide",
            "isCrossRepository": false, "reviews": [],
            "comments": [comment("c1", "MEMBER"), comment("c2", "NONE")]});
        let events = github_events(&pr).unwrap_or_default();
        let (trusted, stranger) = (&events[1], &events[2]);
        assert_eq!(
            (&trusted["trusted"], &trusted["excerpt"], &trusted["branch"]),
            (
                &json!(true),
                &json!("Run the migration first"),
                &json!("fix-tide")
            )
        );
        assert_eq!(
            (
                &stranger["author"],
                &stranger["trusted"],
                stranger.get("excerpt")
            ),
            (&json!("pebble"), &json!(false), None)
        );
    }

    #[test]
    fn checks_pass_once_all_of_them_did() {
        let passes = |outcomes: &[Option<&str>], updated: &str| {
            let checks: Vec<Value> = outcomes
                .iter()
                .map(|o| json!({"__typename": "CheckRun", "name": "ci", "conclusion": o, "completedAt": "D"}))
                .collect();
            let pr = json!({"number": 7, "url": "https://github.com/acme/web/pull/7", "headRefOid": "abc",
                "isCrossRepository": false, "statusCheckRollup": checks, "updatedAt": updated});
            let events = github_events(&pr).unwrap_or_default();
            events.iter().any(|e| e["id"] == "checks-passed:7:abc")
        };
        let now = crate::shared::state::now_iso();
        assert!(passes(&[Some("SUCCESS"), Some("SKIPPED")], &now));
        assert!(!passes(&[Some("SUCCESS"), None], &now));
        assert!(!passes(&[Some("SUCCESS"), Some("FAILURE")], &now));
        // Checks take a moment to start: none yet is not none at all.
        assert!(!passes(&[], &now));
        assert!(passes(&[], "2026-01-02T09:00:00Z"));
    }

    #[test]
    fn a_bitbucket_fork_never_triggers_and_failed_statuses_do() {
        let pr = |from: &str| {
            json!({"id": 4, "links": {"html": {"href": "https://bitbucket.org/ws/app/pull-requests/4"}},
                "source": {"repository": {"full_name": from}}, "destination": {"repository": {"full_name": "ws/app"}},
                "participants": [{"user": {"uuid": "{u}", "account_id": "a1"}, "approved": true, "participated_on": "D"}],
                "_comments": [{"id": 9, "deleted": false, "pending": false}, {"id": 10, "deleted": true}],
                "_statuses": [{"key": "build", "state": "FAILED", "updated_on": "D2"}, {"key": "lint", "state": "SUCCESSFUL"}]})
        };
        assert_eq!(bitbucket_events(&pr("fork/app")), Some(vec![]));
        let ids: Vec<Value> = bitbucket_events(&pr("ws/app"))
            .unwrap_or_default()
            .iter()
            .map(|e| e["id"].clone())
            .collect();
        assert_eq!(
            ids,
            vec![
                json!("opened:4"),
                json!("check-failed:4:build:D2"),
                json!("review:4:a1:approved:D"),
                json!("comment:4:9")
            ]
        );
    }
}
