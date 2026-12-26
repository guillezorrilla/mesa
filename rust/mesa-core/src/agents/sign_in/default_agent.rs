//! The profile's default agent on a machine: one that is signed in, when the one it names is not.

use serde_json::json;

use super::accounts::all;
use crate::cli::dispatch::Call;

/// Names another agent as the default when this one is not signed in here and that one is. On a Linux machine
/// alone, where the default came with the profile and the sign-ins did not.
pub fn settle(call: &Call) {
    if !crate::shared::system::linux() {
        return;
    }
    let Ok(config) = crate::profile::config::opened_own(call) else {
        return;
    };
    let agents = all();
    let is = |agent: &serde_json::Value| agent["signedIn"] == true;
    let now = agents
        .iter()
        .find(|one| one["agent"] == config["defaultAgent"]);
    // One that does not say whether it is signed in is left.
    let out = now.is_some_and(|one| one["installed"] == false || one["signedIn"] == false);
    if let Some(other) = agents.iter().find(|one| is(one)).filter(|_| out) {
        // One that cannot be set is the person's to choose.
        let _ = crate::profile::config_set::put(call, "defaultAgent", Some(json!(other["agent"])));
    }
}
