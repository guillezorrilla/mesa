//! A Tracker scope's id (CONTEXT.md, Tracker scope): what it names in its tracker, and the view
//! that lists it.

use serde_json::{Value, json};

use crate::tickets::github::is_repo_name;
use crate::tickets::views;

/// A scope's id, read.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ScopeId {
    pub tracker: &'static str,
    /// The Atlassian site or ClickUp Workspace it is in, or the Linear team; "" for GitHub.
    pub place: String,
    /// What it is there: a project, board, sprint, repo, space, folder, list, team or cycle.
    pub kind: String,
    pub id: String,
}

/// The id of scope `id`, a `kind` in `place`, as `ScopeId::parse` reads it.
pub(super) fn id_of(tracker: &str, place: &str, kind: &str, id: &str) -> String {
    match (tracker, kind) {
        ("github", _) | ("linear", "team") => format!("{tracker}:{id}"),
        ("jira", "project") | ("clickup", "space") => format!("{tracker}:{place}/{id}"),
        _ => format!("{tracker}:{place}/{kind}/{id}"),
    }
}

impl ScopeId {
    /// `given` as a scope's id, each part safe in a query; none when it is not one.
    pub(super) fn parse(given: &str) -> Option<ScopeId> {
        let (tracker, own) = given.split_once(':')?;
        let (tracker, _) = views::PROVIDERS.iter().find(|(id, _)| *id == tracker)?;
        let parts: Vec<&str> = own.split('/').collect();
        let word = |text: &&str| {
            let safe = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
            !text.is_empty() && text.bytes().all(safe)
        };
        let number = |text: &str| text.parse::<u64>().is_ok();
        let (place, kind, id) = match (*tracker, parts.as_slice()) {
            ("github", _) if is_repo_name(own) => ("", "repo", own),
            ("github", _) => return None,
            (_, parts) if !parts.iter().all(word) => return None,
            ("jira", [site, id]) if number(id) => (*site, "project", *id),
            ("jira", [site, kind @ ("board" | "sprint"), id]) if number(id) => (*site, *kind, *id),
            ("clickup", [workspace, id]) => (*workspace, "space", *id),
            ("clickup", [workspace, kind @ ("folder" | "list"), id]) => (*workspace, *kind, *id),
            ("linear", [team]) => (*team, "team", *team),
            ("linear", [team, "project", id]) => (*team, "project", *id),
            ("linear", [team, "cycle", id @ ("current" | "next")]) => (*team, "cycle", *id),
            _ => return None,
        };
        Some(ScopeId {
            tracker,
            place: place.to_owned(),
            kind: kind.to_owned(),
            id: id.to_owned(),
        })
    }

    /// Whether a ticket is in it whatever board, sprint or list it is on.
    pub(super) fn is_top(&self) -> bool {
        matches!(
            (self.tracker, self.kind.as_str()),
            ("jira", "project") | ("github", "repo") | ("clickup", "space") | ("linear", "team")
        )
    }

    /// The view that lists its open tickets.
    pub(super) fn view(&self) -> Value {
        let (place, id) = (&self.place, &self.id);
        let mut view = match (self.tracker, self.kind.as_str()) {
            // A board is the sprint it has now, so one picked follows its team's next sprints.
            ("jira", "board") => {
                json!({"site": place, "board": id.parse::<u64>().ok(), "sprint": "current"})
            }
            ("jira", field) => json!({"site": place, "jql": format!("{field} = {id}")}),
            ("clickup", kind) => json!({"workspace": place, "kind": kind, "id": id}),
            ("linear", "cycle") => json!({"team": place, "cycle": id}),
            ("linear", "project") => json!({"scope": place, "project": id}),
            ("linear", _) => json!({"scope": place}),
            _ => json!({"repo": id}),
        };
        view["provider"] = json!(self.tracker);
        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scope_names_its_tracker_and_nothing_a_query_would_run() {
        let of =
            |given| ScopeId::parse(given).map(|s| [s.tracker, &s.place, &s.kind, &s.id].join(" "));
        for (given, read) in [
            ("jira:site-1/10001", "jira site-1 project 10001"),
            ("jira:site-1/board/12", "jira site-1 board 12"),
            ("jira:site-1/sprint/7", "jira site-1 sprint 7"),
            ("github:tide-co/quay", "github  repo tide-co/quay"),
            ("clickup:9/s1", "clickup 9 space s1"),
            ("clickup:9/list/l1", "clickup 9 list l1"),
            ("linear:team-1", "linear team-1 team team-1"),
            ("linear:team-1/cycle/current", "linear team-1 cycle current"),
            ("linear:team-1/project/p1", "linear team-1 project p1"),
        ] {
            assert_eq!(of(given).as_deref(), Some(read));
            let s = ScopeId::parse(given).unwrap();
            assert_eq!(id_of(s.tracker, &s.place, &s.kind, &s.id), given);
        }
        for bad in [
            "jira:site-1/1 OR 1=1",
            "jira:site-1/board/x",
            "jira:site-1/board/99999999999999999999",
            "jira:10001",
            "github:quay",
            "clickup:9/s?x",
            "linear:team-1/cycle/9",
            "x:1",
            "",
        ] {
            assert_eq!(of(bad), None, "{bad}");
        }
    }
}
