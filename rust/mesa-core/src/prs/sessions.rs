//! Which sessions are behind a pull request, for the list and for one in full: the reviews of it, the
//! sessions that left findings on it, or of one of mine those on its branch. It is worked out at each
//! answer from the records, also for a kept one, so it says nothing of what a session does now.

use std::cmp::Reverse;

use serde_json::{Value, json};

use crate::bots::crew::Crew;
use crate::cli::dispatch::Call;
use crate::prs::drafts::findings;
use crate::prs::review::rounds;
use crate::sessions::record::store;

/// Gives each of `rows` its `sessions`, newest first; one with none has no such key.
pub(super) fn put<'a>(call: &Call, rows: impl IntoIterator<Item = &'a mut Value>) {
    let mut rows = rows.into_iter().peekable();
    if rows.peek().is_none() {
        return;
    }
    // Records that do not read are no reason to show no pull requests.
    let Ok(crew) = Crew::load(call) else { return };
    for row in rows {
        let sessions = behind(&crew, row, |project, number| {
            findings::writers(call, project, number)
        });
        if !sessions.is_empty() {
            row["sessions"] = json!(sessions);
        }
    }
}

/// The sessions behind `row`; `found` gives who left the findings on one, the last first.
fn behind(crew: &Crew, row: &Value, found: impl Fn(&str, f64) -> Vec<Value>) -> Vec<Value> {
    let project = row["project"].as_str().unwrap_or_default();
    let mut all = given(crew, project, &row["number"]);
    for session in worked(crew, row, project, found) {
        if all.iter().all(|s| s["id"] != session["id"]) {
            all.push(session);
        }
    }
    all
}

/// The separate chats a bot was given it in, newest first.
fn given(crew: &Crew, project: &str, number: &Value) -> Vec<Value> {
    let is_it = |r: &&Value| {
        let id = r["id"].as_str().unwrap_or_default();
        let pull = &r["pull"];
        pull["project"] == project
            && pull["number"].as_f64() == number.as_f64()
            && crew.heir(id) == id
    };
    let mut chats: Vec<&Value> = crew
        .records()
        .filter(|r| r.get("pull").is_some())
        .filter(is_it)
        .collect();
    chats.sort_by_key(|r| Reverse(r["startedAt"].as_str()));
    chats.into_iter().map(|r| link(crew, r, "chat")).collect()
}

/// The sessions that made or reviewed it.
fn worked(
    crew: &Crew,
    row: &Value,
    project: &str,
    found: impl Fn(&str, f64) -> Vec<Value>,
) -> Vec<Value> {
    if row["turn"] == "mine" || row["mine"] == true {
        let branch = row["branch"].as_str().unwrap_or_default();
        // Every session in the project's own folder is on these, and none of them made it.
        if ["", "main", "master"].contains(&branch) {
            return Vec::new();
        }
        let on = crew.on_branch(project, branch).into_iter();
        return on.map(|r| link(crew, r, "branch")).collect();
    }
    let number = row["number"].as_f64().unwrap_or_default();
    let mut reviews: Vec<&Value> = crew
        .records()
        .filter(|r| rounds::is_of(r, project, number))
        .collect();
    reviews.sort_by_key(|r| Reverse((r["review"]["round"].as_u64(), r["startedAt"].as_str())));
    let mut all: Vec<Value> = reviews.iter().map(|r| link(crew, r, "review")).collect();
    for wrote in found(project, number) {
        // Claude Code outside Mesa has no session to name.
        if wrote["id"] == "claude" || all.iter().any(|s| s["id"] == wrote["id"]) {
            continue;
        }
        let record = crew.record(wrote["id"].as_str().unwrap_or_default());
        all.push(match record {
            Some(record) => link(crew, record, "findings"),
            None => {
                let mut gone = wrote;
                gone["as"] = json!("findings");
                gone["gone"] = json!(true);
                gone
            }
        });
    }
    all
}

/// The session of `record`, and what it is to the pull request.
fn link(crew: &Crew, record: &Value, what: &str) -> Value {
    let mut link = named(crew, record);
    link["as"] = json!(what);
    // The board leaves out one that ended a day ago, and this state is its last.
    if record.get("endedAt").is_some() {
        link["ended"] = record["lastState"]["state"].clone();
    }
    link
}

/// Who the session of `record` is: its id, name and agent, and the bot it belongs to.
pub(super) fn named(crew: &Crew, record: &Value) -> Value {
    let id = record["id"].as_str().unwrap_or_default();
    let name = match (record.get("review"), record.as_object()) {
        // Its round and mode are no part of its name here.
        (Some(_), Some(record)) => store::label(record),
        _ => store::title(record, id),
    };
    let mut named = json!({"id": id, "name": name, "agent": record["agent"]});
    if let Some(bot) = crew.bot_of(id) {
        named["bot"] = json!(bot);
    }
    named
}

/// `row`'s sessions as the CLI prints them, such as `scout (review)`; empty without any.
pub(super) fn words(row: &Value) -> String {
    let all = row["sessions"].as_array().into_iter().flatten();
    let one = |s: &Value| {
        let name = ["bot", "name", "id"]
            .iter()
            .find_map(|key| s[*key].as_str());
        let what = s["as"].as_str().unwrap_or_default();
        format!("{} ({what})", name.unwrap_or_default())
    };
    all.map(one).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, at: u32, over: Value) -> Value {
        let mut record = json!({"id": id, "kind": "interactive", "project": "lantern-cove",
            "agent": "claude", "name": id, "startedAt": format!("2026-01-01T10:00:0{at}.000Z")});
        for (key, value) in over.as_object().unwrap() {
            record[key] = value.clone();
        }
        record
    }

    fn ids(records: Vec<Value>, row: Value) -> Vec<String> {
        let all = behind(&Crew::of(records), &row, |_, _| Vec::new());
        let id = |s: &Value| s["id"].as_str().unwrap().to_owned();
        all.iter().map(id).collect()
    }

    #[test]
    fn mine_has_the_sessions_on_its_branch_in_its_project_alone() {
        let on = |branch: &str| json!({"worktree": {"path": "/w", "branch": branch}});
        let records = || {
            vec![
                record("old", 1, on("feat/tide")),
                record("new", 2, json!({"gitBranch": "feat/tide"})),
                record(
                    "moved",
                    3,
                    json!({"worktree": {"path": "/w", "branch": "session/x"}, "gitBranch": "feat/tide"}),
                ),
                record(
                    "other-project",
                    4,
                    json!({"project": "my-app", "gitBranch": "feat/tide"}),
                ),
                record(
                    "with-it",
                    0,
                    json!({"project": "my-app", "additional": [
                        {"project": "lantern-cove", "worktree": {"path": "/x", "branch": "feat/tide"}}]}),
                ),
                record("other-branch", 5, on("feat/fog")),
                record("on-main", 6, json!({"gitBranch": "main"})),
                record(
                    "shell",
                    7,
                    json!({"agent": "terminal", "gitBranch": "feat/tide"}),
                ),
            ]
        };
        let mine = |branch: &str| json!({"project": "lantern-cove", "number": 3, "branch": branch, "turn": "mine"});
        assert_eq!(
            ids(records(), mine("feat/tide")),
            ["moved", "new", "old", "with-it"]
        );
        // It has a branch of its own, so it did not write the one it went to.
        let crew = Crew::of(records());
        assert_eq!(
            crew.author("lantern-cove", "feat/tide").unwrap()["id"],
            "new"
        );
        assert!(ids(records(), mine("main")).is_empty());
        let theirs =
            json!({"project": "lantern-cove", "number": 3, "branch": "feat/tide", "turn": "you"});
        assert!(ids(records(), theirs).is_empty());
    }
}
