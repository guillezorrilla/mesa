//! The bots and Automations whose project is at a host this machine cannot get on with.

use std::path::Path;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// Each of the profile, on or off, whose project `stuck` gives a host for.
pub fn all(call: &Call, stuck: impl Fn(&str) -> Option<String>) -> Result<Vec<Value>, Failure> {
    let rules = crate::profile::context::path_of(call, "automations");
    let rules = crate::automations::rules::rules(Path::new(&rules))?;
    let bots = crate::bots::store::list(call)?;
    let bots = bots
        .iter()
        .map(|bot| ("bot", bot, !crate::bots::store::is_paused(bot)));
    let rules = rules
        .iter()
        .map(|rule| ("automation", rule, rule["enabled"] == true));
    let all = bots.chain(rules).filter_map(|(kind, one, on)| {
        let project = one["project"].as_str()?;
        let host = stuck(project)?;
        Some(json!({"kind": kind, "name": one["name"], "project": project, "host": host, "on": on}))
    });
    Ok(all.collect())
}
