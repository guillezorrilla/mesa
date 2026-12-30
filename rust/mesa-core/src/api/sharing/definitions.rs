//! The portable allowlist is independent of the private library schema.
use serde::{Deserialize, Serialize};

use crate::api::import::id;
use crate::api::{self, Pair, Settings, model::token, store::placeholder};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Collection {
    name: String,
    variables: Vec<String>,
    requests: Vec<Request>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Request {
    name: String,
    method: String,
    url: String,
    headers: Vec<Header>,
    body: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    needs_auth: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Header {
    key: String,
    reference: String,
}

pub(super) fn safe_name(name: &str) -> bool {
    !name.trim().is_empty()
        && !name.contains("://")
        && !name.contains(['?', '=', '@'])
        && !name.chars().any(char::is_control)
}

fn variable(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 128
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
}

fn reference(text: &str) -> bool {
    text.strip_prefix("{{")
        .and_then(|s| s.strip_suffix("}}"))
        .is_some_and(variable)
}

fn header_reference(text: &str) -> bool {
    placeholder(text) && reference(text.split_once(' ').map_or(text, |(_, rest)| rest))
}

fn private_query(query: &str) -> bool {
    url::form_urlencoded::parse(query.as_bytes()).any(|(name, _)| api::store::sensitive(&name))
}

// Keep the authorization requirement even when the displayed query is only a placeholder.
fn needs_auth(request: &api::Request) -> bool {
    request.auth.is_some()
        || request
            .headers
            .iter()
            .any(|h| h.enabled && api::store::credential_header(&h.key, &h.description))
        || request
            .url
            .split('#')
            .next()
            .and_then(|s| s.split_once('?'))
            .is_some_and(|(_, query)| private_query(query))
        || request
            .params
            .iter()
            .any(|p| p.enabled && private_query(&p.part))
}

// Never carry an origin, query value or fragment. Even path literals need explicit review.
fn route(raw: &str, paths: bool) -> String {
    let raw = raw.split('#').next().unwrap_or_default();
    let (raw, query) = raw
        .split_once('?')
        .map_or((raw, false), |(path, _)| (path, true));
    let absolute = raw
        .split_once("://")
        .filter(|(scheme, _)| !scheme.contains('/'))
        .map(|(_, rest)| rest)
        .or_else(|| raw.strip_prefix("//"));
    let mut parts = absolute.unwrap_or(raw).split('/');
    let origin = parts.next().unwrap_or_default();
    let mut url = if absolute.is_none() && reference(origin) {
        origin.to_owned()
    } else {
        "{{baseUrl}}".into()
    };
    for (i, part) in parts.enumerate() {
        url.push('/');
        if part.is_empty()
            || reference(part)
            || (paths && variable(part) && !matches!(part, "." | ".."))
        {
            url.push_str(part);
        } else {
            url.push_str(&format!("{{{{path{}}}}}", i + 1));
        }
    }
    if query {
        url.push_str("?{{query}}");
    }
    url
}

fn pair(key: String, value: String) -> Pair {
    Pair {
        key,
        value,
        enabled: false,
        description: String::new(),
    }
}

impl Collection {
    pub(super) fn request_count(&self) -> usize {
        self.requests.len()
    }

    pub(super) fn export(item: api::Collection, paths: bool) -> Result<Self, &'static str> {
        // Version 1 restores every template as HTTP, so dropping a protocol client would
        // change what the recipient sends. Reject the whole selection before any write.
        if item.requests.iter().any(|r| r.client.is_some()) {
            return Err(
                "Workspace handoffs support HTTP requests only. Select collections without protocol clients.",
            );
        }
        Ok(Self {
            name: item.name,
            variables: item
                .variables
                .into_iter()
                .filter(|p| variable(&p.key))
                .map(|p| p.key)
                .collect(),
            requests: item
                .requests
                .into_iter()
                .map(|r| Request {
                    needs_auth: needs_auth(&r),
                    // Contract-generated labels repeat the path, even when the URL is masked.
                    name: if !paths && r.name.contains('/') {
                        format!(
                            "{} {}",
                            r.method,
                            route(&r.url, false).split('?').next().unwrap_or_default()
                        )
                    } else {
                        r.name
                    },
                    method: r.method,
                    url: {
                        let mut url = route(&r.url, paths);
                        if !url.contains('?') && r.params.iter().any(|p| p.enabled) {
                            url.push_str("?{{query}}");
                        }
                        url
                    },
                    headers: r
                        .headers
                        .into_iter()
                        .filter(|h| h.enabled && token(&h.key))
                        .map(|h| Header {
                            key: h.key,
                            reference: if header_reference(&h.value) {
                                h.value
                            } else {
                                String::new()
                            },
                        })
                        .collect(),
                    body: if r.body.is_empty() || reference(&r.body) {
                        r.body
                    } else {
                        "{{body}}".into()
                    },
                })
                .collect(),
        })
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        if !safe_name(&self.name) || self.variables.iter().any(|key| !variable(key)) {
            return Err("Check the collection name and variable names.".into());
        }
        for r in &self.requests {
            if !safe_name(&r.name)
                || !token(&r.method)
                || r.url != route(&r.url, true)
                || (!r.body.is_empty() && !reference(&r.body))
                || r.headers.iter().any(|h| {
                    !token(&h.key) || (!h.reference.is_empty() && !header_reference(&h.reference))
                })
            {
                return Err(
                    "Only request templates without literal values can be restored.".into(),
                );
            }
        }
        Ok(())
    }

    pub(super) fn restore(self) -> Result<api::Collection, String> {
        let mut requests = Vec::new();
        for r in self.requests {
            // Older handoffs predate needs_auth. A disabled authorization header alone
            // is not enough to prevent sending a request without its credentials.
            let blocked = r.needs_auth
                || r.headers
                    .iter()
                    .any(|h| api::store::credential_header(&h.key, ""));
            requests.push(api::Request {
                client: None,
                id: id()?,
                name: r.name,
                method: r.method,
                url: r.url,
                body: r.body,
                headers: r
                    .headers
                    .into_iter()
                    .map(|h| pair(h.key, h.reference))
                    .collect(),
                folder: String::new(),
                description: String::new(),
                settings: Settings::default(),
                checks: vec![],
                auth: blocked.then_some(api::Auth::Blocked),
                params: vec![],
                body_draft: None,
            });
        }
        Ok(api::Collection {
            id: id()?,
            name: self.name,
            variables: self
                .variables
                .into_iter()
                .map(|key| pair(key, String::new()))
                .collect(),
            description: String::new(),
            source: None,
            authorization: Default::default(),
            requests,
        })
    }
}
