//! One pull request read by its link, also once it is merged or closed: what a one-time wait
//! looks at (bots/waits). A rule reads a project's open ones instead (forges.rs).

use serde_json::Value;

use crate::automations::triggers::forges::{
    FIELDS, PASSED, checkless, events_on_bitbucket, events_on_github, misses_a_part,
};
use crate::bots::asks::mark::is_marked;
use crate::pr_events::scan::view_of;
use crate::prs::reach::bitbucket::{batch, state_of};
use crate::prs::reach::failure::{ReadFailure, json_of};
use crate::prs::reach::github::{gh_graphql, repo_vars};
use crate::shared::formats::js_json::number_text;
use crate::shared::formats::schema::iso_offset_ms;

/// How long the last check must have ended: one that needs another starts some seconds after it.
const SETTLED_MS: i64 = 60_000;

/// Each list of what people said, when each was, and where its words are.
const SAID: [[&str; 3]; 4] = [
    ["reviews", "submittedAt", "/body"],
    ["comments", "createdAt", "/body"],
    ["participants", "participated_on", ""],
    ["_comments", "created_on", "/content/raw"],
];

pub(crate) struct Pull {
    pub number: f64,
    pub url: String,
    /// `open`, `merged` or `closed`.
    pub state: &'static str,
    /// The names of the checks that did not pass on its head, a cancelled one too, once none runs; none while one does.
    pub checks: Option<Vec<String>>,
    github: bool,
    raw: Value,
}

/// The pull request `number` of `repo` at `provider`.
pub(crate) fn read(provider: &str, repo: &str, number: f64) -> Result<Pull, ReadFailure> {
    let n = number_text(number);
    let invalid = || ("invalid-data", None);
    if provider == "github" {
        let fields = format!("{FIELDS},state");
        let args = ["pr", "view", &n, "-R", repo, "--json", &fields];
        let ran = crate::code::programs::gh(repo, &args, 30).ok_or(("timeout", None))?;
        let mut raw = json_of(ran)?;
        said_on_code(repo, number, &mut raw)?;
        return of_github(raw).ok_or_else(invalid);
    }
    let read = batch(repo, &[n]).ok_or(("timeout", None))??;
    let pr = read.prs.into_iter().next().ok_or(("failed", None))?;
    if misses_a_part(&pr) {
        return Err(("failed", None));
    }
    of_bitbucket(pr).ok_or_else(invalid)
}

/// The words of a review that has none of its own: what it says on the code, each comment of it.
const ON_CODE: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { reviews(last: 50) { nodes { id comments(first: 50) { nodes { body } } } } } } }";

/// Gives each review of `raw` with no words those it says on the code, less a bot's: a reply there
/// is a review too. One that only a bot wrote keeps its mark.
fn said_on_code(repo: &str, number: f64, raw: &mut Value) -> Result<(), ReadFailure> {
    let reviews = raw["reviews"].as_array_mut().into_iter().flatten();
    let mut wordless: Vec<&mut Value> = reviews
        .filter(|r| r["state"] == "COMMENTED" && r["body"] == "")
        .collect();
    if wordless.is_empty() {
        return Ok(());
    }
    let (owner, name) = repo_vars(repo);
    let read = gh_graphql(
        repo,
        ON_CODE,
        &[("owner", owner), ("name", name)],
        &[("number", number)],
    )?;
    let nodes = &read["data"]["repository"]["pullRequest"]["reviews"]["nodes"];
    for review in &mut wordless {
        let of = nodes.as_array().into_iter().flatten();
        let Some(node) = of.into_iter().find(|n| n["id"] == review["id"]) else {
            continue;
        };
        let all = node["comments"]["nodes"].as_array().into_iter().flatten();
        let all: Vec<&str> = all.filter_map(|c| c["body"].as_str()).collect();
        let persons: Vec<&str> = all.iter().copied().filter(|b| !is_marked(b)).collect();
        let words = if persons.is_empty() { all } else { persons };
        review["body"] = words.join("\n\n").into();
    }
    Ok(())
}

fn of_github(raw: Value) -> Option<Pull> {
    let (checks, ..) = view_of(&raw)?;
    let runs = |o: &str| ["", "PENDING", "EXPECTED"].contains(&o);
    let all: Vec<_> = checks
        .iter()
        .map(|c| {
            let outcome = c.outcome.as_str();
            let failed = !runs(outcome) && !PASSED.contains(&outcome);
            (c.name.as_str(), runs(outcome), failed, c.at.as_deref())
        })
        .collect();
    Some(Pull {
        number: raw["number"].as_f64()?,
        url: raw["url"].as_str()?.to_owned(),
        state: match raw["state"].as_str()? {
            "OPEN" => "open",
            "MERGED" => "merged",
            _ => "closed",
        },
        checks: finished(&all, &raw["updatedAt"]),
        github: true,
        raw,
    })
}

fn of_bitbucket(raw: Value) -> Option<Pull> {
    let statuses = raw["_statuses"].as_array().into_iter().flatten();
    let all: Vec<_> = statuses
        .map(|s| {
            let (name, at) = (
                s["key"].as_str().or(s["name"].as_str()),
                s["updated_on"].as_str().or(s["created_on"].as_str()),
            );
            let failed = s["state"] == "FAILED" || s["state"] == "STOPPED";
            let runs = !failed && s["state"] != "SUCCESSFUL";
            (name.unwrap_or("status"), runs, failed, at)
        })
        .collect();
    Some(Pull {
        number: raw["id"].as_f64()?,
        url: raw["links"]["html"]["href"].as_str()?.to_owned(),
        state: state_of(raw["state"].as_str()?)?,
        checks: finished(&all, &raw["updated_on"]),
        github: false,
        raw,
    })
}

/// The failed ones of the checks `all`, each `(name, runs, failed, at)`, once all ended.
fn finished(all: &[(&str, bool, bool, Option<&str>)], updated: &Value) -> Option<Vec<String>> {
    if all.is_empty() && !checkless(updated.as_str().unwrap_or_default()) {
        return None;
    }
    let last = all.iter().filter_map(|c| iso_offset_ms(c.3?)).max();
    let settled = last.is_none_or(|at| crate::shared::state::now_ms() - at >= SETTLED_MS);
    if !settled || all.iter().any(|(_, runs, ..)| *runs) {
        return None;
    }
    let failed = all.iter().filter(|(_, _, failed, _)| *failed);
    failed
        .map(|(name, ..)| crate::shared::text::untrusted::short(name, 160))
        .collect()
}

impl Pull {
    /// When the last review or comment on it was written; none when nobody said anything.
    pub(crate) fn last_said(&self) -> Option<i64> {
        let all = SAID.iter().flat_map(|[list, at, _]| {
            let list = self.raw[*list].as_array().into_iter().flatten();
            list.filter_map(|said| iso_offset_ms(said[*at].as_str()?))
        });
        all.max()
    }

    /// The first `review` or `comment` written after `since`, as a rule's event, but for a bot's
    /// own. What a reviewer says on the code is a comment too.
    /// shortcut: Bitbucket dates an approval by its reviewer's last act, so a comment of one who
    /// approved reads as a new approval; keep the verdicts seen if that wakes a bot for nothing.
    pub(crate) fn news(&self, kind: &str, since: Option<i64>) -> Option<Value> {
        let mut raw = self.raw.clone();
        for [list, at, words] in SAID {
            let Some(said) = raw.get_mut(list).and_then(Value::as_array_mut) else {
                continue;
            };
            said.retain(|one| {
                let at = one[at].as_str().and_then(iso_offset_ms);
                let words = one.pointer(words).and_then(Value::as_str);
                at.is_some_and(|at| since.is_none_or(|since| at > since))
                    && !is_marked(words.unwrap_or_default())
            });
        }
        let events = match self.github {
            true => events_on_github(&raw).ok(),
            false => events_on_bitbucket(&raw),
        };
        events?.into_iter().find(|e| {
            e["event"] == kind
                || kind == "comment" && e["event"] == "review" && e["state"] == "COMMENTED"
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const LONG_AGO: &str = "2026-01-02T09:00:00Z";

    fn github(checks: Value, said: [Value; 2]) -> Pull {
        let [reviews, comments] = said;
        of_github(
            json!({"number": 7, "url": "https://github.com/acme/web/pull/7", "state": "OPEN",
            "isCrossRepository": true, "updatedAt": LONG_AGO, "statusCheckRollup": checks,
            "reviews": reviews, "comments": comments}),
        )
        .unwrap()
    }

    #[test]
    fn checks_finish_once_none_runs_and_the_last_ended_a_while_ago() {
        let run = |outcome: Value, at: &str| json!({"__typename": "CheckRun", "name": "ci", "conclusion": outcome, "completedAt": at});
        let of = |checks: Value| github(checks, [json!([]), json!([])]).checks;
        let now = crate::shared::state::now_iso();
        assert_eq!(
            of(json!([
                run(json!("SUCCESS"), LONG_AGO),
                run(json!(null), LONG_AGO)
            ])),
            None
        );
        assert_eq!(of(json!([run(json!("SUCCESS"), &now)])), None);
        assert_eq!(of(json!([run(json!("SUCCESS"), LONG_AGO)])), Some(vec![]));
        assert_eq!(
            of(json!([run(json!("FAILURE"), LONG_AGO)])),
            Some(vec!["ci".to_owned()])
        );
        assert_eq!(
            of(json!([run(json!("CANCELLED"), LONG_AGO)])),
            Some(vec!["ci".to_owned()])
        );
        assert_eq!(of(json!([])), Some(vec![]));
    }

    #[test]
    fn only_what_came_later_and_no_bot_wrote_is_news() {
        let said = |id: &str, at: &str, body: &str| json!({"id": id, "author": {"login": "pebble"}, "authorAssociation": "MEMBER", "body": body, "createdAt": at});
        let review = json!({"id": "r1", "author": {"login": "pebble"}, "state": "COMMENTED", "body": "", "submittedAt": "2026-01-02T12:00:00Z"});
        let pull = github(
            json!([]),
            [
                json!([review]),
                json!([
                    said("c1", "2026-01-02T10:00:00Z", "Old"),
                    said("c2", "2026-01-02T11:00:00Z", "Done.\n\n(from a Mesa bot)")
                ]),
            ],
        );
        let since = iso_offset_ms("2026-01-02T10:00:00Z");
        assert_eq!(pull.last_said(), iso_offset_ms("2026-01-02T12:00:00Z"));
        assert_eq!(pull.news("comment", since).unwrap()["id"], "review:7:r1");
        assert_eq!(pull.news("comment", pull.last_said()), None);
    }

    #[test]
    fn a_bitbucket_pull_request_reads_the_same_way() {
        let pull = of_bitbucket(json!({"id": 4, "state": "DECLINED", "updated_on": LONG_AGO,
            "links": {"html": {"href": "https://bitbucket.org/ws/app/pull-requests/4"}},
            "_statuses": [{"key": "build", "state": "FAILED", "updated_on": LONG_AGO}],
            "participants": [{"user": {"uuid": "{u}", "account_id": "a1"}, "approved": true, "participated_on": "2026-01-02T09:00:00.5+00:00"}],
            "_comments": []}))
        .unwrap();
        assert_eq!(pull.state, "closed");
        assert_eq!(pull.checks, Some(vec!["build".to_owned()]));
        assert_eq!(pull.news("review", None).unwrap()["state"], "APPROVED");
        assert_eq!(pull.news("review", pull.last_said()), None);
    }
}
