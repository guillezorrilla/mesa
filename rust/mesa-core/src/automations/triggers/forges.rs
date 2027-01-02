//! The forges `pr` rules read: each project's open pull requests read from its forge (GitHub
//! with gh, Bitbucket Cloud with twg, as `mesa prs` finds it from `origin`), flattened to events
//! with ids, and to the comments that can ask a bot. A fork's pull request has no events, but the
//! person can ask about it.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::automations::triggers::landed;
use crate::automations::triggers::limits;
use crate::automations::triggers::project_read::ProjectRead;
use crate::cli::dispatch::Call;
use crate::pr_events::scan::{Check, FAILED, authored, link_or, view_of};
use crate::prs::list::pr::Listed;
use crate::prs::reach::bitbucket::{BATCH, Batch, batch, open_ids, twg, unread};
use crate::tickets::remarks::{Comment, Person, ms, person};

/// One project's forge for this tick: its state, as `automations status` reports it under
/// `forges`, and its provider with its open pull requests when it read.
pub type Forge = ProjectRead<(String, Pulls)>;

/// What a project's open pull requests hold for a tick.
#[derive(Default)]
pub struct Pulls {
    pub events: Vec<Value>,
    pub comments: Vec<PrComment>,
    /// The events of their own read that did not read, each with why: their rules wait, and only theirs.
    pub unread: Map<String, Value>,
}

/// A comment, and the pull request it is on.
pub struct PrComment {
    pub number: f64,
    pub url: String,
    pub comment: Comment,
}

/// The forge of each project an enabled `pr` rule or a bot's asks name, read once per tick; `None` when the
/// registry does not read.
pub fn forges(call: &Call, enabled: &[&Value]) -> Option<Vec<Forge>> {
    let projects = crate::automations::rules::projects_of(enabled, &["pr", "asked"]);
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
                let has = |key: &str, value: &str| {
                    let mut rules = enabled.iter();
                    rules.any(|r| r[key] == value && r["project"] == project)
                };
                let (state, read) =
                    read(call, path, has("when", "asked"), &|event| has("pr", event));
                Forge {
                    project,
                    state,
                    read,
                }
            })
            .collect(),
    )
}

/// The forge and the repository of the project at `path`, from its `origin`.
pub(crate) fn forge_of(path: Option<&str>) -> Option<(&'static str, String)> {
    let remote = crate::git::command::git(path?, &["remote", "get-url", "origin"])?.ok()?;
    crate::prs::reach::provider::provider_of(&remote)
}

/// One project's forge state and, when its CLI is ready and answers, its pull requests: with the
/// comments of those `asked` about, and the events that take a read of their own when a rule `waits` for
/// them: the reviews asked of me, Bitbucket's conflicts, the merges and the releases.
fn read(
    call: &Call,
    path: Option<&str>,
    asked: bool,
    waits: &dyn Fn(&str) -> bool,
) -> (Value, Option<(String, Pulls)>) {
    let Some((provider, repo)) = forge_of(path) else {
        return (json!({"provider": null, "state": "no-forge"}), None);
    };
    let cli = crate::prs::reach::provider::cli_of(provider).0;
    let probe = crate::prs::reach::provider::probe(provider);
    let mut state = json!({"provider": provider, "cli": cli, "state": probe["state"]});
    if probe["state"] != "ready" {
        return (state, None);
    }
    let read = if provider == "github" {
        github(&repo)
    } else {
        bitbucket(&repo, asked)
    };
    let read = read.and_then(|mut pulls| {
        if waits("review-asked") {
            let asked = review_asked(provider, &repo, &pulls.events)?;
            pulls.events.extend(asked);
        }
        for what in ["conflicted", "merged", "released"] {
            // GitHub's list says itself which conflict.
            if !waits(what) || (what == "conflicted" && provider == "github") {
                continue;
            }
            let read = match what {
                "conflicted" => conflicted_on_bitbucket(call, &repo, &pulls.events),
                "merged" => landed::merged(provider, &repo),
                _ => landed::released(provider, &repo, path.unwrap_or_default()),
            };
            match read {
                Ok(events) => pulls.events.extend(events),
                Err(why) => {
                    pulls.unread.insert(what.to_owned(), json!(why));
                }
            }
        }
        Ok(pulls)
    });
    match read {
        Ok(pulls) => {
            if !pulls.unread.is_empty() {
                state["unread"] = json!(pulls.unread);
            }
            (state, Some((provider.to_owned(), pulls)))
        }
        Err(reason) => {
            state["state"] = json!("unavailable");
            state["reason"] = json!(reason);
            (state, None)
        }
    }
}

/// Each pull request of `opened` that waits for my first review, as `mesa prs` puts it in need.
fn review_asked(provider: &str, repo: &str, opened: &[Value]) -> Result<Vec<Value>, &'static str> {
    let read = crate::prs::list::read(provider, repo);
    let Listed { me, prs, missing } = read.ok_or("timeout")?.map_err(|(reason, _)| reason)?;
    // One that is missing, or whose comments are, would be new again at the next tick.
    if !missing.is_empty() || prs.iter().any(|pr| pr.facts.no_comments) {
        return Err("failed");
    }
    let waits = |n: &Value| {
        let pr = prs.iter().find(|pr| pr.number.as_f64() == n.as_f64());
        pr.and_then(|pr| crate::prs::queue::bucket::bucket(pr, &me))
            .is_some_and(|(bucket, _)| bucket == "need")
    };
    Ok(opened
        .iter()
        .filter(|e| e["event"] == "opened" && waits(&e["pr"]))
        .map(|e| renamed(e, "review-asked"))
        .collect())
}

/// The event `kind` of the pull request that `opened` is of.
fn renamed(opened: &Value, kind: &str) -> Value {
    let mut e = opened.clone();
    e["event"] = json!(kind);
    let id = e["id"].as_str().unwrap_or_default();
    e["id"] = json!(id.replacen("opened", kind, 1));
    e
}

/// The event of the pull request that `opened` is of when it `conflicts`, or when its host does not know
/// yet: that one is `unsure`, and starts nothing.
fn conflicted(opened: &Value, conflicts: Option<bool>) -> Option<Value> {
    if conflicts == Some(false) {
        return None;
    }
    let mut e = renamed(opened, "conflicted");
    if conflicts.is_none() {
        e["unsure"] = json!(true);
    }
    Some(e)
}

/// The conflicts among the pull requests of `events`, each asked of Bitbucket by itself.
fn conflicted_on_bitbucket(
    call: &Call,
    repo: &str,
    events: &[Value],
) -> Result<Vec<Value>, &'static str> {
    let known = crate::prs::list::conflicts(call, repo)?;
    let of = |e: &Value| known.iter().find(|(n, _)| e["pr"].as_f64() == Some(*n));
    let opened = events.iter().filter(|e| e["event"] == "opened");
    Ok(opened
        .filter_map(|e| conflicted(e, of(e).map(|(_, conflicts)| *conflicts)))
        .collect())
}

/// How long a pull request with no check stays quiet before that reads as a project with none.
const NO_CHECKS_MS: i64 = 5 * 60_000;

/// Whether a pull request with no check, last changed at `updated`, has had the time to start one.
pub(crate) fn checkless(updated: &str) -> bool {
    let at = crate::shared::formats::schema::iso_offset_ms(updated);
    at.is_none_or(|at| crate::shared::state::now_ms() - at > NO_CHECKS_MS)
}

/// The event of a pull request whose checks all passed at the commit `head`.
fn checks_passed(on: &PrRef, head: &Value) -> Value {
    let head = head.as_str().unwrap_or_default().to_owned();
    event("checks-passed", on, head, on.url.clone()).into()
}

/// The outcomes of a GitHub check that passed.
pub(super) const PASSED: [&str; 3] = ["SUCCESS", "NEUTRAL", "SKIPPED"];

/// What gh reads of a pull request for its events.
pub(super) const FIELDS: &str = "number,url,headRefName,headRefOid,updatedAt,isCrossRepository,statusCheckRollup,reviews,comments";

/// gh's open pull requests with their checks, reviews and comments, in one call.
fn github(repo: &str) -> Result<Pulls, &'static str> {
    let fields = format!("{FIELDS},mergeable,author,labels,baseRefName");
    let args = [
        "pr", "list", "-R", repo, "--state", "open", "--limit", "100", "--json", &fields,
    ];
    let ran = crate::code::programs::gh(repo, &args, 30).ok_or("timeout")?;
    let raw = crate::prs::reach::failure::json_of(ran).map_err(|(reason, _)| reason)?;
    let mut pulls = Pulls::default();
    for pr in raw.as_array().ok_or("invalid-data")? {
        let mut events = github_events(pr)?;
        let conflicts = match pr["mergeable"].as_str() {
            Some("CONFLICTING") => Some(true),
            Some("MERGEABLE") => Some(false),
            _ => None,
        };
        let conflict = events
            .first()
            .and_then(|opened| conflicted(opened, conflicts));
        events.extend(conflict);
        pulls.events.extend(limited(events, "github", pr));
        let comments = pr["comments"].as_array().into_iter().flatten();
        let said = comments.filter_map(github_comment);
        pulls
            .comments
            .extend(said.filter_map(|c| on_pr(pr, "number", pr["url"].as_str()?, c)));
    }
    Ok(pulls)
}

/// `events` of `pr`, each with what a rule can limit it by.
fn limited(mut events: Vec<Value>, provider: &str, pr: &Value) -> Vec<Value> {
    let pull = limits::facts(provider, pr);
    for e in &mut events {
        e["pull"] = pull.clone();
    }
    events
}

/// `comment` on the pull request `pr`, whose number is its `number`.
fn on_pr(pr: &Value, number: &str, url: &str, mut comment: Comment) -> Option<PrComment> {
    let https = crate::shared::formats::https_url::https_url;
    if !https(&comment.url) {
        comment.url = url.to_owned();
    }
    https(url).then_some(())?;
    Some(PrComment {
        number: pr[number].as_f64()?,
        url: url.to_owned(),
        comment,
    })
}

/// A comment as gh gives it; none for one whose account is gone.
fn github_comment(c: &Value) -> Option<Comment> {
    let login = c["author"]["login"].as_str()?;
    Some(Comment {
        id: c["id"].as_str()?.to_owned(),
        at: ms(&c["createdAt"])?,
        url: c["url"].as_str().unwrap_or_default().to_owned(),
        text: c["body"].as_str()?.to_owned(),
        by: Person {
            mine: c["viewerDidAuthor"] == true,
            ..person("", login, &c["author"]["login"], &[])
        },
    })
}

/// One GitHub pull request's events; none for a fork's.
fn github_events(pr: &Value) -> Result<Vec<Value>, &'static str> {
    if pr["isCrossRepository"] != false {
        return Ok(Vec::new());
    }
    events_on_github(pr)
}

/// The events of a GitHub pull request, its authors' text only when trusted.
pub(super) fn events_on_github(pr: &Value) -> Result<Vec<Value>, &'static str> {
    let mut events = Vec::new();
    let n = pr["number"].as_f64().ok_or("invalid-data")?;
    let url = pr["url"]
        .as_str()
        .filter(|u| crate::shared::formats::https_url::https_url(u));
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
    let passed = |c: &Check| PASSED.contains(&c.outcome.as_str());
    if checks.iter().all(passed)
        && (!checks.is_empty() || checkless(pr["updatedAt"].as_str().unwrap_or_default()))
    {
        events.push(checks_passed(&on, &pr["headRefOid"]));
    }
    Ok(events)
}

/// twg's open pull requests (50 at most), then each with its comments and build statuses; who the
/// person is there too when they can ask.
fn bitbucket(repo: &str, asked: bool) -> Result<Pulls, &'static str> {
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
    let me = match asked {
        true => Some(crate::prs::reach::bitbucket::me(repo).map_err(|(reason, _)| reason)?),
        false => None,
    };
    let ids = open_ids(&twg(&query).map_err(|(reason, _)| reason)?).ok_or("invalid-data")?;
    let mut pulls = Pulls::default();
    for some in ids.chunks(BATCH) {
        let read = batch(repo, some).ok_or("timeout")?;
        let Batch { prs, missing, .. } = read.map_err(|(reason, _)| reason)?;
        // Events that are missing now would be new again at the next tick, so the baseline is kept.
        // shortcut: one that never reads keeps its project's rules quiet; keep a baseline for each
        // pull request when that happens.
        if !missing.is_empty() || prs.iter().any(misses_a_part) {
            return Err("failed");
        }
        for pr in &prs {
            let events = bitbucket_events(pr).ok_or("invalid-data")?;
            pulls.events.extend(limited(events, "bitbucket", pr));
            let Some(me) = &me else { continue };
            let url = pr["links"]["html"]["href"].as_str().unwrap_or_default();
            let comments = pr["_comments"].as_array().into_iter().flatten();
            let said = comments.filter_map(|c| bitbucket_comment(c, me));
            pulls
                .comments
                .extend(said.filter_map(|c| on_pr(pr, "id", url, c)));
        }
    }
    Ok(pulls)
}

/// Whether `twg` could not read what the events of `pr` are made of.
pub(super) fn misses_a_part(pr: &Value) -> bool {
    let parts = ["pull request comments", "pull request statuses"];
    parts.iter().any(|part| unread(pr, part))
}

/// A comment as twg gives it, of the signed-in account `me` or another.
fn bitbucket_comment(c: &Value, me: &str) -> Option<Comment> {
    if c["deleted"] == true || c["pending"] == true {
        return None;
    }
    let user = &c["user"];
    Some(Comment {
        id: crate::shared::formats::js_json::number_text(c["id"].as_f64()?),
        at: ms(&c["created_on"])?,
        url: c["links"]["html"]["href"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        text: c["content"]["raw"].as_str()?.to_owned(),
        by: person(me, user["account_id"].as_str()?, &user["display_name"], &[]),
    })
}

/// Whether the Bitbucket pull request `pr` comes from a fork.
pub(super) fn from_bitbucket_fork(pr: &Value) -> bool {
    let repo = |side: &str| pr[side]["repository"]["full_name"].as_str();
    matches!((repo("source"), repo("destination")), (Some(from), Some(to)) if from != to)
}

/// One Bitbucket pull request's events; none for a fork's.
fn bitbucket_events(pr: &Value) -> Option<Vec<Value>> {
    if from_bitbucket_fork(pr) {
        return Some(Vec::new());
    }
    events_on_bitbucket(pr)
}

/// The events of a Bitbucket pull request.
pub(super) fn events_on_bitbucket(pr: &Value) -> Option<Vec<Value>> {
    let n = pr["id"].as_f64()?;
    let url = pr["links"]["html"]["href"].as_str()?;
    if !crate::shared::formats::https_url::https_url(url) {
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
            json!(crate::shared::text::untrusted::short(name, 160)?),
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
        let Some(who) = crate::prs::reach::fields::user(&p["user"]) else {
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
        let id = crate::shared::formats::js_json::number_text(c["id"].as_f64()?);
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
        let name = crate::shared::text::untrusted::short(name, 160)?;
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
    let n = crate::shared::formats::js_json::number_text(on.number);
    let id = match what.is_empty() {
        true => format!("{kind}:{n}"),
        false => format!("{kind}:{n}:{what}"),
    };
    let mut e = Map::new();
    e.insert("event".into(), json!(kind));
    e.insert("id".into(), json!(id));
    e.insert(
        "pr".into(),
        crate::shared::formats::js_json::number(on.number),
    );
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
