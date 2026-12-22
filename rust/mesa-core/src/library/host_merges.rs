//! What the host says of a Company library's pull requests: who wrote and who approved what was merged, how
//! an open one stands, and whether an approval is asked for. It is shown to people, and no Mac decides
//! by it.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::library::host::{Place, Refusal};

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

/// The newest commits with the pull request that brought each, however it was merged: one call.
const MERGED: &str = "query($owner: String!, $name: String!) { repository(owner: $owner, name: $name) { ref(qualifiedName: \"refs/heads/main\") { target { ... on Commit { history(first: 100) { nodes { oid associatedPullRequests(first: 5) { nodes { state baseRefName title url author { login } latestOpinionatedReviews(first: 10) { nodes { state author { login } } } } } } } } } } } }";
const ONE: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { state reviewDecision latestOpinionatedReviews(first: 10) { nodes { state } } } } }";

fn reviews<'a>(pull: &'a Value, state: &'a str) -> impl Iterator<Item = &'a Value> {
    let all = pull["latestOpinionatedReviews"]["nodes"].as_array();
    all.into_iter()
        .flatten()
        .filter(move |r| r["state"] == state)
}

impl Place {
    fn query(&self, query: &str, number: Option<u64>) -> Result<Value, Refusal> {
        let variables = json!({"owner": self.owner, "name": self.name, "number": number});
        let body = json!({"query": query, "variables": variables});
        let answer = self.asked(&["-X", "POST", "graphql"], Some(&body))?;
        Ok(answer["data"]["repository"].clone())
    }

    /// What brought each of the newest commits, where that was a pull request.
    pub fn merges(&self) -> Result<Vec<Merge>, Refusal> {
        let clean = |v: &Value| crate::shared::untrusted::clean(v.as_str().unwrap_or_default());
        let one = |commit: &Value| {
            let mut pulls = commit["associatedPullRequests"]["nodes"].as_array()?.iter();
            let pull = pulls.find(|p| p["state"] == "MERGED" && p["baseRefName"] == "main")?;
            let by = reviews(pull, "APPROVED").map(|r| clean(&r["author"]["login"]));
            Some(Merge {
                commit: commit["oid"].as_str()?.into(),
                title: clean(&pull["title"]),
                author: clean(&pull["author"]["login"]),
                approvers: by.filter(|by| !by.is_empty()).collect(),
                url: self.page(pull["url"].as_str()?)?,
            })
        };
        let answer = self.query(MERGED, None)?;
        let commits = answer["ref"]["target"]["history"]["nodes"].as_array();
        let commits = commits.ok_or_else(Refusal::unread)?;
        Ok(commits.iter().filter_map(one).collect())
    }

    /// `url` when it is a page of this very repository, as a person opens it.
    fn page(&self, url: &str) -> Option<String> {
        let ours = format!("https://github.com/{}/pull/", self.repository());
        let number = url.get(ours.len()..)?;
        let plain = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
        (plain && url[..ours.len()].eq_ignore_ascii_case(&ours)).then(|| url.to_owned())
    }

    /// The page of the pull request `number`.
    pub fn pull_page(&self, number: u64) -> String {
        format!("https://github.com/{}/pull/{number}", self.repository())
    }

    pub fn stands(&self, number: u64) -> Result<Stands, Refusal> {
        let answer = self.query(ONE, Some(number))?;
        let pull = &answer["pullRequest"];
        let any = |state| reviews(pull, state).next().is_some();
        Ok(match pull["state"].as_str().ok_or_else(Refusal::unread)? {
            "MERGED" => Stands::Merged,
            "CLOSED" => Stands::Closed,
            _ if pull["reviewDecision"] == "CHANGES_REQUESTED" || any("CHANGES_REQUESTED") => {
                Stands::Changes
            }
            // Where no rule asks for a review the host has no decision.
            _ if pull["reviewDecision"] == "APPROVED" => Stands::Approved,
            _ if pull["reviewDecision"].is_null() && any("APPROVED") => Stands::Approved,
            _ => Stands::Open,
        })
    }

    /// Whether the host asks for an approval before anything is merged into the main branch.
    pub fn asks_approval(&self) -> Result<bool, Refusal> {
        let count = |p: &Value| p["required_approving_review_count"].as_u64() >= Some(1);
        let rules = match self.asked(&[&self.path("/rules/branches/main")], None) {
            Ok(rules) => rules,
            // The plan has no rules for a private repository.
            Err(refusal) if refusal.status == Some(403) => json!([]),
            Err(refusal) => return Err(refusal),
        };
        let mut rules = rules.as_array().into_iter().flatten();
        if rules.any(|r| r["type"] == "pull_request" && count(&r["parameters"])) {
            return Ok(true);
        }
        // The older kind, which only an administrator may read.
        match self.asked(&[&self.path("/branches/main/protection")], None) {
            Ok(old) => Ok(count(&old["required_pull_request_reviews"])),
            Err(refusal) if matches!(refusal.status, Some(403 | 404)) => Ok(false),
            Err(refusal) => Err(refusal),
        }
    }
}
