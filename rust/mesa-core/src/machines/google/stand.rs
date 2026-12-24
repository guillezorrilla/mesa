//! Where the making of a machine at Google stands: the part that comes next, what stopped it, and what it asks.

use serde_json::{Value, json};

use super::made::{At, Made};
use super::refused::Refused;

pub struct Stand {
    pub at: &'static str,
    pub message: String,
    /// What stopped it, by its id; none for the part that comes next or a question.
    pub why: Option<&'static str>,
    pub link: Option<(&'static str, String)>,
    /// What a page shows beside it: a map.
    pub more: Value,
}

impl Stand {
    pub fn new(at: &'static str, message: impl Into<String>, more: Value) -> Stand {
        Stand {
            at,
            message: message.into(),
            why: None,
            link: None,
            more,
        }
    }

    pub fn refused(at: &'static str, refused: Refused, more: Value) -> Stand {
        Stand {
            why: Some(refused.why),
            link: refused.link.map(|(label, url)| (label, url.to_owned())),
            ..Stand::new(at, refused.message, more)
        }
    }

    /// The part that comes next.
    pub fn part(name: &str, at: At) -> Stand {
        let message = match at {
            At::Network => "Close the network: only Google's own gateway may reach it.".to_owned(),
            At::Create => format!("Create {name}. Usually about a minute."),
            At::Connect => {
                "Connect this Mac to it, with a key made only for this machine.".to_owned()
            }
            At::Install => "Install Mesa on it, with tmux and git.".to_owned(),
        };
        Stand::new(at.id(), message, json!({"name": name}))
    }

    pub fn json(&self) -> Value {
        let mut data = self.more.clone();
        data["at"] = json!(self.at);
        data["message"] = json!(self.message);
        if let Some(why) = self.why {
            data["why"] = json!(why);
        }
        if let Some((label, url)) = &self.link {
            data["link"] = link_json(label, url);
        }
        data
    }
}

pub fn link_json(label: &str, url: &str) -> Value {
    json!({"label": label, "url": url})
}

/// Google's page of a project's machines.
pub fn instances_page(made: &Made) -> (&'static str, String) {
    let url = format!(
        "https://console.cloud.google.com/compute/instances?project={}",
        made.project
    );
    ("Open it at Google", url)
}
