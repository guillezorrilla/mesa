//! Whether a Terminal still owns the native conversation Mesa recorded.
use crate::cli::dispatch::Call;
use serde_json::{Map, Value};
use std::path::Path;

pub(crate) fn conflicts(
    call: &Call,
    current: &Map<String, Value>,
    events: &[Value],
) -> Option<(bool, bool)> {
    let id = current.get("id")?.as_str()?;
    let agent = current.get("agent")?.as_str()?;
    // An Antigravity window's newest conversation, which a /clear changes.
    let newest = if agent == "antigravity" {
        let logs = crate::profile::context::path(call, "logs")?;
        let log = Path::new(&logs).join(format!("{id}.agy.log"));
        crate::hooks::antigravity::conversation(log.to_str()?, true)
    } else {
        None
    };
    let identity = |name: &str| events.iter().any(|e| e["event"] == name);
    let changed = identity("SessionIdentityChanged")
        || current
            .get("agentSessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .zip(newest.as_deref())
            .is_some_and(|(own, newest)| own != newest);
    let ambiguous = !changed && identity("SessionIdentityAmbiguous");
    Some((changed, ambiguous))
}
