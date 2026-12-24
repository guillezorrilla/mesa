//! A GitHub issue's timeline, less what the conversation shows.

use serde_json::Value;

use super::{Change, Page, assignee, field, labels, linked, number, plain, said};
use crate::sources::calls::github_listed;
use crate::sources::fetch::{Got, Sources};
use crate::tickets::github;
use crate::tickets::jira::got;
use crate::tickets::remarks::ms;

/// `next` is the number of the page before: GitHub counts pages from the oldest event.
pub(super) fn page(src: &Sources, key: &str, after: Option<&str>) -> Got<Page> {
    let path = github::issue_path(key)?;
    let what = format!("GitHub issue {key}'s history");
    let mut at = match after {
        Some(after) => got!(Some(number(after))),
        None => 1,
    };
    let events = loop {
        let path = format!("{path}/timeline?per_page=100&page={at}");
        let (events, further) = got!(github_listed(src, &path, &what));
        match further.filter(|page| after.is_none() && *page > at) {
            Some(page) => at = page,
            None => break events,
        }
    };
    let mut page = Page {
        next: (at > 1).then(|| (at - 1).to_string()),
        ..Page::default()
    };
    let mut shown: Vec<(i64, usize, &Value, Change)> = Vec::new();
    for (n, event) in events.as_array()?.iter().enumerate() {
        if let (Some(when), Some(change)) = (ms(&event["created_at"]), change(event)) {
            shown.push((when, n, event, change));
        }
    }
    shown.sort_by_key(|(when, n, ..)| std::cmp::Reverse((*when, *n)));
    for (when, n, event, change) in shown {
        let by = plain(&event["actor"]["login"]).unwrap_or_else(|| "Someone".into());
        page.add(&format!("{at}-{n}"), when, Some(by), vec![change]);
    }
    Some(Ok(page))
}

/// Issue or pull request `issue`, as `text` ends in it.
fn issue(text: &str, issue: &Value) -> Option<Change> {
    linked(text, &issue["title"], &issue["html_url"])
}

fn change(event: &Value) -> Option<Change> {
    let state = |from: &str, to: &str, text: &str| Change {
        from: Some(from.to_owned()),
        to: Some(to.to_owned()),
        ..said("status", text)
    };
    let label = || plain(&event["label"]["name"]).map(|name| vec![name]);
    let milestone = || plain(&event["milestone"]["title"]);
    let other = |text: &str| Some(said("other", text));
    match event["event"].as_str()? {
        "assigned" => Some(assignee(None, plain(&event["assignee"]["login"]))),
        "unassigned" => Some(assignee(plain(&event["assignee"]["login"]), None)),
        "labeled" => labels(&[], &label()?),
        "unlabeled" => labels(&label()?, &[]),
        "milestoned" => Some(field("other", "milestone", None, milestone())),
        "demilestoned" => Some(field("other", "milestone", milestone(), None)),
        "renamed" => {
            let rename = &event["rename"];
            Some(field(
                "title",
                "title",
                plain(&rename["from"]),
                plain(&rename["to"]),
            ))
        }
        "closed" => Some(state(
            "Open",
            "Closed",
            match event["state_reason"].as_str() {
                Some("not_planned") => "closed it as not planned",
                Some("duplicate") => "closed it as a duplicate",
                _ => "closed it",
            },
        )),
        "reopened" => Some(state("Closed", "Open", "opened it again")),
        "cross-referenced" => {
            let source = &event["source"]["issue"];
            let pull = source["pull_request"].is_object();
            let kind = if pull { "pull request" } else { "issue" };
            issue(&format!("mentioned it in the {kind}"), source)
        }
        // GitHub does not say which one.
        "connected" => Some(said("link", "linked a pull request or an issue")),
        "disconnected" => Some(said("link", "unlinked a pull request or an issue")),
        "referenced" => {
            let commit = plain(&event["commit_id"])?;
            let commit: String = commit.chars().take(7).collect();
            Some(said("link", format!("mentioned it in the commit {commit}")))
        }
        "parent_issue_added" => issue("put it under the issue", &event["parent_issue"]),
        "sub_issue_added" => issue("added the sub-issue", &event["sub_issue"]),
        "locked" => other("locked the conversation"),
        "unlocked" => other("unlocked the conversation"),
        "pinned" => other("pinned it"),
        "unpinned" => other("unpinned it"),
        "transferred" => other("moved it here from another repo"),
        "marked_as_duplicate" => other("marked it as a duplicate"),
        _ => None,
    }
}
