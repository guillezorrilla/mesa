//! What `mesa doctor` looks at on Linux alone: the secrets' files, and whether Mesa's services go on with
//! nobody signed in.

use serde_json::{Value, json};

use crate::shared::{keychain, launch_agent};

pub(super) fn checks() -> Vec<Value> {
    let lingering = launch_agent::unattended();
    let mut checks = vec![json!({
        "name": "lingering",
        "ok": lingering.is_none(),
        "hint": lingering.map(|why| format!("what Mesa runs by itself: {why}")).unwrap_or_default(),
    })];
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
