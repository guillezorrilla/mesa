//! The link that opens a bot, a group or an item in the app, which packages/core/src/bots/uri.ts
//! reads. It only opens a screen.

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::shared::net::http::encode_uri_component as encode;

/// `mesa://<kind>/<id>` for this profile; `kind` is `bot`, `bot-group` or `bot-item`.
pub(crate) fn of(call: &Call, kind: &str, id: &Value) -> String {
    let profile = crate::profile::context::name(call).unwrap_or_default();
    let id = id.as_str().unwrap_or_default();
    format!("mesa://{kind}/{}?profile={}", encode(id), encode(&profile))
}
