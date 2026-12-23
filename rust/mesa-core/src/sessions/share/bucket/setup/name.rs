//! `mesa share store name`: whether a bucket's name can be used, asked of the provider as a stranger.

use std::process::ExitCode;

use serde_json::json;

use super::choice::some_letters;
use super::provider::Provider;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::net::http::binary;

pub(super) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let provider = Provider::named(call.arg("provider"))?;
    let name = call.arg("name");
    let (state, message) = match provider.refuses(name, true) {
        Some(why) => ("wrong", why),
        None => asked(provider, name),
    };
    let other = match state {
        "taken" => {
            let start: String = name.chars().take(56).collect();
            Some(format!(
                "{}-{}",
                start.trim_end_matches('-'),
                some_letters()?
            ))
        }
        _ => None,
    };
    let data = json!({"name": name, "state": state, "message": message, "suggestion": other});
    let text = match &other {
        Some(other) => format!("{message} Try {other}."),
        None => message,
    };
    Ok(say_data(call.json, &data, &text))
}

/// Neither provider promises these answers, so a name is only sure once the bucket is made.
fn asked(provider: Provider, name: &str) -> (&'static str, String) {
    let host = match provider {
        Provider::Aws => "s3.amazonaws.com",
        Provider::Gcs => "storage.googleapis.com",
        Provider::R2 | Provider::B2 => return ("unknown", provider.unique().to_owned()),
    };
    // A HEAD would do, but curl waits for the body a HEAD never has.
    let url = format!("https://{host}/{name}?list-type=2&max-keys=1");
    let label = provider.label();
    match binary("GET", &url, &[], None, 10_000, 10).map(|a| a.status) {
        Some(404) => ("free", format!("Free to use. {}", provider.unique())),
        Some(200 | 301 | 307 | 403) => (
            "taken",
            format!("Someone at {label} already has this name."),
        ),
        _ => (
            "unknown",
            format!(
                "Mesa could not ask {label} whether it is free. {}",
                provider.unique()
            ),
        ),
    }
}
