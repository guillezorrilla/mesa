//! Only this projection leaves the transport. Never attach the draft or resolved curl input.
use super::{Resolved, Response};
use crate::api::{Check, MASK, Settings, Suggestion, checks, credential_text, sensitive};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[path = "redaction.rs"]
pub(super) mod redaction;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Exchange {
    pub method: String,
    pub route: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_id: Option<String>,
    #[serde(default)]
    pub binary: bool,
    #[serde(default)]
    pub incomplete: bool,
    /// What ended an incomplete response. The failure's message carries it.
    #[serde(skip)]
    pub interrupted: Option<&'static str>,
    /// Whole Set-Cookie lines with who sent them, for the workspace's jar alone.
    #[serde(skip)]
    pub set_cookies: Vec<(url::Url, String)>,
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

// curl leaves the connect time at zero when no connection opened.
pub(super) fn unconnected(stderr: &[u8]) -> bool {
    std::str::from_utf8(stderr)
        .ok()
        .and_then(|text| text.split_whitespace().nth(1)?.parse::<f64>().ok())
        == Some(0.)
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
            origin_id: Some(crate::shared::hash::sha256(
                hop.url.origin().ascii_serialization().as_bytes(),
            )),
            binary: false,
            incomplete: false,
            interrupted: None,
            set_cookies: vec![],
            secure: hop.url.scheme() == "https",
            settings: settings.clone(),
            input_bytes: hop
                .upload
                .as_ref()
                .map_or(hop.body.len(), |upload| upload.bytes.len()),
            hops: Vec::new(),
        }
    }
}

pub(in crate::api) fn recheck(
    response: &mut Response,
    tests: &[Check],
    contract: Vec<Check>,
) -> Vec<Suggestion> {
    project(response, Vec::new(), tests, checks::Source::Capture);
    checks::suggest(tests, response, contract)
}

/// 64 of the send's own, beside every cookie a jar can supply.
const PRIVATE: usize = 64 + crate::api::kept::jar::MOST;

// Prepare both forms once per exchange, including for a long-lived stream.
fn private_text(mut private: Vec<String>) -> Result<impl Fn(&str) -> bool, &'static str> {
    private.retain(|v| !v.is_empty() && v != MASK);
    private.sort_unstable();
    private.dedup();
    if private.len() > PRIVATE {
        return Err("Use at most 192 private values.");
    }
    for index in 0..private.len() {
        let encoded = crate::shared::net::http::form_encode(&private[index]);
        if !private.contains(&encoded) {
            private.push(encoded);
        }
    }
    Ok(move |text: &str| private.iter().any(|v| text.contains(v)) || credential_text(text))
}

/// Protocol messages can be objects or JSON embedded in text frames. `prose` is text that may only
/// look like JSON, such as a model's reply, and stays when it does not parse.
pub(in crate::api) fn scrub(
    private: Vec<String>,
) -> Result<impl Fn(&mut Value, bool), &'static str> {
    let hidden = private_text(private)?;
    Ok(move |value: &mut Value, prose: bool| scrub_value(value, prose, &hidden))
}

fn scrub_value(value: &mut Value, prose: bool, hidden: &impl Fn(&str) -> bool) {
    match value {
        Value::Array(list) => {
            for child in list {
                scrub_value(child, prose, hidden);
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
                    scrub_value(child, prose, hidden);
                }
            }
        }
        Value::String(text) if hidden(text) => *text = MASK.into(),
        Value::Number(n) if hidden(&n.to_string()) => *value = Value::String(MASK.into()),
        Value::String(text) if text.trim_start().starts_with(['{', '[']) => {
            match redaction::scrub(text, hidden) {
                Ok(Some(safe)) => *text = safe,
                Ok(None) => {}
                Err(()) if prose => {}
                Err(()) => *text = MASK.into(),
            }
        }
        _ => {}
    }
}

pub(super) fn redact(response: &mut Response, private: Vec<String>, tests: &[Check]) {
    project(response, private, tests, checks::Source::Live);
}

// A stream can stop mid-record. Only a terminated event or JSON line is inspectable.
pub(super) fn complete_records<'a>(body: &'a [u8], media: &str) -> Option<&'a [u8]> {
    let end = match media.to_ascii_lowercase().as_str() {
        "text/event-stream" => [b"\r\n\r\n".as_slice(), b"\n\n"]
            .into_iter()
            .filter_map(|sep| {
                body.windows(sep.len())
                    .rposition(|w| w == sep)
                    .map(|pos| pos + sep.len())
            })
            .max()?,
        "application/x-ndjson" | "application/ndjson" => {
            body.iter().rposition(|&b| b == b'\n')? + 1
        }
        "application/json-seq" => body.iter().rposition(|&b| b == 0x1e)?,
        _ => return None,
    };
    let records = &body[..end];
    (!records.trim_ascii().is_empty()).then_some(records)
}

pub(super) fn cookie_values(response: &Response, private: &mut Vec<String>) {
    for row in &response.headers {
        if row.key.eq_ignore_ascii_case("set-cookie")
            && let Some((_, value)) = row
                .value
                .split(';')
                .next()
                .unwrap_or_default()
                .split_once('=')
        {
            private.push(value.trim().trim_matches('"').to_owned());
        }
    }
}

fn project(
    response: &mut Response,
    mut private: Vec<String>,
    tests: &[Check],
    source: checks::Source,
) {
    // Test the received values. A mask changes both the JSON type and any paths beneath it.
    let mut outcomes = checks::evaluate(tests, response, source);
    cookie_values(response, &mut private);
    let private = private_text(private);
    let unsafe_text = |text: &str| private.as_ref().map_or(true, |hidden| hidden(text));
    if let Some(exchange) = &mut response.exchange {
        for name in exchange.hops.iter_mut().flat_map(|hop| &mut hop.cookies) {
            if unsafe_text(name) {
                *name = MASK.into();
            }
        }
    }
    let mut changed = false;
    if let Some(body) = redaction::body(response, &unsafe_text) {
        changed = true;
        response.body = body;
    }
    for row in &mut response.headers {
        if unsafe_text(&row.key) {
            row.key = MASK.into();
            row.value = MASK.into();
        } else if row.key.eq_ignore_ascii_case("set-cookie") {
            let name = row.value.split_once('=').map_or("", |(name, _)| name);
            row.value = if crate::api::model::token(name) && !unsafe_text(name) {
                format!("{name}={MASK}")
            } else {
                MASK.into()
            };
        } else if sensitive(&row.key)
            || matches!(
                row.key.to_ascii_lowercase().as_str(),
                "location" | "www-authenticate" | "proxy-authenticate"
            )
            || unsafe_text(&row.value)
        {
            row.value = MASK.into();
        } else {
            continue;
        }
        changed = true;
    }
    if changed {
        checks::protect_display(tests, response, &mut outcomes);
    }
    for (mut check, outcome) in tests.iter().zip(&mut outcomes) {
        while let Check::Not(inner) = check {
            check = inner;
        }
        if let Check::Header { equals, .. }
        | Check::JsonEquals { equals, .. }
        | Check::JsonContains {
            contains: equals, ..
        }
        | Check::HeaderContains {
            contains: equals, ..
        }
        | Check::HeaderMatches {
            pattern: equals, ..
        }
        | Check::JsonMatches {
            pattern: equals, ..
        }
        | Check::BodyContains(equals) = check
            && unsafe_text(equals)
        {
            outcome.label = MASK.into();
            outcome.expected = MASK.into();
        }
        for text in [
            &mut outcome.label,
            &mut outcome.expected,
            &mut outcome.actual,
        ] {
            if unsafe_text(text) {
                *text = MASK.into();
            }
        }
    }
    response.outcomes = outcomes;
}
