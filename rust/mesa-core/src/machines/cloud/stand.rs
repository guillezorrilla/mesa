//! Where the making of a machine at a cloud stands: the part that comes next, what stopped it, and what it asks.

use serde_json::{Value, json};

use super::Words;
use super::made::At;
use super::refused::Refused;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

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
    pub fn part(name: &str, at: At, words: &Words) -> Stand {
        let message = match at {
            At::Network => format!("Close the network: only {} may reach it.", words.only),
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

/// Signed in, with a way to pay: what there is to choose from.
pub fn choose(more: Value) -> Stand {
    let message = "Choose a name and a place. It costs money until you delete it.";
    Stand::new("choose", message, more)
}

/// Each place by the cloud's id for it, and as a person knows it.
type Places = [(&'static str, &'static str)];

pub fn places(all: &Places) -> Value {
    all.iter()
        .map(|(zone, name)| json!({"zone": zone, "name": name}))
        .collect()
}

/// The place the person chose, or the first.
pub fn place(call: &Call, all: &Places) -> Result<&'static str, Failure> {
    let given = call.values.value("place").unwrap_or(all[0].0);
    let known = all.iter().find(|(zone, _)| *zone == given);
    known.map(|(zone, _)| *zone).ok_or_else(|| {
        let all: Vec<&str> = all.iter().map(|(zone, _)| *zone).collect();
        Failure::usage(format!("no place {given}: {}", all.join(", ")))
    })
}

/// The id of who pays, of those that can.
pub fn payer(call: &Call, open: &[Value]) -> Result<String, Failure> {
    let ids: Vec<&str> = open.iter().filter_map(|one| one["id"].as_str()).collect();
    match (call.values.value("billing"), ids.as_slice()) {
        (Some(given), ids) if ids.contains(&given) => Ok(given.to_owned()),
        (None, [one]) => Ok((*one).to_owned()),
        _ => Err(Failure::usage(format!(
            "say who pays, with --billing: {}",
            ids.join(", ")
        ))),
    }
}

pub fn link_json(label: &str, url: &str) -> Value {
    json!({"label": label, "url": url})
}
