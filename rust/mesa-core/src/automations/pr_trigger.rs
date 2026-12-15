//! `when: pr` rules: each project's open pull requests read from its forge (GitHub with gh,
//! Bitbucket Cloud with twg, as `mesa prs` finds it from `origin`), flattened to events with ids,
//! and a rule's new events since its baseline. A fork's pull request is never read.

use std::collections::HashSet;
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::pr_events::scan::{FAILED, link_or, view_of};

/// The events a `pr` rule can name.
pub const PR_EVENTS: &[&str] = &["opened", "check-failed", "review", "comment"];

/// One project's forge for this tick: its state, as `automations status` reports it under
/// `forges`, and its open pull requests' events when it read.
pub struct Forge {
    pub project: String,
    pub state: Value,
    pub events: Option<Vec<Value>>,
}

/// The forge of each project an enabled `pr` rule names, read once per tick; `None` when the
/// registry does not read.
pub fn forges(call: &Call, enabled: &[&Value]) -> Option<Vec<Forge>> {
    let mut projects: Vec<&str> = Vec::new();
    for rule in enabled.iter().filter(|r| r["when"] == "pr") {
        let project = rule["project"].as_str()?;
        if !projects.contains(&project) {
            projects.push(project);
        }
    }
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
                let (state, events) = read(path);
                Forge {
                    project: project.to_owned(),
                    state,
                    events,
                }
            })
            .collect(),
    )
}

/// One project's forge state and, when its CLI is ready and answers, its events.
fn read(path: Option<&str>) -> (Value, Option<Vec<Value>>) {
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
    match read {
        Ok(events) => (state, Some(events)),
        Err(reason) => {
            state["state"] = json!("unavailable");
            state["reason"] = json!(reason);
            (state, None)
        }
    }
}

/// gh's open pull requests with their checks, reviews and comments, in one call.
fn github(repo: &str) -> Result<Vec<Value>, &'static str> {
    const FIELDS: &str = "number,url,isCrossRepository,statusCheckRollup,reviews,comments";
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
        if pr["isCrossRepository"] != false {
            continue;
        }
        let n = pr["number"].as_f64().ok_or("invalid-data")?;
        let url = pr["url"]
            .as_str()
            .filter(|u| crate::prs::list::https_url(u));
        let url = json!(url.ok_or("invalid-data")?);
        let (checks, reviews, comments) = view_of(pr).ok_or("invalid-data")?;
        events.push(event("opened", n, String::new(), url.clone()));
        for c in checks
            .iter()
            .filter(|c| FAILED.contains(&c.outcome.as_str()))
        {
            let Some(at) = c.at.as_ref().filter(|at| !at.is_empty()) else {
                continue;
            };
            let link = link_or(c.url.as_ref(), &url);
            events.push(event("check-failed", n, format!("{}:{at}", c.name), link));
        }
        for r in &reviews {
            events.push(event("review", n, r.id.clone(), url.clone()));
        }
        for c in &comments {
            let link = link_or(c.url.as_ref(), &url);
            events.push(event("comment", n, c.id.clone(), link));
        }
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
    let link = |v: &Value| link_or(v.as_str().map(str::to_owned).as_ref(), &url);
    let mut events = vec![event("opened", n, String::new(), url.clone())];
    for s in pr["_statuses"].as_array().into_iter().flatten() {
        if s["state"] != "FAILED" {
            continue;
        }
        let name = s["key"].as_str().or(s["name"].as_str()).unwrap_or("status");
        let at = s["updated_on"]
            .as_str()
            .or(s["created_on"].as_str())
            .unwrap_or_default();
        events.push(event(
            "check-failed",
            n,
            format!("{name}:{at}"),
            link(&s["url"]),
        ));
    }
    for p in pr["participants"].as_array().into_iter().flatten() {
        let verdict = if p["approved"] == true {
            "approved"
        } else if p["state"] == "changes_requested" {
            "changes"
        } else {
            continue;
        };
        // A participant whose user does not read is skipped, not the whole forge.
        let Some(who) = crate::prs::bitbucket::user(&p["user"]) else {
            continue;
        };
        let on = p["participated_on"].as_str().unwrap_or_default();
        events.push(event(
            "review",
            n,
            format!("{who}:{verdict}:{on}"),
            url.clone(),
        ));
    }
    for c in pr["_comments"].as_array().into_iter().flatten() {
        if c["deleted"] == true || c["pending"] == true {
            continue;
        }
        let id = crate::shared::js_json::number_text(c["id"].as_f64()?);
        events.push(event("comment", n, id, link(&c["links"]["html"]["href"])));
    }
    Some(events)
}

/// An event on pull request `n`, its id `<kind>:<n>[:<what>]`.
fn event(kind: &str, number: f64, what: String, url: Value) -> Value {
    let n = crate::shared::js_json::number_text(number);
    let id = match what.is_empty() {
        true => format!("{kind}:{n}"),
        false => format!("{kind}:{n}:{what}"),
    };
    json!({"event": kind, "id": id, "pr": crate::shared::js_json::number(number), "url": url})
}

/// A `pr` rule's triggers: with no baseline under `key` yet, the events of its kind are only
/// recorded; after that each new one triggers once. Kept as `<key>:<id>`, the ids of pull
/// requests no longer open dropped. shortcut: an open pull request past gh's 100 or twg's 50 drops
/// out of the read and its events fire again if it comes back; page the reads if a project gets there.
pub fn triggers(
    observations: &mut Map<String, Value>,
    rule: &Value,
    key: &str,
    events: &[Value],
    at: &str,
) -> Vec<Value> {
    let prefix = format!("{key}:");
    let baseline = observations.contains_key(key);
    let seen: HashSet<String> = observations
        .keys()
        .filter_map(|k| k.strip_prefix(&prefix).map(str::to_owned))
        .collect();
    observations.retain(|k, _| !k.starts_with(&prefix));
    observations.insert(key.to_owned(), json!("pr"));
    let mut triggers = Vec::new();
    for e in events.iter().filter(|e| e["event"] == rule["pr"]) {
        let id = e["id"].as_str().unwrap_or_default();
        observations.insert(format!("{prefix}{id}"), json!("seen"));
        if baseline && !seen.contains(id) {
            triggers.push(json!({"kind": "pr", "at": at, "value": id, "pr": e["pr"], "event": e["event"], "url": e["url"]}));
        }
    }
    triggers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_baseline_first_then_each_new_event_once() {
        let rule = json!({"pr": "comment"});
        let url = json!("https://github.com/acme/web/pull/7");
        let one = vec![
            event("opened", 7.0, String::new(), url.clone()),
            event("comment", 7.0, "c1".into(), url.clone()),
        ];
        let mut seen = Map::new();
        assert!(triggers(&mut seen, &rule, "k", &one, "T").is_empty());
        let mut two = one.clone();
        two.push(event("comment", 7.0, "c2".into(), url.clone()));
        let fired = triggers(&mut seen, &rule, "k", &two, "T");
        assert_eq!(
            fired,
            vec![
                json!({"kind": "pr", "at": "T", "value": "comment:7:c2", "pr": 7, "event": "comment", "url": url})
            ]
        );
        assert!(triggers(&mut seen, &rule, "k", &two, "T").is_empty());
        assert_eq!(seen.len(), 3);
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
