//! What the host says of a Company library's pull requests: who wrote and who approved what was merged, how
//! an open one stands, and whether an approval is asked for. It is shown to people, and no Mac decides
//! by it.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::library::host::{Host, Place, Refusal, clean};

/// What the host could tell us, with one line for any pull requests it left out.
#[derive(Default)]
pub struct Merges {
    pub read: Vec<Merge>,
    pub missing: Option<String>,
}

/// A commit of the main branch that a pull request brought.
#[derive(Clone, Debug)]
pub struct Merge {
    pub commit: String,
    pub title: String,
    pub author: String,
    pub approvers: Vec<String>,
    pub url: String,
}

/// How a pull request stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stands {
    Open,
    Approved,
    /// Someone asked for changes.
    Changes,
    Merged,
    Closed,
}

impl Stands {
    pub fn words(self) -> &'static str {
        match self {
            Stands::Open => "waits for an approval",
            Stands::Approved => "is approved, and waits to be merged",
            Stands::Changes => "was asked to change",
            Stands::Merged => "is merged",
            Stands::Closed => "was closed without a merge",
        }
    }
}

/// The newest commits with the pull request that brought each, however it was merged, and the pull
/// requests merged last, which name their commit a moment before the commit names them: one call.
const COMMITS: &str = "query($owner: String!, $name: String!) { repository(owner: $owner, name: $name) { ref(qualifiedName: \"refs/heads/main\") { target { ... on Commit { history(first: 100) { nodes { oid associatedPullRequests(first: 5) { nodes { ...pull } } } } } } } pullRequests(states: MERGED, baseRefName: \"main\", first: 20, orderBy: {field: UPDATED_AT, direction: DESC}) { nodes { mergeCommit { oid } ...pull } } } } fragment pull on PullRequest { state baseRefName mergedAt headRefOid title url author { login } latestOpinionatedReviews(first: 10) { nodes { state submittedAt authorCanPushToRepository commit { oid } author { login } } } }";
const ONE: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { state reviewDecision mergedAt headRefOid latestOpinionatedReviews(first: 10) { nodes { state submittedAt authorCanPushToRepository commit { oid } } } } } }";

fn reviews<'a>(pull: &'a Value, state: &'a str) -> impl Iterator<Item = &'a Value> {
    let all = pull["latestOpinionatedReviews"]["nodes"].as_array();
    all.into_iter()
        .flatten()
        .filter(move |r| r["state"] == state)
}

/// The approvals of exactly what was merged, before it was, by who could merge it: without a rule the
/// host keeps one of an older text too, and takes one from anybody.
fn approvals(pull: &Value) -> impl Iterator<Item = &Value> {
    let head = pull["headRefOid"].as_str();
    let merged = pull["mergedAt"].as_str();
    reviews(pull, "APPROVED").filter(move |r| {
        head.is_some()
            && r["commit"]["oid"].as_str() == head
            && r["authorCanPushToRepository"] == true
            && merged.is_none_or(|at| r["submittedAt"].as_str().is_some_and(|on| on <= at))
    })
}

/// Who approved, for a person to read. Where nobody is named somebody may have approved all the same, so
/// this says no more than what Mesa found. The first version needs no approval.
pub fn approval(number: u32, approver: Option<&str>) -> String {
    match approver {
        Some(by) => format!("approved by {by}"),
        None if number == 1 => "the first version".to_owned(),
        None => "no approval that Mesa could confirm".to_owned(),
    }
}

impl Place {
    fn query(&self, query: &str, number: Option<u64>) -> Result<Value, Refusal> {
        let variables = json!({"owner": self.owner, "name": self.name, "number": number});
        let body = json!({"query": query, "variables": variables});
        let answer = self.asked(&["-X", "POST", "graphql"], Some(&body))?;
        Ok(answer["data"]["repository"].clone())
    }

    /// What brought each of the newest commits, where that was a pull request.
    pub fn merges(&self) -> Result<Merges, Refusal> {
        if self.host == Host::Bitbucket {
            return self.merges_at_bitbucket();
        }
        let answer = self.query(COMMITS, None)?;
        let nodes = |of: &Value| of["nodes"].as_array().cloned().unwrap_or_default();
        let last = nodes(&answer["pullRequests"]);
        let one = |commit: &Value| {
            let named = nodes(&commit["associatedPullRequests"]);
            let last = last.iter();
            let brought = last.filter(|p| p["mergeCommit"]["oid"] == commit["oid"]);
            let mut pulls = named.iter().chain(brought);
            let pull = pulls.find(|p| p["state"] == "MERGED" && p["baseRefName"] == "main")?;
            let by = approvals(pull).map(|r| clean(&r["author"]["login"]));
            Some(Merge {
                commit: commit["oid"].as_str()?.into(),
                title: clean(&pull["title"]),
                author: clean(&pull["author"]["login"]),
                approvers: by.filter(|by| !by.is_empty()).collect(),
                url: self.own_page(pull["url"].as_str()?)?,
            })
        };
        let commits = answer["ref"]["target"]["history"]["nodes"].as_array();
        let commits = commits.ok_or_else(|| self.host.unread())?;
        Ok(Merges {
            read: commits.iter().filter_map(one).collect(),
            missing: None,
        })
    }

    /// `url` when it is a page of this very repository, as a person opens it.
    fn own_page(&self, url: &str) -> Option<String> {
        let ours = self.page("/pull/");
        let number = url.get(ours.len()..)?;
        let plain = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
        (plain && url[..ours.len()].eq_ignore_ascii_case(&ours)).then(|| url.to_owned())
    }

    /// A page of this repository, as a person opens it.
    fn page(&self, path: &str) -> String {
        format!("https://{}/{}{path}", self.host.site(), self.repository())
    }

    /// Where people are given access to it.
    pub fn access_page(&self) -> String {
        self.page(match self.host {
            Host::GitHub => "/settings/access",
            Host::Bitbucket => "/admin",
        })
    }

    /// Where its rules for the main branch are set.
    pub fn rules_page(&self) -> String {
        self.page(match self.host {
            Host::GitHub => "/settings/rules",
            Host::Bitbucket => "/admin",
        })
    }

    /// The page of the pull request `number`.
    pub fn pull_page(&self, number: u64) -> String {
        let pulls = match self.host {
            Host::GitHub => "pull",
            Host::Bitbucket => "pull-requests",
        };
        self.page(&format!("/{pulls}/{number}"))
    }

    pub fn stands(&self, number: u64) -> Result<Stands, Refusal> {
        if self.host == Host::Bitbucket {
            return self.stands_at_bitbucket(number);
        }
        let answer = self.query(ONE, Some(number))?;
        let pull = &answer["pullRequest"];
        let any = |state| reviews(pull, state).next().is_some();
        let state = pull["state"].as_str();
        Ok(match state.ok_or_else(|| self.host.unread())? {
            "MERGED" => Stands::Merged,
            "CLOSED" => Stands::Closed,
            _ if pull["reviewDecision"] == "CHANGES_REQUESTED" || any("CHANGES_REQUESTED") => {
                Stands::Changes
            }
            // Where no rule asks for a review the host has no decision.
            _ if pull["reviewDecision"] == "APPROVED" => Stands::Approved,
            _ if pull["reviewDecision"].is_null() && approvals(pull).next().is_some() => {
                Stands::Approved
            }
            _ => Stands::Open,
        })
    }

    /// Whether the host asks for an approval before anything is merged into the main branch; none where
    /// it has a rule that this person may not read.
    pub fn asks_approval(&self) -> Result<Option<bool>, Refusal> {
        if self.host == Host::Bitbucket {
            return self.asks_approval_at_bitbucket().map(Some);
        }
        let count = |p: &Value| p["required_approving_review_count"].as_u64() >= Some(1);
        let rules = match self.asked(&[&self.path("/rules/branches/main")], None) {
            Ok(rules) => rules,
            // The plan has no rules for a private repository.
            Err(refusal) if refusal.said.contains("Upgrade") => return Ok(Some(false)),
            Err(refusal) => return Err(refusal),
        };
        let mut rules = rules.as_array().into_iter().flatten();
        if rules.any(|r| r["type"] == "pull_request" && count(&r["parameters"])) {
            return Ok(Some(true));
        }
        // The older kind, which only an administrator may read.
        match self.asked(&[&self.path("/branches/main/protection")], None) {
            Ok(old) => Ok(Some(count(&old["required_pull_request_reviews"]))),
            Err(refusal) if refusal.said.contains("Branch not protected") => Ok(Some(false)),
            // Whether there is one, everyone who reads the repository may see.
            Err(refusal) => match self.asked(&[&self.path("/branches/main")], None) {
                Ok(branch) => Ok((branch["protected"] == false).then_some(false)),
                Err(_) => Err(refusal),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_approval_of_what_was_merged_counts() {
        let pull = |commit: &str, on: &str, may: bool| {
            json!({"headRefOid": "b", "mergedAt": "2026-12-22T10:00:00Z", "latestOpinionatedReviews":
                {"nodes": [{"state": "APPROVED", "submittedAt": on, "commit": {"oid": commit},
                    "authorCanPushToRepository": may}]}})
        };
        let (before, after) = ("2026-12-22T09:00:00Z", "2026-12-22T11:00:00Z");
        assert_eq!(approvals(&pull("b", before, true)).count(), 1);
        for other in [
            pull("a", before, true),
            pull("b", after, true),
            pull("b", before, false),
            json!({"latestOpinionatedReviews": {"nodes": [{"state": "APPROVED"}]}}),
        ] {
            assert_eq!(approvals(&other).count(), 0, "{other}");
        }
    }

    #[test]
    fn a_link_that_is_not_of_this_repository_is_not_shown() {
        let at = crate::library::host::place("https://github.com/lantern-cove/library").unwrap();
        let ours = "https://github.com/lantern-cove/library/pull/4";
        assert_eq!(at.own_page(ours).as_deref(), Some(ours));
        for other in [
            "https://evil.example/pull/4",
            "https://github.com/lantern-cove/other/pull/4",
            "https://github.com/lantern-cove/library/pull/4?x",
            "https://github.com/lantern-cove/library/pull/",
        ] {
            assert_eq!(at.own_page(other), None, "{other}");
        }
    }
}
