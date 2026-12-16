//! The keys under which the run ledger keeps what was seen of one bot in one place.

use serde_json::Value;

/// The start of every key of one bot in one place.
pub(crate) struct Keys(String);

impl Keys {
    pub fn of(bot: &Value, place: &str) -> Keys {
        let id = bot["id"].as_str().unwrap_or_default();
        Keys(format!("asks:{id}:{place}:"))
    }

    /// What each of them starts with.
    pub fn prefix(&self) -> &str {
        &self.0
    }

    /// Since when the view `name` is watched.
    pub fn view(&self, name: &str) -> String {
        format!("{}view:{}", self.0, name.trim().to_lowercase())
    }

    /// Since when the project's pull requests are watched.
    pub fn pulls(&self) -> String {
        format!("{}prs", self.0)
    }

    /// What the stamp of each ticket starts with; the ticket's id follows.
    pub fn tickets(&self) -> String {
        format!("{}t:", self.0)
    }

    /// The stamp of the ticket `id` at its last look.
    pub fn ticket(&self, id: &str) -> String {
        format!("{}{id}", self.tickets())
    }

    /// When the bot's label was put on the ticket `id`.
    pub fn label(&self, id: &str) -> String {
        format!("{}l:{id}", self.0)
    }

    /// When the comment `id` was taken as an ask.
    pub fn comment(&self, id: &str) -> String {
        format!("{}c:{id}", self.0)
    }

    /// Why a ticket did not read.
    pub fn problem(&self) -> String {
        format!("{}problem", self.0)
    }
}
