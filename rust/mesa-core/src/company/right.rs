//! Whether the answers of a step are right, before the reader of a Managed config looks at them: the
//! mistakes a person makes, in words for them.

use serde_json::{Map, Value, json};

use super::parts::{Part, wrong};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::share::bucket::is_endpoint;
use crate::sources::{about, fetch::is_mesas};

/// The bucket this profile shares to, which the company's people will too.
pub(super) fn own_bucket(call: &Call) -> Result<Value, Failure> {
    let config = crate::profile::config::opened(call)?;
    let mut bucket = config["sharing"]["bucket"].clone();
    let Some(fields) = bucket.as_object_mut() else {
        let why = "Set up your storage first: Settings, Sharing, or mesa share store guide.";
        return Err(wrong(Part::Sharing, "sharing.bucket", why));
    };
    fields.retain(|key, _| {
        ["kind", "endpoint", "bucket", "region", "prefix"].contains(&key.as_str())
    });
    Ok(bucket)
}

pub(super) fn sign_in(given: &mut Map<String, Value>) -> Result<(), Failure> {
    let wrong = |field: &str, why: &str| Err(wrong(Part::SignIn, field, why));
    let provider = given["signIn.provider"].as_str().unwrap_or_default();
    let set = |key: &str| {
        let text = given.get(key).and_then(Value::as_str);
        text.is_some_and(|text| !text.is_empty())
    };
    if provider == "oidc" {
        if !set("signIn.issuer") {
            return wrong("signIn.issuer", "Type your provider's address.");
        }
        if !set("signIn.clientId") {
            return wrong(
                "signIn.clientId",
                "Type the client id of the app you made there.",
            );
        }
        return Ok(());
    }
    let google = provider == "google";
    let names = given.get("signIn.companies").and_then(Value::as_array);
    let names = names.into_iter().flatten().filter_map(Value::as_str);
    // As people type it: an at sign before it, a capital, a space.
    let names: Vec<String> = names
        .map(|name| name.trim().trim_start_matches('@').to_lowercase())
        .filter(|name| !name.is_empty())
        .collect();
    let fits = |name: &String| match google {
        true => name.contains('.') && !name.contains(['@', '/', ':', ' ']),
        false => crate::shared::formats::schema::uuid(name),
    };
    if names.is_empty() || !names.iter().all(fits) {
        return wrong(
            "signIn.companies",
            match google {
                true => "Type your company's domain alone, such as larkfield.com.",
                false => "Type your tenant id. Entra shows it as Directory (tenant) ID.",
            },
        );
    }
    given.insert("signIn.companies".into(), json!(names));
    Ok(())
}

pub(super) fn record(given: &Map<String, Value>) -> Result<(), Failure> {
    let wrong = |field: &str, why: &str| Err(wrong(Part::Record, field, why));
    let sink = given.get("audit.sink").unwrap_or(&Value::Null);
    if let Some(dir) = sink.get("dir").and_then(Value::as_str) {
        return match dir.starts_with('/') {
            true => Ok(()),
            false => wrong(
                "audit.sink.dir",
                "Choose the folder, such as one on a shared drive.",
            ),
        };
    }
    if let Some(url) = sink.get("url").and_then(Value::as_str) {
        return match url.starts_with("https://") {
            true => Ok(()),
            false => wrong("audit.sink.url", "The address starts with https://."),
        };
    }
    match sink.get("bucket").is_some() {
        true => Ok(()),
        false => wrong("audit.sink", "Say where the record goes."),
    }
}

/// A server of the company's own, which is asked before its address is kept.
pub(super) fn server(given: &mut Map<String, Value>) -> Result<(), Failure> {
    let typed = given.get("broker.url").and_then(Value::as_str);
    let host = typed.unwrap_or_default().trim_end_matches('/');
    let host = host.to_lowercase();
    let url = match host.contains("://") {
        true => host,
        false => format!("https://{host}"),
    };
    if !is_endpoint(&url) {
        let why =
            "Type the address alone, such as https://mesa-company-broker.larkfield.workers.dev.";
        return Err(wrong(Part::Server, "broker.url", why));
    }
    if is_mesas(&url) {
        let why = "This is Mesa's own server. Pick Mesa's instead.";
        return Err(wrong(Part::Server, "broker.url", why));
    }
    asked(&url)?;
    given.insert("broker.url".into(), json!(url));
    Ok(())
}

/// What the server at `url` says of itself.
pub(super) fn asked(url: &str) -> Result<Value, Failure> {
    about::look(url).map_err(|failure| {
        let mut details = failure.details.clone().unwrap_or_default();
        details["part"] = json!(Part::Server.id());
        details["field"] = json!("broker.url");
        failure.with(details)
    })
}
