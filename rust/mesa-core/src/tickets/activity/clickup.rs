//! A ClickUp task's time in each status: its public API has no history, so nothing says who.

use serde_json::Value;

use super::{Change, Page, number, plain, said};
use crate::cli::output::Failure;
use crate::shared::text::duration::in_words;
use crate::sources::calls::clickup;
use crate::sources::fetch::{Got, Sources};
use crate::tickets::clickup as tasks;
use crate::tickets::jira::got;
use crate::tickets::remarks::ms;

const NOTE: &str =
    "ClickUp tells how long a task was in each status, not who moved it or what else changed.";
const NONE: &str = "ClickUp tells no history of this task. How long it was in each status needs the Total time in Status ClickApp, which a Workspace's owner or admin turns on.";

/// One page is all of it.
pub(super) fn page(src: &Sources, key: &str, at: Option<&str>, after: Option<&str>) -> Got<Page> {
    if let Some(after) = after {
        got!(Some(number(after)));
        return Some(Ok(Page::default()));
    }
    let workspace = got!(tasks::workspace_of(src, key, at));
    let path = tasks::part_path(key, "time_in_status", &[tasks::custom(&workspace)]);
    let what = format!("ClickUp task {key}'s time in status");
    let body = match clickup(src, &path, &what, None, Value::is_object)? {
        Ok(body) => body,
        // ClickUp's docs do not say how it refuses with the ClickApp off.
        Err(f) if f.message.contains("answered HTTP 4") => {
            let message = format!(
                "{}: the Total time in Status ClickApp may be off",
                f.message
            );
            return Some(Err(Failure::new(f.code, message)));
        }
        Err(f) => return Some(Err(f)),
    };
    let current = &body["current_status"];
    let mut past: Vec<&Value> = body["status_history"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    if past.iter().all(|s| s["status"] != current["status"]) {
        past.push(current);
    }
    let mut found: Vec<(i64, String, Change)> = Vec::new();
    for status in past {
        let time = &status["total_time"];
        let read = (
            ms(&time["since"]),
            plain(&status["status"]),
            time["by_minute"].as_i64(),
        );
        let (Some(since), Some(name), Some(minutes)) = read else {
            continue;
        };
        let so_far = if status["status"] == current["status"] {
            " so far"
        } else {
            ""
        };
        let text = format!("In {name} for {}{so_far}", in_words(minutes * 60));
        let change = Change {
            to: Some(name.clone()),
            ..said("status", text)
        };
        found.push((since, name, change));
    }
    found.sort_by_key(|(since, ..)| std::cmp::Reverse(*since));
    let mut page = Page {
        note: Some(if found.is_empty() { NONE } else { NOTE }),
        ..Page::default()
    };
    for (since, name, change) in found {
        page.add(&name, since, None, vec![change]);
    }
    Some(Ok(page))
}
