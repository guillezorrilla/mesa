//! What a machine says of itself, for the steps it still needs.

use serde_json::Value;

use crate::cli::output::Failure;
use crate::machines::link::{self, Link};

/// What the machine says of itself.
#[derive(Default)]
pub(in crate::machines) struct Seen {
    pub version: String,
    pub doctor: Value,
    pub agents: Value,
    pub projects: Value,
    pub phone: Value,
}

impl Seen {
    pub fn read(link: &mut Link) -> Result<Seen, Failure> {
        let mut ask = |args: &[&str]| -> Result<Value, Failure> {
            let reply = link.ask(args, String::new)?.ok_or_else(|| {
                Failure::new("machine_away", "Mesa there is being replaced: try again")
            })?;
            // One it cannot answer yet, as with no profile, has nothing to show.
            Ok(link::read(&reply).unwrap_or(Value::Null))
        };
        Ok(Seen {
            doctor: ask(&["doctor"])?,
            agents: ask(&["agents", "accounts"])?,
            projects: ask(&["projects"])?,
            phone: ask(&["phone", "status"])?,
            version: link.version.clone(),
        })
    }

    /// Its version, and what its own doctor finds when that is this Mac's version: another one may not know
    /// what is asked.
    pub fn doctor(link: &mut Link) -> Result<Seen, Failure> {
        let mut seen = Seen {
            version: link.version.clone(),
            ..Seen::default()
        };
        if seen.version == crate::cli::table::table().version
            && let Some(reply) = link.ask(&["doctor"], String::new)?
        {
            seen.doctor = link::read(&reply).unwrap_or(Value::Null);
        }
        Ok(seen)
    }

    /// Whether doctor's check `name` is fine, and what it says when not.
    pub fn check(&self, name: &str) -> (bool, String) {
        let checks = self.doctor["checks"].as_array();
        let found = checks.and_then(|all| all.iter().find(|c| c["name"] == name));
        found.map_or((false, String::new()), |c| {
            let hint = c["hint"].as_str().unwrap_or_default().to_owned();
            (c["ok"] == true, hint)
        })
    }
}
