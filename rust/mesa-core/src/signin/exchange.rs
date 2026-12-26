//! What Mesa asks the provider: its own description, its keys, and a token for a code or for a refresh
//! token, each by `http::closed`.

use serde_json::Value;

use crate::shared::net::http::{Response, closed, form_encode};
use crate::signin::clock::{self, SKEW};
use crate::signin::provider::{Kind, Provider};

/// Why there is no verified person. No `Debug` is needed and none holds a token.
pub enum No {
    /// Mesa or the provider refused: its code, and the company the account is of when that is why.
    Refused { code: String, about: Option<String> },
    /// The provider gave no answer that says anything of the person.
    NoAnswer(String),
}

pub type Got<T> = Result<T, No>;

/// What ends a sign-in at once when a renewal meets it. Any other failure lets the grace time run.
const ENDS: &[&str] = &[
    "invalid_grant",
    "admin_policy_enforced",
    "no_company",
    "company",
    "another_person",
];

impl No {
    pub fn refused(code: &str) -> No {
        No::Refused {
            code: code.to_owned(),
            about: None,
        }
    }

    pub fn code(&self) -> &str {
        match self {
            No::Refused { code, .. } | No::NoAnswer(code) => code,
        }
    }

    pub fn ends(&self) -> bool {
        matches!(self, No::Refused { code, .. } if ENDS.contains(&code.as_str()))
    }
}

/// A provider's error code as it may be shown and kept: a word of its own, never a sentence.
pub fn code_of(text: &str) -> String {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
    match !text.is_empty() && text.len() <= 64 && text.bytes().all(plain) {
        true => text.to_owned(),
        false => "unknown_error".to_owned(),
    }
}

/// Where the provider answers what.
pub struct Endpoints {
    pub authorize: String,
    token: String,
    pub keys: String,
    /// Whether its answers name it (RFC 9207), so that one without its name is refused.
    pub names_itself: bool,
}

fn answered(asked: Result<Response, String>) -> Got<Response> {
    let answer = asked.map_err(|_| No::NoAnswer("offline".into()))?;
    match answer.status {
        429 | 500.. => Err(No::NoAnswer(format!("status_{}", answer.status))),
        _ => Ok(answer),
    }
}

/// A public document of the provider.
pub fn document(url: &str) -> Got<Value> {
    let answer = answered(closed("GET", url, &[("accept", "application/json")], None))?;
    match answer.json().flatten().filter(Value::is_object) {
        Some(value) if answer.status == 200 => Ok(value),
        _ => Err(No::NoAnswer(format!("status_{}", answer.status))),
    }
}

/// The provider's description of itself, which must name the issuer the company named, with every
/// address on https: one is handed to the browser.
pub fn endpoints(provider: &Provider) -> Got<Endpoints> {
    let said = document(&provider.discovery())?;
    if said["issuer"] != provider.issuer.as_str() {
        return Err(No::refused("discovery_issuer"));
    }
    let address = |name: &str| {
        let text = said[name].as_str().unwrap_or_default();
        let https = url::Url::parse(text)
            .is_ok_and(|url| url.scheme() == "https" && url.host_str().is_some());
        match https {
            true => Ok(text.to_owned()),
            false => Err(No::refused("endpoint_not_https")),
        }
    };
    Ok(Endpoints {
        authorize: address("authorization_endpoint")?,
        token: address("token_endpoint")?,
        keys: address("jwks_uri")?,
        names_itself: said["authorization_response_iss_parameter_supported"] == true
            && provider.kind != Kind::Microsoft,
    })
}

/// What the token endpoint gave.
pub struct Tokens {
    pub id_token: String,
    /// A provider that keeps the first one valid gives none at a renewal.
    pub refresh: Option<String>,
}

/// `name=value` pairs as a form or a query.
pub fn form(fields: &[(&str, &str)]) -> String {
    let pairs = fields
        .iter()
        .map(|(name, value)| format!("{name}={}", form_encode(value)));
    pairs.collect::<Vec<_>>().join("&")
}

/// Asks for tokens with `grant`. The Mac's clock has to agree with the provider's, or one that was
/// moved back would let an expired token pass; and more than was asked for is refused.
pub fn tokens(
    provider: &Provider,
    client: &str,
    endpoints: &Endpoints,
    grant: &[(&str, &str)],
) -> Got<Tokens> {
    let mut fields = vec![("client_id", client)];
    if let Some(secret) = &provider.secret {
        fields.push(("client_secret", secret));
    }
    fields.extend(grant);
    let headers = [
        ("content-type", "application/x-www-form-urlencoded"),
        ("accept", "application/json"),
    ];
    let asked = closed("POST", &endpoints.token, &headers, Some(&form(&fields)));
    let answer = answered(asked)?;
    let said = answer.json().flatten().unwrap_or_default();
    if answer.status != 200 {
        return match said["error"].as_str() {
            Some(error) => Err(No::refused(&code_of(error))),
            None => Err(No::NoAnswer(format!("status_{}", answer.status))),
        };
    }
    let theirs = answer.header("date").and_then(|d| clock::of_header(&d));
    let ours = crate::shared::state::now_ms();
    if !theirs.is_some_and(|theirs| (theirs - ours).abs() <= SKEW) {
        return Err(No::refused("mac_clock"));
    }
    // An answer that names no scope gives what was asked for (RFC 6749, 5.1).
    let granted = said["scope"].as_str().unwrap_or_default();
    let mut granted = granted.split_ascii_whitespace();
    if !granted.all(|scope| provider.scopes().contains(&short(provider, scope))) {
        return Err(No::refused("scope"));
    }
    let text = |name: &str| said[name].as_str().filter(|t| !t.is_empty());
    Ok(Tokens {
        id_token: text("id_token")
            .ok_or_else(|| No::refused("no_id_token"))?
            .to_owned(),
        refresh: text("refresh_token").map(str::to_owned),
    })
}

/// Google answers two of the scopes by their long names.
fn short<'a>(provider: &Provider, scope: &'a str) -> &'a str {
    match scope {
        "https://www.googleapis.com/auth/userinfo.email" if provider.kind == Kind::Google => {
            "email"
        }
        "https://www.googleapis.com/auth/userinfo.profile" if provider.kind == Kind::Google => {
            "profile"
        }
        other => other,
    }
}
