//! Where connecting a machine stands: the step it is at, and what stopped it or what it asks.

use serde_json::{Value, json};

use crate::cli::output::Failure;
use crate::machines::store::Machine;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum At {
    Reach,
    Trust,
    SignIn,
    Install,
    Check,
}

impl At {
    fn id(self) -> &'static str {
        match self {
            At::Reach => "reach",
            At::Trust => "trust",
            At::SignIn => "sign-in",
            At::Install => "install",
            At::Check => "check",
        }
    }
}

/// What only the person can give.
pub(super) enum Needs {
    /// A yes to the key the machine answers with.
    Yes {
        fingerprint: String,
    },
    Password,
    /// A yes to the command that installs Mesa, which runs in a terminal.
    Install {
        command: String,
    },
}

pub(super) struct Stop {
    pub at: At,
    pub needs: Option<Needs>,
    /// What failed, by its id; none for a question alone.
    pub why: Option<String>,
    pub message: String,
}

impl Stop {
    pub fn failed(at: At, why: &str, message: impl Into<String>) -> Stop {
        Stop {
            at,
            needs: None,
            why: Some(why.to_owned()),
            message: message.into(),
        }
    }

    pub fn asks(at: At, needs: Needs, message: impl Into<String>) -> Stop {
        Stop {
            at,
            needs: Some(needs),
            why: None,
            message: message.into(),
        }
    }

    fn why_of(failure: &Failure) -> &str {
        let details = failure.details.as_ref();
        details
            .and_then(|details| details["why"].as_str())
            .unwrap_or("no-answer")
    }

    /// Whether `failure`, of a connection, is mended by installing Mesa.
    pub fn installs(failure: &Failure) -> bool {
        Stop::why_of(failure) == "no-mesa"
    }

    /// Why a connection failed (unreached.rs), at the step it belongs to.
    pub fn of(failure: Failure) -> Stop {
        let why = Stop::why_of(&failure).to_owned();
        let at = match why.as_str() {
            "changed" | "unknown" => At::Trust,
            "denied" => At::SignIn,
            "stopped" => At::Check,
            _ => At::Reach,
        };
        Stop::failed(at, &why, failure.message)
    }
}

pub(super) struct Stand<'a> {
    pub machine: &'a Machine,
    /// None when it is connected.
    pub stop: Option<Stop>,
}

impl Stand<'_> {
    pub fn json(&self) -> Value {
        let mut data = json!({
            "name": self.machine.name,
            "to": self.machine.way.to_string(),
            "at": self.stop.as_ref().map_or("done", |stop| stop.at.id()),
            "message": self.words(),
        });
        let Some(stop) = &self.stop else {
            return data;
        };
        if let Some(why) = &stop.why {
            data["why"] = json!(why);
        }
        match &stop.needs {
            None => {}
            Some(Needs::Yes { fingerprint }) => {
                data["needs"] = json!("yes");
                data["fingerprint"] = json!(fingerprint);
            }
            Some(Needs::Password) => data["needs"] = json!("password"),
            Some(Needs::Install { command }) => {
                data["needs"] = json!("install");
                data["command"] = json!(command);
            }
        }
        data
    }

    pub fn words(&self) -> String {
        match &self.stop {
            Some(stop) => stop.message.clone(),
            None => format!(
                "{0} is connected: mesa --machine {0} runs a command there",
                self.machine.name
            ),
        }
    }
}
