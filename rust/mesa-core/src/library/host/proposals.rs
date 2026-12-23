//! The proposals at a Company library's host, each a pull request: asked for, approved and merged there, and
//! sent back.

use serde_json::{Value, json};

use crate::library::host::{Host, Place, Refusal};

#[derive(Clone, Debug)]
pub struct Pull {
    pub number: u64,
    /// Its newest commit.
    pub head: String,
    pub open: bool,
    /// Its newest commit in the main branch, once it is merged.
    pub merged: Option<String>,
}

const ONE: &str =
    "{number, head: {sha: .head.sha}, state, merged_at, merge_commit_sha, base: {ref: .base.ref}}";

impl Place {
    /// The open ones, the oldest first.
    pub fn pulls(&self) -> Result<Vec<Pull>, Refusal> {
        let mut pulls: Vec<Pull> = self.rows("pulls", ONE)?.iter().filter_map(read).collect();
        pulls.sort_by_key(|p| p.number);
        Ok(pulls)
    }

    /// The branch `head` asked to be merged: the proposal's number and address.
    pub fn propose(&self, head: &str, title: &str, why: &str) -> Result<(u64, String), Refusal> {
        if self.host == Host::Bitbucket {
            let number = self.proposed_at_bitbucket(head, title, why)?;
            return Ok((number, self.pull_page(number)));
        }
        let body = json!({"title": title, "head": head, "base": "main", "body": why});
        let asked = self.asked(&["-X", "POST", &self.path("/pulls")], Some(&body))?;
        let number = asked["number"].as_u64();
        let number = number.ok_or_else(|| self.host.unread())?;
        let url = asked["html_url"].as_str().unwrap_or_default();
        Ok((number, url.to_owned()))
    }

    pub fn pull(&self, number: u64) -> Result<Pull, Refusal> {
        let pull = self.asked(&[&self.path(&format!("/pulls/{number}"))], None)?;
        read(&pull).ok_or_else(|| self.host.unread())
    }

    /// The number of the pull request that brought `commit` into the main branch.
    pub fn pull_with(&self, commit: &str) -> Option<u64> {
        let pulls = self
            .rows(&format!("commits/{commit}/pulls"), "{number}")
            .ok()?;
        pulls.first()?["number"].as_u64()
    }

    fn review(&self, pull: &Pull, event: &str, words: &str) -> Result<(), Refusal> {
        let path = self.path(&format!("/pulls/{}/reviews", pull.number));
        let body = json!({"event": event, "body": words, "commit_id": pull.head});
        self.tell("POST", &path, Some(&body))
    }

    /// `pull` approved and merged as it was read, and in no other form: its commit in the main branch.
    pub fn merge(&self, pull: &Pull) -> Result<String, Refusal> {
        self.review(pull, "APPROVE", "")?;
        let path = self.path(&format!("/pulls/{}/merge", pull.number));
        let body = json!({"merge_method": "rebase", "sha": pull.head});
        let merged = self.asked(&["-X", "PUT", &path], Some(&body))?;
        let sha = merged["sha"].as_str().ok_or_else(|| self.host.unread())?;
        Ok(sha.to_owned())
    }

    pub fn close(&self, number: u64) -> Result<(), Refusal> {
        if self.host == Host::Bitbucket {
            return self.closed_at_bitbucket(number);
        }
        let path = self.path(&format!("/pulls/{number}"));
        let body = json!({"state": "closed"});
        self.tell("PATCH", &path, Some(&body))
    }

    /// The branch of the pull request `number`, where the host leaves it to Mesa once that is closed.
    pub fn own_branch(&self, number: u64) -> Option<String> {
        (self.host == Host::Bitbucket).then(|| self.branch_at_bitbucket(number))?
    }

    pub fn send_back(&self, pull: &Pull, why: &str) -> Result<(), Refusal> {
        self.review(pull, "REQUEST_CHANGES", why)?;
        self.close(pull.number)
    }

    /// Who sent `number` back, and why, in their words.
    pub fn sent_back(&self, number: u64) -> Option<(String, String)> {
        let rows = self.rows(
            &format!("pulls/{number}/reviews"),
            "{state, login: .user.login, body}",
        );
        let rows = rows.ok()?;
        let back = rows.iter().rfind(|r| r["state"] == "CHANGES_REQUESTED")?;
        Some((
            back["login"].as_str()?.into(),
            back["body"].as_str()?.into(),
        ))
    }
}

fn read(pull: &Value) -> Option<Pull> {
    // One to another branch changes nothing that a Mac takes.
    (pull["base"]["ref"] == "main").then_some(())?;
    Some(Pull {
        number: pull["number"].as_u64()?,
        head: pull["head"]["sha"].as_str()?.into(),
        open: pull["state"] == "open",
        merged: match pull["merged_at"].is_string() {
            true => Some(pull["merge_commit_sha"].as_str()?.into()),
            false => None,
        },
    })
}
