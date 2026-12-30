//! Only this projection leaves the transport. Never attach the draft or resolved curl input.
use super::{Resolved, Response};
use crate::api::{Settings, sensitive};
use crate::decisions::guardrail::patterns::secret_in;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[path = "redaction.rs"]
mod redaction;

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

// Prepare both forms once per exchange, including for a long-lived stream.
fn private_text(mut private: Vec<String>) -> Result<impl Fn(&str) -> bool, &'static str> {
    private.retain(|v| !v.is_empty());
    private.sort_unstable();
    private.dedup();
    if private.len() > 64 {
        return Err("Use at most 64 private values.");
    }
    for index in 0..private.len() {
        let encoded = crate::shared::net::http::form_encode(&private[index]);
        if !private.contains(&encoded) {
            private.push(encoded);
        }
    }
    Ok(move |text: &str| {
        private.iter().any(|v| text.contains(v)) || secret_in(text.as_bytes()).is_some()
    })
}

// Protocol messages can be objects or JSON embedded in text frames.
pub(in crate::api) fn scrub(private: Vec<String>) -> Result<impl Fn(&mut Value), &'static str> {
    let hidden = private_text(private)?;
    Ok(move |value: &mut Value| scrub_value(value, &hidden))
}

fn scrub_value(value: &mut Value, hidden: &impl Fn(&str) -> bool) {
    match value {
        Value::Array(list) => {
            for child in list {
                scrub_value(child, hidden);
            }
        }
        Value::Object(fields) => {
            if fields.keys().any(|name| hidden(name)) {
                *value = Value::String(MASK.into());
                return;
            }
            for (key, child) in fields {
                if sensitive(key) {
                    *child = Value::String(MASK.into());
                } else {
                    scrub_value(child, hidden);
                }
            }
        }
        Value::String(text)
            if hidden(text)
                || text
                    .trim_start()
                    .to_ascii_lowercase()
                    .starts_with("bearer ") =>
        {
            *text = MASK.into()
        }
        Value::String(text) if text.trim_start().starts_with(['{', '[']) => {
            match redaction::scrub(text, hidden) {
                Ok(Some(safe)) => *text = safe,
                Ok(None) => {}
                Err(()) => *text = MASK.into(),
            }
        }
        _ => {}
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
    let private = private_text(private);
    let unsafe_text = |text: &str| private.as_ref().map_or(true, |hidden| hidden(text));
    if let Some(body) = redaction::body(response, &unsafe_text) {
        response.body = body;
    }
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
}
