//! Which bot a session belongs to: its Home's record names the bot, as that of each Slack thread it
//! answers does, and every session started under one is that bot's too.

pub mod guard;
pub mod workers;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// The profile's session records and where each reports now.
pub(crate) struct Crew {
    records: HashMap<String, Value>,
    parents: HashMap<String, Option<String>>,
}

pub(crate) fn sessions(call: &Call) -> PathBuf {
    crate::profile::context::path_of(call, "sessions").into()
}

/// The board's rows, each session with the state it is in now.
pub(crate) fn board(call: &Call) -> Result<Vec<Value>, Failure> {
    if crate::sessions::board::list::empty(call).is_some() {
        return Ok(Vec::new());
    }
    let rows = crate::sessions::board::look::rows(call, "board")
        .ok_or_else(|| Failure::internal("the board does not read"))?;
    Ok(rows?)
}

impl Crew {
    pub fn load(call: &Call) -> Result<Crew, Failure> {
        let dir = sessions(call);
        let records = crate::sessions::record::store::readable(&dir).ok_or_else(|| {
            Failure::internal(crate::cli::commands::unlisted(&dir.display().to_string()))
        })?;
        Ok(Crew::of(records.into_iter().map(Value::Object).collect()))
    }

    pub fn of(records: Vec<Value>) -> Crew {
        let parents = crate::sessions::board::successors::parents_now(&records)
            .into_iter()
            .collect();
        let id = |r: &Value| r["id"].as_str().unwrap_or_default().to_owned();
        Crew {
            records: records.into_iter().map(|r| (id(&r), r)).collect(),
            parents,
        }
    }

    /// The bot session `id` belongs to: its own, or that of the nearest session above it.
    pub fn bot_of(&self, id: &str) -> Option<&str> {
        self.chat_of(id)?["bot"].as_str()
    }

    /// The bot's own conversation session `id` is or was started under: its Home, a Slack thread's,
    /// a check's or a separate chat.
    pub fn chat_of(&self, id: &str) -> Option<&Value> {
        let mut seen = HashSet::new();
        let mut at = id;
        while seen.insert(at) {
            let record = self.records.get(at)?;
            if record["bot"].is_string() {
                return Some(record);
            }
            at = self.parents.get(at)?.as_deref()?;
        }
        None
    }

    /// Whether session `id` was started under `above`, at once or further down.
    pub fn is_under(&self, id: &str, above: &str) -> bool {
        let up = std::iter::successors(Some(id), |at| self.parents.get(*at)?.as_deref());
        // A chain is never longer than the records.
        up.take(self.records.len()).skip(1).any(|at| at == above)
    }

    /// The groups its sessions were ever started for, each by the id of its chat.
    pub(crate) fn group_chats(&self) -> impl Iterator<Item = &str> {
        self.records.values().filter_map(|r| r["botGroup"].as_str())
    }

    /// The sessions under `id` not over yet.
    fn under<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a Value> {
        self.records.values().filter(move |r| {
            !is_over(r)
                && r["id"]
                    .as_str()
                    .is_some_and(|child| self.is_under(child, id))
        })
    }

    /// Whether an agent's session under `id` has not ended: a Setup's shell stays open and is none.
    pub(crate) fn open_under(&self, id: &str) -> bool {
        self.under(id).any(|r| r["agent"] != "terminal")
    }

    /// The sessions of an agent under `id` that have not ended.
    pub(crate) fn open_workers<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a str> {
        let agents = self.under(id).filter(|r| r["agent"] != "terminal");
        agents.filter_map(|r| r["id"].as_str())
    }

    /// Whether a session under `id` is `at_work`, by the board's `rows`.
    pub(crate) fn at_work_under(&self, id: &str, rows: &[Value]) -> bool {
        self.under(id).any(|r| {
            let row = rows.iter().find(|row| row["id"] == r["id"]).unwrap_or(r);
            at_work(row)
        })
    }

    /// The session that hears what came of what session `by` asked the person for `bot`: the one
    /// that asked, while it is of that bot and was not closed or ended, else its Home.
    pub(crate) fn asker(&self, bot: &str, by: &str) -> Option<&Value> {
        let by = self.heir(by);
        let open = |r: &&Value| !is_over(r) && r["sleeping"]["closed"] != true;
        let asked = self.record(by).filter(open);
        asked
            .filter(|_| self.bot_of(by) == Some(bot))
            .or_else(|| self.home(bot))
    }

    /// The session that carries on the work of `id` now: itself, or the last it was handed off to or
    /// resumed as.
    pub fn heir<'a>(&'a self, id: &'a str) -> &'a str {
        let mut heir = id;
        // A chain is never longer than the records.
        for _ in 0..self.records.len() {
            let carries = |r: &&Value| r["handoffFrom"] == heir || r["resumedFrom"] == heir;
            let newest = |r: &&Value| r["startedAt"].as_str().unwrap_or_default().to_owned();
            let next = self.records.values().filter(carries).max_by_key(newest);
            match next.and_then(|r| r["id"].as_str()) {
                Some(next) => heir = next,
                None => break,
            }
        }
        heir
    }

    pub fn record(&self, id: &str) -> Option<&Value> {
        self.records.get(id)
    }

    /// The bot whose session runs this mesa.
    pub fn caller_bot(&self) -> Option<&str> {
        self.bot_of(&crate::profile::context::window_id()?)
    }

    /// Its record among `bots`, when it has one still.
    pub(crate) fn caller_in<'a>(&self, bots: &'a [Value]) -> Option<&'a Value> {
        crate::bots::store::position(bots, self.caller_bot()?).map(|at| &bots[at])
    }

    /// The Home of `bot`: the newest session not over yet that names it and is no Slack thread's or
    /// separate chat.
    pub fn home(&self, bot: &str) -> Option<&Value> {
        self.chat(bot, &Value::Null)
    }

    /// The newest session not over yet that `bot` answers the Slack thread `slack` in, as a
    /// record keeps it; with null, its Home.
    pub fn chat(&self, bot: &str, slack: &Value) -> Option<&Value> {
        let mut live = self.live(bot).into_iter();
        live.find(|r| {
            r["bot"] == bot && r["slack"] == *slack && !is_check(r) && !is_separate(r) && !is_run(r)
        })
    }

    /// Every session of `bot` there was: each Home it had and the sessions under them.
    pub fn all(&self, bot: &str) -> Vec<&str> {
        let ids = self.records.keys().map(String::as_str);
        ids.filter(|id| self.bot_of(id) == Some(bot)).collect()
    }

    pub fn records(&self) -> impl Iterator<Item = &Value> {
        self.records.values()
    }

    /// The sessions that work on `branch` of `project`, newest first: in a worktree made for it, also
    /// one of an additional project, or where their agent went to it.
    pub fn on_branch(&self, project: &str, branch: &str) -> Vec<&Value> {
        let on = |r: &&Value| {
            let mut more = r["additional"].as_array().into_iter().flatten();
            let own = r["worktree"]["branch"] == branch || r["gitBranch"] == branch;
            (r["project"] == project && own
                || more.any(|a| a["project"] == project && a["worktree"]["branch"] == branch))
                && r["kind"] == "interactive"
                && r["agent"] != "terminal"
                // A review's worktree is on the branch of the pull request it reads.
                && r.get("review").is_none()
                // A Slack thread, a check or a separate chat only borrows its bot's branch, unless the
                // person handed it a worktree.
                && !is_check(r)
                && !(is_separate(r) && r["worktree"].is_null())
                && r.get("slack").is_none()
        };
        let mut found: Vec<&Value> = self.records().filter(on).collect();
        found.sort_by_key(|r| std::cmp::Reverse((r["startedAt"].as_str(), r["id"].as_str())));
        found
    }

    /// The session that wrote `branch` of `project`: the newest, before that one that has not ended.
    /// One with a worktree of its own only looks at another branch it goes to.
    pub fn author(&self, project: &str, branch: &str) -> Option<&Value> {
        let mut on = self.on_branch(project, branch);
        on.retain(|r| {
            let own = r["worktree"]["branch"].as_str().or(r["gitBranch"].as_str());
            r["project"] == project && own == Some(branch)
        });
        on.iter().find(|r| !is_over(r)).or(on.first()).copied()
    }

    /// The sessions of `bot` not over yet, newest first, so a child comes before its parent.
    pub fn live(&self, bot: &str) -> Vec<&Value> {
        let mut live: Vec<&Value> = self
            .records
            .iter()
            .filter(|(id, r)| !is_over(r) && self.bot_of(id) == Some(bot))
            .map(|(_, r)| r)
            .collect();
        live.sort_by_key(|r| std::cmp::Reverse((r["startedAt"].as_str(), r["id"].as_str())));
        live
    }
}

/// The bot whose session runs this mesa, when it is one `which` takes.
pub(crate) fn caller(
    call: &Call,
    which: impl FnMut(&Value) -> bool,
) -> Result<Option<Value>, Failure> {
    if crate::profile::context::window_id().is_none() {
        return Ok(None);
    }
    let mut bots = crate::bots::store::list(call)?;
    bots.retain(which);
    if bots.is_empty() {
        return Ok(None);
    }
    Ok(Crew::load(call)?.caller_in(&bots).cloned())
}

/// Whether the session of `row`, as the board has it, works or waits on the person.
pub(crate) fn at_work(row: &Value) -> bool {
    row["lastState"]["state"] == "working" || crate::sessions::input::send::waiting(row)
}

/// Whether `r` is a bot's Home, not one of its Slack threads or separate chats or a session under them.
pub(crate) fn is_home(r: &Value) -> bool {
    r["bot"].is_string()
        && r.get("slack").is_none()
        && !is_check(r)
        && !is_separate(r)
        && !is_run(r)
}

/// Whether `r` is a separate chat the person started with a bot (bots/home/chats.rs).
pub(crate) fn is_separate(r: &Value) -> bool {
    r["bot"].is_string() && r["botChat"] == true
}

/// Whether `r` is a headless run that is the bot's only for what it costs (bots/memory/upkeep.rs).
pub(crate) fn is_run(r: &Value) -> bool {
    r["kind"] == "run"
}

pub(crate) fn is_check(r: &Value) -> bool {
    r["bot"].is_string() && r["automation"].is_object()
}

pub(crate) fn is_over(r: &Value) -> bool {
    crate::shared::formats::js_json::truthy(&r["endedAt"])
}

/// The board's `rows`, each session of a bot naming it and its Home saying so; those of a bot that keeps out of the
/// Sessions list only with `all`.
pub(crate) fn marked(call: &Call, mut rows: Vec<Value>, all: bool) -> Result<Vec<Value>, Failure> {
    // Most profiles have no bot, and the board is read often.
    if rows.is_empty() {
        return Ok(rows);
    }
    let bots = crate::bots::store::list(call)?;
    if bots.is_empty() {
        return Ok(rows);
    }
    let crew = Crew::load(call)?;
    for row in &mut rows {
        let id = row["id"].as_str().unwrap_or_default().to_owned();
        if let Some(bot) = crew.bot_of(&id) {
            row["bot"] = bot.into();
            if is_home(&crew.records[&id]) {
                row["home"] = true.into();
            }
        }
    }
    rows.retain(|row| {
        let bot = bots.iter().find(|b| b["name"] == row["bot"]);
        all || bot.is_none_or(|b| b["showInSessions"] == true)
    });
    Ok(rows)
}

/// Refuses `what` from a bot's own session: a bot cannot change itself or another.
pub(crate) fn refuse_from_a_bot(crew: &Crew, what: &str) -> Result<(), Failure> {
    let Some(bot) = crew.caller_bot() else {
        return Ok(());
    };
    let message = format!("{what} is the person's: {bot}, a bot, cannot do it from its session");
    Err(Failure::usage(message))
}

/// Every session that names the bot `old` names it `new`.
pub(crate) fn rename(dir: &Path, crew: &Crew, old: &str, new: &str) -> Result<(), Failure> {
    for (id, _) in crew.records.iter().filter(|(_, r)| r["bot"] == old) {
        crate::sessions::record::store::edit(dir, id, |r| {
            r.insert("bot".into(), new.into());
            true
        })
        .ok_or_else(|| {
            let message = format!("{old} is now {new}, but session {id} still names {old}");
            Failure::internal(message)
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_answer_is_for_the_session_that_carries_on() {
        let crew = Crew::of(vec![
            json!({"id": "asks0001", "startedAt": "1"}),
            json!({"id": "next0001", "handoffFrom": "asks0001", "startedAt": "2"}),
            json!({"id": "last0001", "resumedFrom": "next0001", "startedAt": "3"}),
        ]);
        assert_eq!(crew.heir("asks0001"), "last0001");
        assert_eq!(crew.heir("none0001"), "none0001");
    }

    #[test]
    fn a_slack_thread_has_a_session_that_is_never_the_home() {
        let slack = |thread: &str| json!({"channel": "C0COVE", "thread": thread});
        let crew = Crew::of(vec![
            json!({"id": "home0001", "bot": "scout", "startedAt": "1"}),
            json!({"id": "asks0001", "bot": "scout", "slack": slack("1.1"), "startedAt": "2"}),
            json!({"id": "asks0002", "bot": "scout", "slack": slack("2.2"), "startedAt": "3"}),
            json!({"id": "work0001", "parent": "asks0002", "startedAt": "4"}),
            json!({"id": "chat0001", "bot": "scout", "botChat": true, "startedAt": "5"}),
            json!({"id": "tidy0001", "bot": "scout", "kind": "run", "startedAt": "6"}),
        ]);
        let id = |r: Option<&Value>| r.map(|r| r["id"].clone());
        assert_eq!(id(crew.home("scout")), Some(json!("home0001")));
        assert_eq!(
            id(crew.chat("scout", &slack("1.1"))),
            Some(json!("asks0001"))
        );
        assert_eq!(id(crew.chat("scout", &slack("3.3"))), None);
        assert_eq!(crew.bot_of("work0001"), Some("scout"));
    }

    #[test]
    fn a_session_belongs_to_the_bot_of_the_home_above_it() {
        let crew = Crew::of(vec![
            json!({"id": "home0001", "bot": "scout", "startedAt": "1"}),
            json!({"id": "work0001", "parent": "home0001", "startedAt": "2"}),
            json!({"id": "help0001", "parent": "work0001", "startedAt": "3"}),
            json!({"id": "done0001", "parent": "home0001", "startedAt": "4", "endedAt": "5"}),
            json!({"id": "mine0001", "startedAt": "5"}),
        ]);
        assert_eq!(crew.bot_of("help0001"), Some("scout"));
        assert_eq!(crew.bot_of("mine0001"), None);
        assert_eq!(crew.bot_of("none0001"), None);
        let live: Vec<&str> = crew
            .live("scout")
            .iter()
            .filter_map(|r| r["id"].as_str())
            .collect();
        assert_eq!(live, ["help0001", "work0001", "home0001"]);
    }
}
