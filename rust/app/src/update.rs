//! `update channel`: the channel the profile follows, read from its config if it has one; a
//! channel nobody chose follows the running version (a prerelease tracks beta).

use std::process::ExitCode;

use serde_json::json;

use crate::dispatch::Call;
use crate::output::{say_data, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let version = &crate::table::table().version;
    let json = call.json;
    if let Some(channel) = call.one("channel") {
        if !["stable", "beta"].contains(&channel) {
            return Some(usage_error(json, "channel must be one of stable, beta"));
        }
        return None;
    }
    // configIfAny: no config is the default; one Rust cannot judge goes to the original.
    let file = crate::profile::path(call, "config")?;
    let config = crate::config::load(std::path::Path::new(&file))?;
    let chosen = config
        .as_ref()
        .and_then(|c| c["update"]["channel"].as_str());
    let channel = chosen.unwrap_or(if prerelease(version) {
        "beta"
    } else {
        "stable"
    });
    Some(say_data(json, &json!({"channel": channel}), channel))
}

/// semver's `prerelease`: a valid version with a `-` part.
fn prerelease(version: &str) -> bool {
    version.split('+').next().is_some_and(|v| v.contains('-'))
}
