//! A Linear issue's history, newest first as Linear gives it; one entry can hold several changes.

use serde_json::{Value, json};

use super::{Change, PAGE, Page, assignee, field, labels, linked, plain, said, status};
use crate::shared::formats::js_json::number_text;
use crate::sources::calls::linear;
use crate::sources::fetch::{Got, Sources};
use crate::tickets::jira::got;
use crate::tickets::linear::cycle_name;
use crate::tickets::remarks::ms;

const HISTORY: &str = "query TicketHistory($id: String!, $first: Int, $after: String) { issue(id: $id) { history(first: $first, after: $after) { nodes { id createdAt actor { name } botActor { name } fromState { name } toState { name } fromAssignee { name } toAssignee { name } fromPriority toPriority fromTitle toTitle updatedDescription addedLabels { name } removedLabels { name } fromCycle { number name } toCycle { number name } fromProject { name } toProject { name } fromEstimate toEstimate fromDueDate toDueDate fromParent { identifier } toParent { identifier } fromTeam { name } toTeam { name } archived trashed relationChanges { identifier type } attachment { title url } } pageInfo { hasNextPage endCursor } } } }";

/// `next` is Linear's own cursor.
pub(super) fn page(src: &Sources, key: &str, after: Option<&str>) -> Got<Page> {
    let what = format!("Linear issue {key}'s history");
    let sent = json!({"id": key, "first": PAGE, "after": after});
    let data = got!(linear(src, HISTORY, sent, &what, |d| {
        let history = &d["issue"]["history"];
        history["nodes"].is_array() && history["pageInfo"]["hasNextPage"].is_boolean()
    }));
    let history = &data["issue"]["history"];
    let info = &history["pageInfo"];
    let next = info["endCursor"]
        .as_str()
        .filter(|c| !c.is_empty() && info["hasNextPage"] == true);
    let mut page = Page {
        next: next.map(str::to_owned),
        ..Page::default()
    };
    for entry in history["nodes"].as_array()? {
        let Some(at) = ms(&entry["createdAt"]) else {
            continue;
        };
        // One with neither is Linear's own, such as an automatic close.
        let by = plain(&entry["actor"]["name"]).or_else(|| plain(&entry["botActor"]["name"]));
        let by = by.unwrap_or_else(|| "Linear".into());
        let id = entry["id"].as_str().unwrap_or_default();
        page.add(id, at, Some(by), changes(entry));
    }
    Some(Ok(page))
}

/// Linear's priorities by number, 0 being none.
fn priority(of: &Value) -> Option<String> {
    let names = ["Urgent", "High", "Medium", "Low"];
    let at = (of.as_f64()? as usize).checked_sub(1)?;
    names.get(at).map(|name| (*name).to_owned())
}

fn cycle(of: &Value) -> Option<String> {
    plain(&of.is_object().then(|| cycle_name(of)).into())
}

/// What `type` says of the other issue: Linear's codes for a relation added or removed.
fn relation(change: &Value) -> Option<Change> {
    let other = plain(&change["identifier"])?;
    let text = match change["type"].as_str()? {
        "ax" => format!("marked it as blocking {other}"),
        "rx" => format!("marked it as no longer blocking {other}"),
        "ab" => format!("marked it as blocked by {other}"),
        "rb" => format!("marked it as no longer blocked by {other}"),
        "ar" => format!("related it to {other}"),
        "rr" => format!("removed its relation to {other}"),
        "ad" => format!("marked it as a duplicate of {other}"),
        "rd" => format!("marked it as no duplicate of {other}"),
        "am" => format!("marked {other} as its duplicate"),
        "rm" => format!("marked {other} as no duplicate of it"),
        _ => return None,
    };
    Some(said("link", text))
}

fn changes(entry: &Value) -> Vec<Change> {
    /// `make` of what `read` finds in from\<name> and to\<name>, where either says something.
    fn pair(
        entry: &Value,
        name: &str,
        read: impl Fn(&Value) -> Option<String>,
        make: impl Fn(Option<String>, Option<String>) -> Change,
    ) -> Option<Change> {
        let from = read(&entry[format!("from{name}")]);
        let to = read(&entry[format!("to{name}")]);
        (from.is_some() || to.is_some()).then(|| make(from, to))
    }
    let name = |v: &Value| plain(&v["name"]);
    let count = |v: &Value| v.as_f64().map(number_text);
    let other = |called: &'static str| move |from, to| field("other", called, from, to);
    let names = |v: &Value| -> Vec<String> {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(name)
            .collect()
    };
    let flag = |key: &str, on: &str, off: &str| {
        let text = if entry[key].as_bool()? { on } else { off };
        Some(said("other", text))
    };
    let attached = &entry["attachment"];
    let mut found = vec![
        pair(entry, "State", name, status),
        pair(entry, "Assignee", name, assignee),
        pair(entry, "Priority", priority, |a, b| {
            field("priority", "priority", a, b)
        }),
        pair(entry, "Title", plain, |a, b| field("title", "title", a, b)),
        labels(
            &names(&entry["removedLabels"]),
            &names(&entry["addedLabels"]),
        ),
        pair(entry, "Cycle", cycle, |a, b| field("sprint", "cycle", a, b)),
        pair(entry, "Project", name, other("project")),
        pair(entry, "Estimate", count, other("estimate")),
        pair(entry, "DueDate", plain, other("due date")),
        pair(
            entry,
            "Parent",
            |v| plain(&v["identifier"]),
            other("parent"),
        ),
        pair(entry, "Team", name, other("team")),
        (entry["updatedDescription"] == true).then(|| field("other", "description", None, None)),
        flag("archived", "archived it", "took it out of the archive"),
        flag("trashed", "deleted it", "restored it"),
        // A pull request is an attachment. Linear leaves out one that was taken off.
        linked("linked", &attached["title"], &attached["url"]),
    ];
    let relations = entry["relationChanges"].as_array().into_iter().flatten();
    found.extend(relations.map(relation));
    found.into_iter().flatten().collect()
}
