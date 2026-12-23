//! `mesa feedback` (feedback/send.ts `sendFeedback`): the message, this Mesa's version and build,
//! and where it was written, POSTed to the broker, which opens a private issue (ADR-0025). Keeps
//! nothing and writes no receipt.

use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};

/// `FEEDBACK_MAX`: the longest message the broker takes, after trimming, in UTF-16 units.
const MAX: usize = 5000;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let text = crate::shared::formats::schema::js_trim(call.one("message").unwrap_or_default());
    if text.is_empty() {
        return Some(usage_error(json, "feedback needs a message"));
    }
    if text.encode_utf16().count() > MAX {
        return Some(usage_error(
            json,
            &format!("feedback is at most {MAX} characters"),
        ));
    }
    let from = call
        .values
        .value("from")
        .filter(|f| !f.is_empty())
        .unwrap_or("cli");
    let body = json!({
        "message": text,
        "version": crate::cli::table::table().version,
        "build": crate::shared::assets::BUILD.unwrap_or("dev"),
        "from": from,
    });
    let url = format!("{}/feedback", crate::sources::fetch::broker());
    let headers = [("content-type", "application/json")];
    // fetch's rejection, caught: no answer reads as a failed one.
    let response =
        crate::shared::net::http::request("POST", &url, &headers, Some(&body.to_string()))
            .and_then(Result::ok);
    Some(match response {
        Some(r) if r.status == 429 => fail(
            json,
            "internal",
            "Couldn't send feedback: too many sent, wait a minute and try again",
        ),
        Some(r) if r.ok() => say_data(json, &json!({"sent": true}), "Thanks, feedback sent."),
        _ => fail(
            json,
            "internal",
            "Couldn't send feedback, check your connection and try again",
        ),
    })
}
