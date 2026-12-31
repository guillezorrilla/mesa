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
    #[serde(rename = "lodashGet", skip_serializing_if = "Option::is_none")]
    capture: Option<api::Binding>,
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

pub(super) fn variable(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 128
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
}

pub(super) fn reference(text: &str) -> bool {
    text.strip_prefix("{{")
        .and_then(|s| s.strip_suffix("}}"))
        .is_some_and(variable)
}

fn header_reference(text: &str) -> bool {
    placeholder(text) && reference(text.split_once(' ').map_or(text, |(_, rest)| rest))
}

pub(super) fn header_template(value: &str) -> &str {
    if header_reference(value) { value } else { "" }
}

pub(super) fn body_template(request: &api::Request) -> &str {
    let empty = request.body.is_empty()
        && !request
            .body_draft
            .as_ref()
            .is_some_and(api::BodyDraft::is_upload);
    if empty || reference(&request.body) {
        &request.body
    } else {
        "{{body}}"
    }
}

// Contract-generated labels repeat the path, even when the URL is masked.
pub(super) fn shared_name(request: &api::Request, paths: bool) -> String {
    if request.name.contains(":/") || (!paths && request.name.contains('/')) {
        let url = route(&request.url, paths, 0);
        format!(
            "{} {}",
            request.method,
            url.split('?').next().unwrap_or_default()
        )
    } else {
        request.name.clone()
    }
}

fn private_query(query: &str) -> bool {
    url::form_urlencoded::parse(query.as_bytes()).any(|(name, _)| api::store::sensitive(&name))
}

// Keep the authorization requirement even when the displayed query is only a placeholder.
pub(super) fn needs_auth(request: &api::Request) -> bool {
    request.auth.is_some()
        || request
            .headers
            .iter()
            .any(|h| h.enabled && api::store::credential_header(&h.key, &h.description))
        || query_credentials(request)
}

pub(super) fn query_credentials(request: &api::Request) -> bool {
    request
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
pub(super) fn route(raw: &str, paths: bool, enabled_params: usize) -> String {
    let raw = raw.trim().split('#').next().unwrap_or_default();
    let (raw, filters) = raw
        .split_once('?')
        .filter(|(_, query)| !query.is_empty())
        .map_or((raw, enabled_params), |(path, query)| {
            (
                path,
                query.split('&').filter(|part| !part.is_empty()).count(),
            )
        });
    // HTTP accepts missing and extra authority slashes. Normalize those URLs with
    // the transport's parser before a host can be mistaken for a literal path.
    let normalized;
    let raw = if let Some((scheme, rest)) = raw.split_once(':')
        && (scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
        && (!rest.starts_with("//") || rest.starts_with("///") || rest.contains('\\'))
    {
        normalized = url::Url::parse(raw).ok();
        normalized.as_ref().map_or("", url::Url::as_str)
    } else {
        raw
    };
    let absolute = raw
        .split_once("://")
        .filter(|(scheme, _)| !scheme.contains('/'))
        .map(|(_, rest)| rest)
        .or_else(|| raw.strip_prefix("//"))
        .map(|rest| rest.trim_start_matches('/'));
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
    // Expansion form-encodes each variable. Only the separators must stay literal.
    for i in 1..=filters {
        url.push(if i == 1 { '?' } else { '&' });
        url.push_str(&format!("{{{{queryName{i}}}}}={{{{queryValue{i}}}}}"));
    }
    url
}

fn valid_route(url: &str) -> bool {
    // A legacy marker is allowed only in place of the entire query.
    let template = url
        .strip_suffix("?{{query}}")
        .filter(|path| !path.contains('?'))
        .unwrap_or(url);
    template == route(template, true, 0)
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

    pub(super) fn export(
        item: api::Collection,
        paths: bool,
        allow_capture: bool,
    ) -> Result<Self, &'static str> {
        api::export::portable(&item, allow_capture)?;
        Ok(Self {
            // Checkout drafts default to a name containing a project and a directory.
            name: if api::draft::owns_id(&item.id) {
                "Backend requests".into()
            } else {
                item.name
            },
            variables: item
                .variables
                .into_iter()
                .filter(|p| variable(&p.key))
                .map(|p| p.key)
                .collect(),
            requests: item
                .requests
                .into_iter()
                .map(|r| {
                    let enabled = r.params.iter().filter(|p| p.enabled).count();
                    let url = route(&r.url, paths, enabled);
                    Request {
                        needs_auth: needs_auth(&r),
                        name: shared_name(&r, paths),
                        body: body_template(&r).to_owned(),
                        capture: r.runner_hooks.output,
                        method: r.method,
                        url,
                        headers: r
                            .headers
                            .into_iter()
                            .filter(|h| h.enabled && token(&h.key))
                            .map(|h| Header {
                                reference: header_template(&h.value).to_owned(),
                                key: h.key,
                            })
                            .collect(),
                    }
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
                || r.capture.as_ref().is_some_and(|b| !b.valid_output())
                || !token(&r.method)
                || !valid_route(&r.url)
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
                postman_id: None,
                requires_script: false,
                runner_hooks: api::RunnerHooks {
                    output: r.capture,
                    ..Default::default()
                },
                id: id()?,
                name: r.name,
                method: r.method,
                // Earlier handoffs stored no filter count. Offer one editable pair.
                url: route(&r.url, true, 0),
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
                examples: vec![],
                body_draft: None,
            });
        }
        Ok(api::Collection {
            id: id()?,
            postman_id: None,
            origin: None,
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

#[test]
fn restored_query_filters_keep_separators_when_send_values_are_encoded() {
    let request: api::Request = serde_json::from_value(serde_json::json!({
        "id":"r","name":"List","folder":"","description":"","method":"GET",
        "url":route("https:/private.test/ships?page=1&name=test", true, 0),
        "headers":[],"body":"","settings":Settings::default()
    }))
    .unwrap();
    let vars = [
        ("baseUrl", "https://example.test"),
        ("queryName1", "page"),
        ("queryValue1", "2"),
        ("queryName2", "name"),
        ("queryValue2", "a&b=c"),
    ]
    .map(|(key, value)| Pair {
        key: key.into(),
        value: value.into(),
        enabled: true,
        description: String::new(),
    });
    let resolved = api::transport::Resolved::new(&request, &vars, &[]).unwrap();
    assert_eq!(
        resolved.url.as_str(),
        "https://example.test/ships?page=2&name=a%26b%3Dc"
    );
}
