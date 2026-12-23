//! The manifest a person makes their Slack app from: what Mesa needs and no more (ADR-0040).

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

/// The longest app name Slack takes.
const NAME_MAX: usize = 35;

fn manifest(name: &str) -> Value {
    json!({
        "display_information": {"name": name},
        "features": {"bot_user": {"display_name": name, "always_online": false}},
        "oauth_config": {
            "scopes": {"bot": ["app_mentions:read", "chat:write", "users:read"]},
        },
        "settings": {
            "event_subscriptions": {"bot_events": ["app_mention"]},
            "socket_mode_enabled": true,
        },
    })
}

/// `mesa slack manifest [--name] [--link]`.
pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let name = call.values.value("name").unwrap_or("Mesa").trim();
    if name.is_empty() || name.chars().count() > NAME_MAX || name.chars().any(char::is_control) {
        let message = format!("--name is 1 to {NAME_MAX} characters");
        return Err(Failure::usage(message));
    }
    let yaml = crate::shared::formats::yaml::write(&manifest(name), None);
    let link = format!(
        "https://api.slack.com/apps?new_app=1&manifest_yaml={}",
        crate::shared::net::http::encode_uri_component(&yaml)
    );
    let text = match call.values.given("link") {
        true => link.as_str(),
        false => yaml.trim_end(),
    };
    let data = json!({"name": name, "manifest": yaml, "link": link});
    Ok(say_data(call.json, &data, text))
}
