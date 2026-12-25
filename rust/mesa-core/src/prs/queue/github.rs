//! What the list's one GraphQL call says of a pull request for its place in the queue.

use serde_json::{Value, json};

use super::Facts;
use crate::prs::checks::row::{github_rollup, github_state};
use crate::prs::reach::github::nodes;

/// The checks are counted by GitHub, so a head with hundreds of them costs no more.
pub(in crate::prs) const LIST_FACTS: &str = "fragment ListFacts on PullRequest {
  isDraft mergeable headRefOid additions deletions changedFiles
  head: commits(last: 1) { nodes { commit { statusCheckRollup { state contexts {
    checkRunCountsByState { state count } statusContextCountsByState { state count }
  } } } } }
  unsent: reviews(states: PENDING, first: 1) { nodes { body comments { totalCount } } }
}
";

pub(in crate::prs) fn facts(n: &Value) -> Facts {
    let count = |k: &str| n[k].as_u64();
    let size = || {
        Some([
            count("additions")?,
            count("deletions")?,
            count("changedFiles")?,
        ])
    };
    Facts {
        draft: n["isDraft"].as_bool(),
        conflict: match n["mergeable"].as_str() {
            Some("CONFLICTING") => Some(true),
            Some("MERGEABLE") => Some(false),
            _ => None,
        },
        checks: checks(n).unwrap_or_default(),
        size: size(),
        unsent: unsent(n),
        head: n["headRefOid"].as_str().map(str::to_owned),
        ..Facts::default()
    }
}

fn checks(n: &Value) -> Option<Value> {
    let rollup = match nodes(&n["head"])?.first() {
        Some(head) => head.get("commit")?.get("statusCheckRollup")?,
        None => &Value::Null,
    };
    if !rollup.is_null() && !rollup["contexts"].is_object() {
        return None;
    }
    let counts = ["checkRunCountsByState", "statusContextCountsByState"];
    let counts = counts
        .iter()
        .filter_map(|k| rollup["contexts"][k].as_array());
    let failing = counts
        .flatten()
        .filter(|c| github_state(c["state"].as_str()) == "failing")
        .filter_map(|c| c["count"].as_u64());
    let state = github_rollup(rollup["state"].as_str());
    Some(json!({"state": state.as_str().unwrap_or("none"), "failing": failing.sum::<u64>()}))
}

/// My pending review's comments, and its summary when it has one; GitHub shows it to me alone.
fn unsent(n: &Value) -> Option<u64> {
    let Some(review) = nodes(&n["unsent"])?.first() else {
        return Some(0);
    };
    let summary = !review["body"].as_str()?.trim().is_empty();
    Some(review["comments"]["totalCount"].as_u64()? + u64::from(summary))
}
