//! The keys under which the run ledger keeps what was seen of one bot in one place.

use serde_json::Value;

/// The start of every key of one bot in one place, and of those that are of one of its projects alone:
/// what was asked is known in all of them, as two can follow the same view.
pub(crate) struct Keys {
    all: String,
    own: String,
}

impl Keys {
    /// Those for `project`; the main one's with none, and when `project` is it.
    pub fn of(bot: &Value, place: &str, project: Option<&str>) -> Keys {
        let id = bot["id"].as_str().unwrap_or_default();
        let all = format!("asks:{id}:{place}:");
        let other = project.filter(|p| crate::bots::projects::others(bot).contains(p));
        let own = match other {
            Some(project) => format!("{all}@{project}:"),
            None => all.clone(),
        };
        Keys { all, own }
    }

    /// The start of every key that is of another project than the main one alone.
    pub fn others(bot: &Value, place: &str) -> String {
        format!("{}@", Keys::of(bot, place, None).all)
    }

    /// What each of them starts with.
    pub fn prefix(&self) -> &str {
        &self.all
    }

    /// Since when the view `name` is watched.
    pub fn view(&self, name: &str) -> String {
        format!("{}view:{}", self.own, name.trim().to_lowercase())
    }

    /// Since when the project's pull requests are watched.
    pub fn pulls(&self) -> String {
        format!("{}prs", self.own)
    }

    /// What the stamp of each ticket starts with; the ticket's id follows.
    pub fn tickets(&self) -> String {
        format!("{}t:", self.own)
    }

    /// The stamp of the ticket `id` at its last look.
    pub fn ticket(&self, id: &str) -> String {
        format!("{}{id}", self.tickets())
    }

    /// When the bot's label was put on the ticket `id`.
    pub fn label(&self, id: &str) -> String {
        format!("{}l:{id}", self.all)
    }

    /// When the comment `id` was taken as an ask.
    pub fn comment(&self, id: &str) -> String {
        format!("{}c:{id}", self.all)
    }

    /// Why a ticket did not read.
    pub fn problem(&self) -> String {
        format!("{}problem", self.own)
    }
}
