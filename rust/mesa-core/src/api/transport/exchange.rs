//! Only this projection leaves the transport. Never attach the draft or resolved curl input.
use super::{Resolved, Response};
use crate::api::{Settings, sensitive};
use crate::decisions::guardrail::patterns::secret_in;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Exchange {
    pub method: String,
    pub route: String,
    pub settings: Settings,
    pub secure: bool,
    pub input_bytes: usize,
    pub hops: Vec<Hop>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hop {
    pub method: String,
    pub protocol: String,
    pub status: u16,
    pub cookies: Vec<String>,
    pub timing: Option<Timing>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timing {
    dns: u64,
    connect: u64,
    tls: u64,
    waiting: u64,
    download: u64,
}

impl Timing {
    // curl reports cumulative seconds. No handshake on plain HTTP.
    pub(super) fn read(stderr: &[u8]) -> Option<Self> {
        let mut words = std::str::from_utf8(stderr).ok()?.split_whitespace();
        let mut next = || Some((words.next()?.parse::<f64>().ok()? * 1000.).round() as u64);
        let dns = next()?;
        let connected = next()?;
        let ready = next()?.max(connected);
        let first = next()?;
        let total = next()?;
        Some(Self {
            dns,
            connect: connected.saturating_sub(dns),
            tls: ready - connected,
            waiting: first.saturating_sub(ready),
            download: total.saturating_sub(first),
        })
    }
}

impl Exchange {
    pub(super) fn new(hop: &Resolved<'_>, settings: &Settings) -> Self {
        let mut route = String::new();
        for part in hop.url.path().split('/').filter(|s| !s.is_empty()).take(8) {
            route.push('/');
            route.push_str(match part {
                "api" | "v1" | "v2" | "v3" | "graphql" => part,
                _ => ":segment",
            });
        }
        Self {
            method: hop.method.to_owned(),
            route,
            secure: hop.url.scheme() == "https",
            settings: settings.clone(),
            input_bytes: hop.body.len(),
            hops: Vec::new(),
        }
    }
}

const MASK: &str = "[redacted]";

fn scrub(value: &mut Value, private: &[String]) -> bool {
    match value {
        Value::Array(list) => list
            .iter_mut()
            .fold(false, |changed, v| scrub(v, private) || changed),
        Value::Object(fields) => {
            let mut changed = false;
            for (key, value) in fields {
                if sensitive(key) {
                    *value = Value::String(MASK.into());
                    changed = true;
                } else {
                    changed |= scrub(value, private);
                }
            }
            changed
        }
        Value::String(text)
            if text
                .trim_start()
                .to_ascii_lowercase()
                .starts_with("bearer ")
                || private.iter().any(|v| text.contains(v)) =>
        {
            *value = Value::String(MASK.into());
            true
        }
        _ => false,
    }
}

pub(super) fn redact(response: &mut Response, mut private: Vec<String>) {
    for row in &response.headers {
        if row.key == "set-cookie"
            && let Some((_, value)) = row
                .value
                .split(';')
                .next()
                .unwrap_or_default()
                .split_once('=')
        {
            private.push(value.trim().to_owned());
        }
    }
    private.retain(|v| !v.is_empty());
    let encoded = private
        .iter()
        .take(64)
        .filter(|v| v.len() <= 4096)
        .map(|v| crate::shared::net::http::form_encode(v))
        .collect::<Vec<_>>();
    private.extend(encoded);
    private.sort_unstable();
    private.dedup();
    let unsafe_text = |text: &str| {
        private.len() > 64
            || private.iter().any(|v| text.contains(v))
            || secret_in(text.as_bytes()).is_some()
    };
    for row in &mut response.headers {
        if unsafe_text(&row.key) {
            row.key = MASK.into();
            row.value = MASK.into();
        } else if row.key == "set-cookie" {
            let name = row.value.split_once('=').map_or("", |(name, _)| name);
            row.value = if crate::api::model::token(name) && !unsafe_text(name) {
                format!("{name}={MASK}")
            } else {
                MASK.into()
            };
        } else if sensitive(&row.key)
            || matches!(
                row.key.as_str(),
                "location" | "www-authenticate" | "proxy-authenticate"
            )
            || unsafe_text(&row.value)
        {
            row.value = MASK.into();
        }
    }
    for outcome in &mut response.outcomes {
        if unsafe_text(&outcome.label) {
            outcome.label = MASK.into();
        }
    }
    let body = &response.body;
    if unsafe_text(body) {
        response.body = MASK.into();
    } else if let Ok(mut json) = serde_json::from_str::<Value>(body) {
        if scrub(&mut json, &private) {
            response.body = json.to_string();
        }
    } else if body.lines().any(|line| {
        let data = line.strip_prefix("data:").unwrap_or(line).trim_start();
        if !data.starts_with(['{', '[']) {
            return false;
        }
        serde_json::from_str::<Value>(data)
            .map_or_else(|_| sensitive(data), |mut json| scrub(&mut json, &private))
    }) {
        response.body = MASK.into();
    }
}
