//! What a Broker says of itself at `/about` (apps/broker/src/about.ts): that it is one, and which of its
//! parts are set up. A company checks its own with it.

use serde_json::{Value, json};

use super::connection::SOURCES;
use crate::cli::output::Failure;
use crate::shared::net::http::binary;
use crate::shared::text::untrusted::short;

/// The largest share any Broker takes, sealed: a row of its database holds no more (MAX_KB in
/// apps/broker/src/shares/limits.ts).
pub(crate) const SHARE_MOST: usize = 1_400_000;
const SECONDS: u64 = 10;

/// The Broker at `url`, by its parts: `sources`, `shareMaxBytes` (none without shared sessions)
/// and `phone`. `details.reason` says why it is none.
pub(crate) fn look(url: &str) -> Result<Value, Failure> {
    let no = |reason: &str, why: String| Err(Failure::usage(why).with(json!({"reason": reason})));
    let Some(answer) = binary("GET", &format!("{url}/about"), &[], None, 10_000, SECONDS) else {
        let why = format!("Nothing answers at {url}. Check the address and your network.");
        return no("unreachable", why);
    };
    let said: Value = serde_json::from_slice(&answer.body).unwrap_or_default();
    if let Some(why) = bad_limits(url, &said) {
        return no("bad_limits", why);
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
    }))
}

/// Why the Broker at `url` answers nothing but this, when `said` is that a limit of its own does not read.
pub(crate) fn bad_limits(url: &str, said: &Value) -> Option<String> {
    let what = said["reason"].as_str().and_then(|why| short(why, 200));
    let what = what.unwrap_or_else(|| "one of its limits does not read".into());
    let why = format!("The server at {url} does not start: {what}.");
    (said["error"] == "bad_limits").then_some(why)
}

/// Whether the Broker that `about` tells of has an app for `source`.
pub(crate) fn has(about: &Value, source: &str) -> bool {
    let mut named = about["sources"].as_array().into_iter().flatten();
    named.any(|named| named["id"] == source)
}
