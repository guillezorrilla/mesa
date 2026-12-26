//! Whose context a decision call may use (decisions/scope.ts `decisionBinding` over
//! vault/mount/binding.ts `vaultBinding`): inside a Mesa window its own session only, outside one
//! the session named, bound as the vault server binds (vault/mcp/binding.rs); a stopped, removed or
//! foreign session is refused.

use serde_json::{Map, Value};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

type Record = Map<String, Value>;

/// service.ts `bound`: the live session, or the usage error saying why none, as core throws it.
pub fn bound(call: &Call, given: Option<&str>) -> Result<Record, Failure> {
    match binding(call, given) {
        Some(Ok(s)) => Ok(s),
        Some(Err(why)) => Err(Failure::new("usage", why)),
        // vaultBinding's store.find threw on the session's record.
        None => {
            let id = crate::profile::context::window_id().or(given.map(str::to_owned));
            let dir = crate::profile::context::path_of(call, "sessions");
            let failure = crate::cli::commands::unreadable(
                std::path::Path::new(&dir),
                &id.unwrap_or_default(),
            );
            let message = format!("session binding failed: {}", failure.message);
            Err(Failure::new("usage", message))
        }
    }
}

/// `decisionBinding(ctx, given)`: the live session, or why none (a usage refusal). `None` for
/// a record this port cannot read.
pub fn binding(call: &Call, given: Option<&str>) -> Option<Result<Record, String>> {
    let profile = crate::profile::context::current(call);
    let given = given.filter(|g| !g.is_empty());
    let caller = crate::profile::context::window_id();
    if let (Some(c), Some(g)) = (&caller, given)
        && g != c
    {
        return Some(Err(format!(
            "session {c} uses only its own context, not session {g}'s"
        )));
    }
    let Some(id) = caller.clone().or(given.map(str::to_owned)) else {
        return Some(Err(
            "not in a Mesa session: name one with --session <id>".into()
        ));
    };
    // Outside a window the session named, as this profile's.
    let window_profile = match caller {
        Some(_) => std::env::var("MESA_PROFILE").ok(),
        None => Some(profile),
    };
    match crate::vault::mcp::binding::binding(call, &id, window_profile.as_deref())? {
        Ok(session) => Some(Ok(session)),
        Err(crate::vault::mcp::binding::Unbound::Refused(why)) => Some(Err(why)),
        Err(crate::vault::mcp::binding::Unbound::Threw(message)) => {
            Some(Err(format!("session binding failed: {message}")))
        }
    }
}
