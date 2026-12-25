//! One pull request as the list reads it from either provider.

use std::collections::HashMap;

use serde_json::Value;

use crate::prs::queue::Facts;
use crate::prs::reach::failure::ReadFailure;

/// One PR as `toPr` gives it: the head a row names, and the facts the bucket rule reads.
pub struct Pr {
    pub number: Value,
    pub title: String,
    pub url: String,
    pub branch: String,
    pub updated_at: String,
    /// The author's id (a GitHub login, an Atlassian account id) and name as people read it.
    pub author: String,
    pub author_name: String,
    pub state: &'static str,
    pub requested: bool,
    /// Everyone asked for a review.
    pub reviewers: Vec<String>,
    /// People as they are read, by id; on GitHub the login is both.
    pub names: HashMap<String, String>,
    /// Author, `approved` | `changes` | `commented`, time.
    pub reviews: Vec<(String, &'static str, String)>,
    pub comments: Vec<(String, String)>,
    pub commits: Vec<String>,
    pub threads: Vec<Thread>,
    pub facts: Facts,
}

/// An inline thread: who opened it, whether it is resolved, and who answered when.
pub struct Thread {
    pub by: String,
    pub resolved: bool,
    pub replies: Vec<(String, String)>,
}

/// How long a merged or closed pull request stays in `mesa prs --done`.
pub const DONE_DAYS: i64 = 7;

/// A repo's pull requests.
pub struct Listed {
    /// Who I am there.
    pub me: String,
    pub prs: Vec<Pr>,
    /// The numbers of those that did not read, none for one whose number is not known either.
    pub missing: Vec<Option<String>>,
}

/// The PRs, or why the read failed and what the CLI said.
pub type Read = Result<Listed, ReadFailure>;

/// When I last reviewed or commented.
pub fn last_word(pr: &Pr, me: &str) -> Option<i64> {
    let mine_said = pr.reviews.iter().filter(|r| r.0 == me).map(|r| &r.2);
    let mine_said = mine_said.chain(pr.comments.iter().filter(|c| c.0 == me).map(|c| &c.1));
    mine_said
        .filter_map(|t| crate::shared::formats::schema::iso_offset_ms(t))
        .max()
}
