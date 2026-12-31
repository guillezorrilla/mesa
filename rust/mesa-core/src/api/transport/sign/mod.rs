//! Local authorization for a single resolved HTTP hop. No provider discovery or key storage.
mod asap;
mod aws;
mod edge_grid;
mod hawk;
mod jwt;
mod keys;
mod oauth1;

pub(crate) use asap::Asap;
pub(crate) use edge_grid::EdgeGrid;
pub(crate) use hawk::Hawk;
pub(crate) use jwt::Jwt;
pub(crate) use oauth1::Oauth1;

use super::{
    Resolved,
    auth::{Credentials, valid},
};
use crate::api::Scheme;
use crate::shared::{
    net::http::{form_encode, quoted},
    state,
};
use url::form_urlencoded;

const INVALID: &str = "Supply valid single-line credentials for the selected provider.";
const UPLOAD: &str =
    "This signature covers the body, which works for text bodies and not for files.";

/// When a request is signed, and the value that makes it unique.
struct Moment {
    ms: i64,
    nonce: String,
}

impl Moment {
    fn seconds(&self) -> i64 {
        self.ms / 1000
    }

    /// The time and nonce typed for a test vector, or this send's own.
    fn or(&self, timestamp: &str, nonce: &str) -> Result<(String, String), &'static str> {
        if !(timestamp.is_empty() || timestamp.len() <= 12 && digits(timestamp))
            || !(nonce.is_empty() || identifier(nonce))
        {
            return Err("Use a timestamp in seconds and a nonce of letters, numbers and hyphens.");
        }
        let own = |typed: &str, made: String| match typed {
            "" => made,
            typed => typed.to_owned(),
        };
        Ok((
            own(timestamp, self.seconds().to_string()),
            own(nonce, self.nonce.clone()),
        ))
    }
}

/// Where the finished authorization goes.
enum Place {
    /// The whole Authorization value.
    Header(String),
    /// Encoded pairs for the URL.
    Query(Vec<(String, String)>),
    /// Encoded pairs for a form body.
    Form(Vec<(String, String)>),
}

struct Signed {
    place: Place,
    /// What a response may not show again.
    private: Vec<String>,
}

fn digits(value: &str) -> bool {
    value.bytes().all(|c| c.is_ascii_digit())
}

fn identifier(value: &str) -> bool {
    valid(value)
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.:/~".contains(&c))
}

/// Text inside a quoted header field.
fn attribute(value: &str) -> bool {
    value.is_empty() || valid(value) && !value.contains(['"', '\\'])
}

/// The media type of the body, lowercase and without its parameters.
fn media(hop: &Resolved<'_>) -> String {
    let value = hop
        .headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("content-type"))
        .map_or("", |(_, value)| value.split(';').next().unwrap_or_default());
    match value.trim() {
        // What curl sends for a body without a type.
        "" if !hop.body.is_empty() => "application/x-www-form-urlencoded".into(),
        value => value.to_ascii_lowercase(),
    }
}

fn encode(value: &str) -> String {
    form_encode(value)
        .replace('+', "%20")
        .replace('*', "%2A")
        .replace("%7E", "~")
}

fn joined(pairs: &[(String, String)]) -> String {
    let pairs = pairs.iter().map(|(key, value)| format!("{key}={value}"));
    pairs.collect::<Vec<_>>().join("&")
}

/// `prefix token` in the header, or the token as a query parameter.
fn token(prefix: &str, token: &str, query: &str) -> Result<Place, &'static str> {
    if !query.is_empty() {
        return Ok(Place::Query(vec![(encode(query), encode(token))]));
    }
    if !(prefix.is_empty() || valid(prefix)) {
        return Err("Use a single-line header prefix.");
    }
    Ok(Place::Header(
        format!("{} {token}", prefix.trim()).trim().into(),
    ))
}

pub(super) fn apply(
    scheme: Scheme,
    values: &Credentials,
    hop: &mut Resolved<'_>,
    verify_tls: bool,
) -> Result<(), String> {
    // A redirect can keep the query, and this hop is signed by itself.
    let old = std::mem::take(&mut hop.signed);
    if !old.is_empty() {
        let query = hop.url.query().unwrap_or_default().split('&');
        let own = query.filter(|raw| {
            !form_urlencoded::parse(raw.as_bytes())
                .any(|(k, v)| old.iter().any(|(key, value)| *key == k && *value == v))
        });
        let own = own.collect::<Vec<_>>().join("&");
        hop.url.set_query((!own.is_empty()).then_some(&own));
    }
    let url = &hop.url;
    if !(url.scheme() == "https" && verify_tls || url.scheme() == "http" && super::local(url)) {
        return Err("Use verified HTTPS or an HTTP loopback IP for provider authorization.".into());
    }
    let moment = Moment {
        ms: state::now_ms(),
        nonce: state::uuid().ok_or("Could not create a request nonce.")?,
    };
    if !matches!(scheme, Scheme::Oauth2 | Scheme::Jwt | Scheme::Asap)
        && hop.method.bytes().any(|c| c.is_ascii_lowercase())
    {
        return Err("Use an uppercase HTTP method for request signing.".into());
    }
    let signed = match (scheme, values) {
        (
            Scheme::Oauth2,
            Credentials::Oauth2 {
                access_token,
                header_prefix,
                query,
            },
        ) => {
            let prefix = header_prefix.as_deref().unwrap_or("Bearer");
            if prefix.trim() == "Bearer" {
                bearer(access_token)?;
            } else if !valid(access_token) {
                return Err(INVALID.into());
            }
            let name = if *query { "access_token" } else { "" };
            Signed {
                place: token(prefix, access_token, name)?,
                private: vec![access_token.clone()],
            }
        }
        (Scheme::Jwt, Credentials::Jwt(jwt)) => jwt.sign()?,
        (Scheme::Asap, Credentials::Asap(asap)) => asap.sign(&moment)?,
        (Scheme::Hawk, Credentials::Hawk(hawk)) => hawk.sign(hop, &moment)?,
        (Scheme::EdgeGrid, Credentials::EdgeGrid(edge)) => edge.sign(hop, &moment)?,
        (Scheme::Oauth1, Credentials::Oauth1(oauth)) => oauth.sign(hop, &moment)?,
        (
            Scheme::AwsSigV4,
            Credentials::Aws {
                access_key,
                secret_key,
                region,
                service,
                session_token,
                query: true,
            },
        ) => aws::presign(
            hop,
            &moment,
            [access_key, secret_key, region, service],
            session_token.as_deref().unwrap_or_default(),
        )?,
        _ => return Err(INVALID.into()),
    };
    // Only the secrets: a constant such as `host` would hide every answer that has the word.
    let private = signed.private.iter().filter(|value| !value.is_empty());
    hop.private
        .extend(private.flat_map(|value| [value.clone(), encode(value)]));
    match signed.place {
        Place::Header(value) => {
            let secret = value
                .split_once(' ')
                .map_or(value.as_str(), |(_, rest)| rest);
            hop.private.push(secret.to_owned());
            hop.options.push_str(&format!(
                "header = {}\n",
                quoted(&format!("Authorization: {value}"))
            ));
        }
        Place::Query(pairs) => {
            hop.signed = form_urlencoded::parse(joined(&pairs).as_bytes())
                .into_owned()
                .collect();
            let query = [hop.url.query().unwrap_or_default(), &joined(&pairs)].join("&");
            hop.url.set_query(Some(query.trim_start_matches('&')));
        }
        Place::Form(pairs) => {
            let body = [oauth1::unsigned(&hop.body).as_str(), &joined(&pairs)].join("&");
            hop.body = body.trim_start_matches('&').to_owned();
        }
    }
    Ok(())
}

pub(super) fn bearer(access_token: &str) -> Result<String, &'static str> {
    let token = access_token.trim_end_matches('=');
    if !valid(access_token)
        || token.is_empty()
        || !token
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-._~+/".contains(&c))
    {
        return Err(INVALID);
    }
    Ok(format!("Bearer {access_token}"))
}

#[cfg(test)]
mod tests {
    use super::{Moment, Resolved};

    pub fn hop(method: &'static str, url: &str, media: &str, body: &str) -> Resolved<'static> {
        Resolved {
            url: url::Url::parse(url).unwrap(),
            method,
            body: body.into(),
            upload: None,
            options: String::new(),
            private: vec![],
            signed: vec![],
            headers: vec![("Content-Type".into(), media.into())],
        }
    }

    pub fn moment(seconds: i64) -> Moment {
        Moment {
            ms: seconds * 1000,
            nonce: "own".into(),
        }
    }
}
