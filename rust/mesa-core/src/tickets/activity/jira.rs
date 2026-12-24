//! A Jira issue's changelog, which Jira gives oldest first and by offset alone.

use serde_json::Value;

use super::{Change, PAGE, Page, assignee, field, labels, number, plain, said, status};
use crate::shared::net::http::encode_uri_component as enc;
use crate::sources::fetch::{Got, Sources};
use crate::tickets::jira::{self, got};
use crate::tickets::remarks::ms;

/// What Jira writes down for itself.
const LEFT_OUT: [&str; 2] = ["Rank", "WorklogId"];

/// `next` is how many entries are older than the page.
pub(super) fn page(src: &Sources, key: &str, at: Option<&str>, after: Option<&str>) -> Got<Page> {
    let site = got!(jira::site_of(src, at));
    let base = format!(
        "{}/issue/{}",
        jira::jira_api(site["id"].as_str()?),
        enc(key)
    );
    let what = format!("Jira issue {key}'s history");
    let read = |start: u64, count: u64| {
        let url = format!("{base}/changelog?startAt={start}&maxResults={count}");
        jira::read_item(src, &url, &what, |b| {
            b["total"].is_u64() && b["values"].is_array()
        })
    };
    let end = match after {
        Some(after) => got!(Some(number(after))),
        None => got!(read(0, 1))["total"].as_u64()?,
    };
    let start = end.saturating_sub(PAGE);
    let mut entries: Vec<Value> = Vec::new();
    // Jira may give fewer than it is asked for.
    loop {
        let from = start + entries.len() as u64;
        if from >= end {
            break;
        }
        let body = got!(read(from, end - from));
        let found = body["values"].as_array()?;
        if found.is_empty() {
            break;
        }
        entries.extend(found.iter().take((end - from) as usize).cloned());
    }
    let mut page = Page {
        next: (start > 0).then(|| start.to_string()),
        ..Page::default()
    };
    for entry in entries.iter().rev() {
        let Some(at) = ms(&entry["created"]) else {
            continue;
        };
        let by = plain(&entry["author"]["displayName"]).unwrap_or_else(|| "Someone".into());
        let items = entry["items"].as_array().into_iter().flatten();
        let id = entry["id"].as_str().unwrap_or_default();
        page.add(id, at, Some(by), items.filter_map(change).collect());
    }
    Some(Ok(page))
}

fn change(item: &Value) -> Option<Change> {
    let name = plain(&item["field"]).filter(|name| !LEFT_OUT.contains(&name.as_str()))?;
    let (from, to) = (plain(&item["fromString"]), plain(&item["toString"]));
    Some(match name.to_lowercase().as_str() {
        "status" => status(from, to),
        "assignee" => assignee(from, to),
        "priority" => field("priority", "priority", from, to),
        "summary" => field("title", "title", from, to),
        "sprint" => field("sprint", "sprint", from, to),
        "labels" => {
            // Every label before and after, apart by a space, which no label holds.
            let all = |v: &Value| -> Vec<String> {
                let words = v.as_str().unwrap_or_default().split_whitespace();
                words.filter_map(|w| plain(&Value::from(w))).collect()
            };
            let (old, new) = (all(&item["fromString"]), all(&item["toString"]));
            let only = |a: &[String], b: &[String]| -> Vec<String> {
                a.iter().filter(|l| !b.contains(l)).cloned().collect()
            };
            labels(&only(&old, &new), &only(&new, &old))?
        }
        // Jira words it whole: This issue blocks HBR-2.
        "link" | "remoteissuelink" => match (to, from) {
            (Some(to), _) => said("link", format!("added a link: {to}")),
            (None, Some(from)) => said("link", format!("removed a link: {from}")),
            _ => return None,
        },
        // Too long for a line.
        "description" | "environment" => field("other", &name, None, None),
        "issueparentassociation" => field("other", "parent", from, to),
        _ => field("other", &name, from, to),
    })
}
