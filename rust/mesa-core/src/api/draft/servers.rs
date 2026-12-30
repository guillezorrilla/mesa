//! The local server of a checkout. Requests hold {{baseUrl}}, so a new port never edits them.
use serde_json::{Value, json};

use crate::api::{Pair, Request};
use crate::cli::dispatch::Call;
use crate::sessions::window::ports;

const BASE: &str = "{{baseUrl}}";

/// The loopback origin a URL starts with, when it names a port.
fn origin(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))?;
    let digits = ["localhost:", "127.0.0.1:", "[::1]:"]
        .iter()
        .find_map(|host| rest.strip_prefix(host))?;
    let tail = digits.trim_start_matches(|c: char| c.is_ascii_digit());
    let port = &digits[..digits.len() - tail.len()];
    port.parse::<u16>().ok().filter(|port| *port != 0)?;
    (tail.is_empty() || tail.starts_with(['/', '?', '#'])).then(|| &url[..url.len() - tail.len()])
}

fn port(origin: &str) -> Option<u16> {
    origin.rsplit(':').next()?.parse().ok()
}

/// Moves the first declared local origin of `rows` to {{baseUrl}} and returns it.
pub(super) fn relate(rows: &mut [Request]) -> Option<String> {
    let first = rows.iter().find_map(|row| origin(&row.url))?.to_owned();
    for row in rows {
        if origin(&row.url) == Some(first.as_str()) {
            row.url.replace_range(..first.len(), BASE);
        }
    }
    Some(first)
}

/// Picks the address of {{baseUrl}}: a declared server that runs, the only one running, else the
/// declared one. `running` holds the origins this checkout's sessions printed and still serve.
pub(super) fn choose(
    rows: &[Request],
    declared: Option<String>,
    call: &Call,
    checkout: &Value,
    warnings: &mut Vec<String>,
) -> (Value, Vec<Pair>) {
    if !rows.iter().any(|row| row.url.starts_with(BASE)) {
        return (Value::Null, vec![]);
    }
    let declared_port = declared.as_deref().and_then(port);
    let serving = ports::serving(call, checkout, declared_port);
    let running = serving.origins.as_slice();
    let live = declared
        .as_ref()
        .filter(|url| running.iter().any(|live| port(live) == port(url)))
        .or(match running {
            [only] => Some(only),
            _ => None,
        });
    if let (Some(live), Some(url)) = (live, &declared)
        && port(live) != port(url)
    {
        warnings.push(format!(
            "The source declares {url}, but this checkout serves {live}. Verify baseUrl before sending."
        ));
    }
    if rows.iter().any(|row| origin(&row.url).is_some()) {
        warnings.push("Some requests declare another local server. Verify their ports.".into());
    }
    if live.is_none() && running.len() > 1 {
        warnings.push(format!(
            "This checkout serves {}. Choose one as baseUrl before sending.",
            running.join(", ")
        ));
        return (Value::Null, vec![]);
    }
    if live.is_none() && serving.declared_unverified {
        warnings.push(
            "Cannot confirm this checkout owns the declared listener. Set baseUrl before sending."
                .into(),
        );
        return (Value::Null, vec![]);
    }
    let Some(url) = live.or(declared.as_ref()) else {
        return (Value::Null, vec![]);
    };
    warnings.retain(|warning| !warning.ends_with(crate::api::import::openapi::RELATIVE));
    (
        json!({"url":url, "running":live.is_some()}),
        vec![Pair {
            key: "baseUrl".into(),
            value: url.clone(),
            enabled: true,
            description: "Local server of this checkout".into(),
        }],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_sync_reads_only_loopback_origins_with_a_port() {
        for (url, found) in [
            ("http://localhost:4242/ships", Some("http://localhost:4242")),
            ("https://[::1]:4343", Some("https://[::1]:4343")),
            ("http://localhost:4242@example.invalid/", None),
            ("http://localhost:{{port}}/ships", None),
            ("http://localhost/ships", None),
            ("https://example.invalid:4242/ships", None),
        ] {
            assert_eq!(origin(url), found, "{url}");
        }
    }
}
