//! What a Broker says of itself at `/about` (apps/broker/src/about.ts): that it is one, and which of its
//! parts are set up. A company checks its own with it.

use serde_json::{Value, json};

use super::connection::SOURCES;
use crate::cli::output::Failure;
use crate::shared::http::binary;
use crate::shared::untrusted::short;

/// The largest share any Broker takes, sealed: a row of its database holds no more (MAX_KB in
/// apps/broker/src/shares-limits.ts).
pub(crate) const SHARE_MOST: usize = 1_400_000;
const SECONDS: u64 = 10;

/// The Broker at `url`, by its parts: `sources`, `shareMaxBytes` (none without shared sessions),
/// `phone`, `notifications` and `feedback`. `details.reason` says why it is none.
pub(crate) fn look(url: &str) -> Result<Value, Failure> {
    let no = |reason: &str, why: String| Err(Failure::usage(why).with(json!({"reason": reason})));
    let Some(answer) = binary("GET", &format!("{url}/about"), &[], None, 10_000, SECONDS) else {
        let why = format!("Nothing answers at {url}. Check the address and your network.");
        return no("unreachable", why);
    };
    let said: Value = serde_json::from_slice(&answer.body).unwrap_or_default();
    if said["error"] == "bad_limits" {
        let what = said["message"].as_str().and_then(|m| short(m, 200));
        let what = what.unwrap_or_else(|| "one of its limits does not read".into());
        return no("bad_limits", format!("Your server does not start: {what}."));
    }
    if answer.status != 200 || said["broker"] != "mesa" {
        let why = format!(
            "What answers at {url} is not a Mesa server, or an old one. Check the address, or deploy the server again from the newest Mesa."
        );
        return no("not_a_broker", why);
    }
    let has = |source: &str| {
        let named = said["sources"].as_array().into_iter().flatten();
        named.into_iter().any(|name| name == source)
    };
    let sources = SOURCES.iter().filter(|(source, _)| has(source));
    let sources = sources.map(|(id, label)| json!({"id": id, "label": label}));
    let most = said["shareMaxBytes"].as_u64().map(|n| n as usize);
    Ok(json!({
        "sources": sources.collect::<Vec<_>>(),
        "shareMaxBytes": most.map(|n| n.min(SHARE_MOST)),
        "phone": said["phone"] == true,
        "notifications": said["notifications"] == true,
        "feedback": said["feedback"] == true,
    }))
}
