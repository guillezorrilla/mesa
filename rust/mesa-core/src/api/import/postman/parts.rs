//! The parts of a Postman request that Mesa keeps in another shape: its URL, settings and sign-in.
use super::super::{Value, placeholder, secret_in, sensitive, text, warn};
use super::{Unsupported, body, omit, pairs};
use crate::api::{Auth, EncodedPair, Pair, Scheme, Settings, store::API_KEY_NOTE};

/// Put each path variable's value where its `:name` stands. Mesa has no variables of one request.
pub(super) fn path(url: String, rows: &Value, unsupported: &mut Unsupported) -> String {
    let Some(rows) = rows.as_array().filter(|rows| !rows.is_empty()) else {
        return url;
    };
    let end = url.find(['?', '#']).unwrap_or(url.len());
    let (path, rest) = url.split_at(end);
    let path: Vec<String> = path
        .split('/')
        .map(|segment| {
            let Some(name) = segment.strip_prefix(':') else {
                return segment.into();
            };
            let Some(row) = rows.iter().find(|row| row["key"] == name) else {
                return segment.into();
            };
            let value = match &row["value"] {
                Value::String(value) => value.clone(),
                value @ Value::Number(_) => value.to_string(),
                _ => String::new(),
            };
            let plain = !value.is_empty()
                && value != "."
                && value != ".."
                && value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b));
            if placeholder(&value) && !value.contains(' ')
                || plain && !sensitive(name) && secret_in(value.as_bytes()).is_none()
            {
                return value;
            }
            // Blank, private and unusual values are asked for instead.
            if !value.is_empty() {
                omit(unsupported, "Path variable values");
            }
            format!("{{{{{name}}}}}")
        })
        .collect();
    format!("{}{rest}", path.join("/"))
}

/// Rows the URL text cannot hold: those that are off and those with a description.
pub(super) fn params(
    url: &str,
    rows: &Value,
    warnings: &mut Vec<String>,
    unsupported: &mut Unsupported,
) -> Vec<EncodedPair> {
    let Some(source) = rows.as_array() else {
        return vec![];
    };
    let special = |row: &Value| row["disabled"] == true || !text(&row["description"]).is_empty();
    if !source.iter().any(special) {
        return vec![];
    }
    let query = url
        .split('#')
        .next()
        .and_then(|url| url.split_once('?'))
        .map_or("", |(_, query)| query);
    let mut sent = query.split('&').filter(|_| !query.is_empty());
    let mut found = vec![];
    for row in source {
        if row["disabled"] == true {
            let one = Value::Array(vec![row.clone()]);
            found.extend(
                pairs(&one, warnings, unsupported)
                    .iter()
                    .map(|pair| EncodedPair {
                        enabled: false,
                        ..body::encoded(pair)
                    }),
            );
        } else if let Some(part) = sent.next() {
            found.push(EncodedPair {
                part: part.into(),
                description: text(&row["description"]).into(),
                enabled: true,
            });
        }
    }
    // The URL is what is sent, so rows that disagree with it are left out.
    if sent.next().is_some() || body::joined(&found) != query {
        omit(unsupported, "Query rows that differ from the URL");
        return vec![];
    }
    found
}

/// Postman follows redirects unless told otherwise. Mesa still stops at another origin.
pub(super) fn postman_settings() -> Settings {
    Settings {
        follow_redirects: true,
        ..Default::default()
    }
}

pub(super) fn settings(
    node: &Value,
    inherited: &Settings,
    warnings: &mut Vec<String>,
    unsupported: &mut Unsupported,
) -> Settings {
    let mut settings = inherited.clone();
    let Some(rows) = node["protocolProfileBehavior"].as_object() else {
        return settings;
    };
    for (key, value) in rows {
        match (key.as_str(), value.as_bool(), value.as_u64()) {
            ("followRedirects", Some(on), _) => settings.follow_redirects = on,
            ("followOriginalHttpMethod", Some(on), _) => settings.keep_method = on,
            ("removeRefererHeaderOnRedirect", Some(on), _) => settings.strip_referer = on,
            ("maxRedirects", _, Some(count)) if count <= 10 => {
                settings.max_redirects = count as usize;
            }
            // Mesa always sends the body and always verifies until a person turns that off.
            ("disableBodyPruning", Some(true), _) | ("strictSSL", Some(true), _) => {}
            _ => {
                omit(unsupported, "Custom request settings");
                warn(
                    warnings,
                    "Skipped request settings that Mesa does not have. Review Settings before sending.",
                );
            }
        }
    }
    settings
}

fn parameter<'a>(node: &'a Value, kind: &str, key: &str) -> &'a Value {
    match &node["auth"][kind] {
        Value::Array(rows) => rows
            .iter()
            .find(|row| row["key"] == key)
            .map_or(&Value::Null, |row| &row["value"]),
        fields => &fields[key],
    }
}

/// What to send as authorization. Only templates and the scheme survive, never a value.
pub(super) enum SignIn {
    None,
    Header(Pair),
    Ask(Scheme),
    /// Nothing Mesa can do exactly, so the person chooses before the first send.
    Choose(Option<&'static str>),
}

pub(super) fn sign_in(node: &Value, kind: &str) -> SignIn {
    let get = |key| parameter(node, kind, key).as_str().unwrap_or_default();
    let is = |key, expected: &[&str]| {
        let value = get(key);
        value.is_empty() || expected.contains(&value)
    };
    let bearer = |token: &str| {
        (placeholder(token) && !token.contains(' ')).then(|| {
            SignIn::Header(Pair {
                key: "Authorization".into(),
                value: format!("Bearer {token}"),
                enabled: true,
                description: String::new(),
            })
        })
    };
    match kind {
        "noauth" => SignIn::None,
        "bearer" => bearer(get("token")).unwrap_or(SignIn::Choose(Some("Bearer {{token}}"))),
        "apikey" => {
            let (name, value) = (get("key"), get("value"));
            if is("in", &["header"])
                && crate::api::model::token(name)
                && placeholder(value)
                && !value.contains(' ')
            {
                SignIn::Header(Pair {
                    key: name.into(),
                    value: value.into(),
                    enabled: true,
                    description: API_KEY_NOTE.into(),
                })
            } else {
                SignIn::Choose(None)
            }
        }
        "basic" => SignIn::Ask(Scheme::Basic),
        "digest" => SignIn::Ask(Scheme::Digest),
        "ntlm" => SignIn::Ask(Scheme::Ntlm),
        "awsv4" if parameter(node, kind, "addAuthDataToQuery") != true => {
            SignIn::Ask(Scheme::AwsSigV4)
        }
        "hawk" if is("algorithm", &["sha256"]) => SignIn::Ask(Scheme::Hawk),
        "edgegrid" => SignIn::Ask(Scheme::EdgeGrid),
        "oauth1"
            if is("signatureMethod", &["HMAC-SHA1"])
                && parameter(node, kind, "addParamsToHeader") == true =>
        {
            SignIn::Ask(Scheme::Oauth1)
        }
        "oauth2" if is("addTokenTo", &["header"]) && is("headerPrefix", &["Bearer", "Bearer "]) => {
            bearer(get("accessToken")).unwrap_or(SignIn::Ask(Scheme::Oauth2))
        }
        // JWT and ASAP claims are free text in Postman and fixed fields here.
        _ => SignIn::Choose(None),
    }
}

impl SignIn {
    /// Returns the request's auth and whether the person still has something to choose.
    pub fn apply(self, headers: &mut Vec<Pair>) -> Option<Auth> {
        let set = headers
            .iter()
            .any(|h| h.enabled && crate::api::store::authorization_header(&h.key, &h.description));
        match self {
            Self::None => None,
            // Postman would send one of the two. Which one is the person's call.
            _ if set => Some(Auth::Blocked),
            Self::Header(row) => {
                headers.push(row);
                None
            }
            Self::Ask(scheme) => Some(Auth::Curl(scheme)),
            Self::Choose(template) => {
                if let Some(value) = template
                    && !headers
                        .iter()
                        .any(|h| h.key.eq_ignore_ascii_case("authorization"))
                {
                    headers.push(Pair {
                        key: "Authorization".into(),
                        value: value.into(),
                        enabled: false,
                        description: "Relink this Postman authorization before enabling it.".into(),
                    });
                }
                Some(Auth::Blocked)
            }
        }
    }
}
