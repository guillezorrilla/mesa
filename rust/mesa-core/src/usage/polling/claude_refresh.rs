//! Claude Code's Plan limits read again through a session (`mesa usage limits --refresh` with its
//! polling off): `/usage` sent to an idle Structured session, whose host keeps the reply
//! (usage/limits/plan_limits.rs).

use std::path::Path;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;

/// How long a refresh waits for Claude's `/usage` reply.
const REFRESH_MS: u64 = 15_000;

/// An idle Structured Claude Code session whose host answers, by its record.
fn idle_structured_claude(call: &Call) -> Option<String> {
    let dir = crate::profile::context::path_of(call, "sessions");
    let hosts = crate::profile::context::path_of(call, "hosts");
    let records = crate::sessions::record::store::readable(Path::new(&dir))?;
    records.into_iter().find_map(|r| {
        let id = r.get("id")?.as_str()?;
        let idle = r.get("agent")? == "claude"
            && r.get("view").and_then(Value::as_str) == Some("structured")
            && r.get("endedAt").is_none()
            && r.get("sleeping").is_none()
            && r.get("lastState")?["state"] == "idle";
        let socket = Path::new(&hosts).join(format!("{id}.sock"));
        let answers =
            || crate::sessions::host::client::ask(&socket, r#"{"type":"ping"}"#).is_some();
        (idle && answers()).then(|| id.to_owned())
    })
}

/// `/usage` sent to an idle Structured Claude Code session, and its reply waited
/// for; what happened, for the answer.
pub fn refresh(call: &Call, file: &Path) -> Value {
    let Some(id) = idle_structured_claude(call) else {
        let none = "no idle Structured Claude Code session to run /usage in";
        return crate::usage::polling::provider_poll::outcome("claude", Some(none));
    };
    let read_at = || {
        let readings = crate::shared::state::read_object(file);
        readings.get("claude").map(|c| c["at"].clone())
    };
    let before = read_at();
    // Sent as the chat's Check usage sends it (mesa send: its guardrail and refusals).
    let flags = crate::sessions::input::send::Flags {
        no_from: true,
        ..Default::default()
    };
    let sent = crate::cli::output::quietly(|| {
        crate::sessions::input::send::sent_with(call, &id, "/usage", None, flags)
    })
    .is_some_and(|sent| sent.is_ok());
    let mut waited = 0;
    while sent && waited < REFRESH_MS {
        if read_at() != before {
            return json!({"agent": "claude", "read": true, "session": id});
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
        waited += 200;
    }
    let reason = if sent {
        "its /usage reply did not come in 15 s"
    } else {
        "mesa send refused /usage"
    };
    json!({"agent": "claude", "read": false, "session": id, "reason": reason})
}
