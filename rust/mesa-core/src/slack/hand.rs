//! Where a mention goes once it is heard.

use serde_json::Value;

use crate::cli::dispatch::Call;

/// Takes `mention` (slack/mentions.rs `of`), whose text is kept until this returns, so one whose
/// listener died in here comes again, with the same `id`. Nothing acts on one yet: #1421 sends it to
/// its bot from here.
pub(crate) fn hand(_call: &Call, _mention: &Value) {}
