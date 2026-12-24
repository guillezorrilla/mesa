//! What `mesa doctor` looks at on Linux alone: the secrets' files, whether what Mesa runs goes on with
//! nobody signed in, and whether a restart's sessions are opened again.

use serde_json::{Value, json};

use crate::shared::{keychain, launch_agent};

pub(super) fn checks(profile: &str) -> Vec<Value> {
    let lingering = launch_agent::unattended();
    let home = crate::profile::context::home();
    let again = launch_agent::installed(&home, launch_agent::RESUME, profile);
    let mut checks = vec![
        json!({
            "name": "lingering",
            "ok": lingering.is_none(),
            "hint": lingering
                .map(|why| format!("tmux with its sessions, and what Mesa runs by itself: {why}"))
                .unwrap_or_default(),
        }),
        json!({
            "name": "restart",
            "ok": again,
            "hint": match again {
                true => "",
                false => "the sessions a restart of this machine ends are not opened again: run `mesa automations install`",
            },
        }),
    ];
    checks.extend(keychain::check().map(|found| {
        json!({
            "name": "secrets",
            "ok": found.refused.is_none(),
            "path": found.path,
            "hint": found.refused.unwrap_or_default(),
        })
    }));
    checks
}
