//! The pending notices sent out: the phone push, then one banner through the bundled app's helper
//! (notifications/background.ts).

use std::path::Path;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::notifications::inbox::{Op, outcome};

/// `notifications.deliver()`: the phone push, then the banner's delivery; `None` for the original.
pub fn deliver(call: &Call) -> Option<Value> {
    // A failed push is the Inbox's to show.
    let _ = crate::phone::push::pushed(call)?;
    background(call)
}

/// notifications/background.ts `backgroundDelivery`: the pending notices through the bundled
/// app's notification-only entrypoint (MESA_NOTIFICATION_HELPER), asked for its permission, then
/// the delivery claimed and sent once; what happened, its detail redacted.
fn background(call: &Call) -> Option<Value> {
    let config =
        crate::profile::config::load(Path::new(&crate::profile::context::path(call, "config")?))??;
    let home = std::env::var("HOME").unwrap_or_default();
    let redact = |text: &str| {
        crate::shared::text::redact::whole(text, &home, &crate::profile::config::secrets(&config))
    };
    let failed = |m: &str| json!({"status": "failed", "detail": redact(m)});
    let plan = match outcome(call, &Op::Delivery { claim: false })? {
        Ok((plan, _)) => plan,
        Err((_, message)) => return Some(failed(&message)),
    };
    if plan["kind"] == "none" {
        return Some(json!({"status": "none"}));
    }
    let Some(helper) = std::env::var("MESA_NOTIFICATION_HELPER")
        .ok()
        .filter(|h| h.starts_with('/'))
    else {
        let detail = "Install from bundled Mesa, or set MESA_NOTIFICATION_HELPER to its absolute Contents/MacOS executable. The notice is in the Inbox.";
        return Some(json!({"status": "unavailable", "detail": detail}));
    };
    let status = match crate::shared::process::exec(
        &helper,
        &["--mesa-notification", "status"],
        10,
        None,
    )? {
        Ok(stdout) => stdout,
        Err(detail) => return Some(json!({"status": "unavailable", "detail": redact(&detail)})),
    };
    let Some(authorization) = crate::shared::formats::js_json::parse(&status)
        .flatten()
        .and_then(|s| s["authorization"].as_str().map(str::to_owned))
    else {
        return Some(failed("the notification helper's status does not read"));
    };
    if !["authorized", "provisional", "ephemeral"].contains(&authorization.as_str()) {
        let detail = "Enable notifications in bundled Mesa. The notice is in the Inbox.";
        return Some(json!({"status": "denied", "detail": detail}));
    }
    let plan = match outcome(call, &Op::Delivery { claim: true })? {
        Ok((plan, _)) => plan,
        Err((_, message)) => return Some(failed(&message)),
    };
    if plan["kind"] == "none" {
        return Some(json!({"status": "none"}));
    }
    // At most one attempt: an OS failure loses only the banner, never the Inbox.
    let mut input = json!({"profile": crate::profile::context::name(call)?});
    input.as_object_mut()?.extend(plan.as_object()?.clone());
    let sent = crate::shared::process::exec(
        &helper,
        &["--mesa-notification", "send"],
        10,
        Some(&input.to_string()),
    )?;
    Some(match sent {
        Ok(_) => json!({"status": "delivered", "ids": plan["ids"]}),
        Err(detail) => json!({"status": "failed", "detail": redact(&detail), "ids": plan["ids"]}),
    })
}
