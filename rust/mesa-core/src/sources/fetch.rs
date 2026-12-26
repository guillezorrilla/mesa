//! sources/authorized-fetch.ts `authorizedFetch` and broker.ts `brokerToken`: the one owner of
//! calls to a source's API, with the connection's Bearer token, refreshed once through the broker
//! when it expired or is refused, and a rate-limited call sent again. Every call reads the
//! connection from the Keychain first, as core's does.

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;
use crate::shared::net::http::Response;
use crate::sources::connection;

/// One request to a source's API: its own headers, and a body as it is sent.
#[derive(Clone, Copy)]
pub struct Request<'a> {
    pub method: &'a str,
    pub url: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
    pub body: Option<&'a str>,
}

/// Mesa's hosted Broker. It answers at its address before this one too, which pairings and shares made
/// there keep (docs/broker.md).
const BROKER: &str = "https://broker.mesaai.dev";
const BROKER_BEFORE: &str = "https://mesa-broker.guillecoto94.workers.dev";

/// Whether `url` is Mesa's hosted Broker, by either address.
pub(crate) fn is_mesas(url: &str) -> bool {
    [BROKER, BROKER_BEFORE].contains(&url)
}

/// `brokerUrl`: the company's, else MESA_BROKER_URL, else Mesa's, without trailing slashes.
pub fn broker() -> String {
    let url = match crate::profile::managed::current() {
        Ok(Some(managed)) => managed.only("broker.url").as_str().map(str::to_owned),
        // Nothing is sent while the file is broken (shared/net/http.rs).
        Err(_) => None,
        Ok(None) => own_broker(),
    };
    let url = url.unwrap_or_else(|| BROKER.into());
    url.trim_end_matches('/').to_owned()
}

/// The Broker of the environment, which only a Mac without a Managed config goes by.
pub fn own_broker() -> Option<String> {
    let unmanaged = matches!(crate::profile::managed::current(), Ok(None));
    let url = std::env::var("MESA_BROKER_URL").ok();
    url.filter(|url| unmanaged && !url.is_empty())
}

/// What a call needs of the profile: its name (the Keychain's service) and its folder (the
/// refresh lock).
pub struct Sources {
    pub profile: String,
    pub root: String,
    /// A new sign-in's token (`withBearer`): each call goes once with it, no Keychain read,
    /// refresh or rate-limit retry.
    pub token: Option<String>,
}

pub type Got<T> = Option<Result<T, Failure>>;

fn keychain<T>(read: Option<Result<T, String>>) -> Got<T> {
    Some(read?.map_err(Failure::internal))
}

pub fn not_connected(source: &str) -> Failure {
    let message = format!(
        "{} is not connected: run mesa sources connect {source}",
        connection::label(source)
    );
    Failure::new("not_found", message).with(json!({"connect": source}))
}

pub fn reconnect(source: &str) -> Failure {
    let message = format!(
        "{} needs reconnecting: run mesa sources connect {source}",
        connection::label(source)
    );
    Failure::new("invalid_config", message).with(json!({"connect": source}))
}

pub fn scope(source: &str) -> Failure {
    let message = format!(
        "{} needs reconnecting to allow this: run mesa sources connect {source}",
        connection::label(source)
    );
    Failure::new("invalid_config", message).with(json!({"connect": source}))
}

/// The Broker in use has no app for `source`.
pub(crate) fn not_there(source: &str) -> Failure {
    let message = format!(
        "{} is not set up at {}: ask whoever looks after that server",
        connection::label(source),
        broker()
    );
    Failure::new("invalid_config", message)
}

/// `Number(text)` for a header's value: blank is 0, anything else not a number NaN.
fn number(text: Option<String>) -> f64 {
    match text {
        None => f64::NAN,
        Some(t) if t.trim().is_empty() => 0.0,
        Some(t) => t.trim().parse().unwrap_or(f64::NAN),
    }
}

/// `limited`: a source asking Mesa to wait.
fn limited(r: &Response) -> bool {
    r.status == 429
        || (r.status == 503 && r.header("retry-after").is_some())
        || (r.status == 403
            && (r.header("x-ratelimit-remaining").as_deref() == Some("0")
                || r.header("retry-after").is_some()))
        || (r.status == 400 && r.body.contains("\"RATELIMITED\""))
}

/// `waitMs`.
fn wait_ms(r: &Response, tried: u32) -> u64 {
    let header = |name: &str| number(r.header(name));
    let first = header("x-ratelimit-reset");
    let reset_at = if first != 0.0 && !first.is_nan() {
        first
    } else {
        header("x-ratelimit-requests-reset") / 1000.0
    };
    let reset = (reset_at - crate::shared::state::now_ms() as f64 / 1000.0).ceil();
    let retry = header("retry-after");
    let asked = if retry.is_finite() { retry } else { reset };
    let seconds = if asked.is_finite() && asked >= 0.0 {
        asked
    } else {
        f64::from(2u32.pow(tried - 1))
    };
    (seconds.min(60.0) * 1000.0) as u64
}

fn matches_ci(body: &str, words: &str) -> bool {
    body.to_lowercase().contains(words)
}

/// `{...connection, ...changes}`: a key set where it was or added last, `Null` dropped (undefined).
fn spread(connection: &Value, changes: &[(&str, Value)]) -> Value {
    let mut out: Map<String, Value> = connection.as_object().cloned().unwrap_or_default();
    for (k, v) in changes {
        out.insert((*k).to_owned(), v.clone());
    }
    Value::Object(out.into_iter().filter(|(_, v)| !v.is_null()).collect())
}

impl Sources {
    pub fn of(call: &crate::cli::dispatch::Call) -> Option<Sources> {
        Some(Sources {
            profile: crate::profile::context::current(call),
            root: crate::profile::context::path_of(call, "root"),
            token: None,
        })
    }

    /// The connection's sites; none when it has none (`deps.sites`).
    pub fn sites(&self, source: &str) -> Got<Option<Vec<Value>>> {
        let read = keychain(connection::read(&self.profile, source))?;
        Some(read.map(|c| c.and_then(|c| c["sites"].as_array().cloned())))
    }

    /// The sites `source` reaches, or not connected when it reaches none.
    pub fn reached(&self, source: &str) -> Got<Vec<Value>> {
        Some(self.sites(source)?.and_then(|sites| {
            sites
                .filter(|sites| !sites.is_empty())
                .ok_or_else(|| not_connected(source))
        }))
    }

    /// `needsReconnect`: the connection marked so, and the error to throw.
    fn needs_reconnect(&self, source: &str, connection: &Value) -> Got<Failure> {
        let marked = spread(connection, &[("status", json!("needs-reconnect"))]);
        Some(Ok(
            match keychain(connection::write(&self.profile, source, &marked))? {
                Err(failure) => failure,
                Ok(()) => reconnect(source),
            },
        ))
    }

    /// `refresh`, serialised under `<root>/<source>-refresh.lock` (`deps.serialise`): another
    /// refresh is waited for up to about 15 s, then core's locked error.
    fn refresh(&self, source: &str, connection: &Value) -> Got<Value> {
        std::fs::create_dir_all(&self.root).ok()?;
        let lock = std::path::Path::new(&self.root).join(format!("{source}-refresh.lock"));
        let busy =
            || crate::shared::state::locked_by(&format!("{source}'s sign-in"), &lock, "refresh");
        crate::shared::state::waited(&lock, 300, 50, || {
            let stored = keychain(connection::read(&self.profile, source))?;
            let stored = match stored {
                Err(f) => return Some(Err(f)),
                Ok(s) => s.unwrap_or_else(|| connection.clone()),
            };
            if stored["status"] == "needs-reconnect" {
                return Some(Err(reconnect(source)));
            }
            if stored["accessToken"] != connection["accessToken"] {
                return Some(Ok(stored));
            }
            let Some(refresh) = stored["refreshToken"].as_str() else {
                return Some(Err(self
                    .needs_reconnect(source, &stored)?
                    .unwrap_or_else(|f| f)));
            };
            let grant = json!({"grant_type": "refresh_token", "refresh_token": refresh});
            let tokens = match broker_token(source, &grant)? {
                Err(f) => return Some(Err(f)),
                Ok(None) => {
                    return Some(Err(self
                        .needs_reconnect(source, &stored)?
                        .unwrap_or_else(|f| f)));
                }
                Ok(Some(tokens)) => tokens,
            };
            let refresh_token = tokens
                .1
                .map_or_else(|| stored["refreshToken"].clone(), Value::String);
            let next = spread(
                &stored,
                &[
                    ("accessToken", json!(tokens.0)),
                    ("refreshToken", refresh_token),
                    ("expiresAt", tokens.2.map_or(Value::Null, Value::String)),
                ],
            );
            if let Err(f) = keychain(connection::write(&self.profile, source, &next))? {
                return Some(Err(f));
            }
            Some(Ok(next))
        })?
        .unwrap_or_else(|()| Some(Err(busy())))
    }

    /// `call`: the request with the token, sent again while the source rate-limits it.
    fn send(&self, source: &str, token: &str, request: &Request) -> Got<Response> {
        let Request {
            method,
            url,
            headers: own,
            body,
        } = *request;
        let bearer = format!("Bearer {token}");
        let mut headers: Vec<(&str, &str)> = own
            .iter()
            .filter(|(name, _)| !["authorization", "accept"].contains(name))
            .copied()
            .collect();
        headers.extend([
            ("authorization", bearer.as_str()),
            ("accept", "application/json"),
        ]);
        for tried in 1..=3 {
            let response = match crate::shared::net::http::request(method, url, &headers, body)? {
                Err(message) => return Some(Err(Failure::internal(message))),
                Ok(r) => r,
            };
            if self.token.is_some() || !limited(&response) {
                return Some(Ok(response));
            }
            if tried == 3 {
                let message = format!(
                    "{} is rate limiting Mesa (HTTP {} 3 times): try again in a minute",
                    connection::label(source),
                    response.status
                );
                return Some(Err(Failure::internal(message)));
            }
            std::thread::sleep(std::time::Duration::from_millis(wait_ms(&response, tried)));
        }
        None
    }

    /// `authorizedFetch(deps, source)(url, init)`; a body is JSON.
    pub fn fetch(
        &self,
        source: &str,
        method: &str,
        url: &str,
        body: Option<&str>,
    ) -> Got<Response> {
        let content = [("content-type", "application/json")];
        let headers: &[(&str, &str)] = if body.is_some() { &content } else { &[] };
        self.request(
            source,
            &Request {
                method,
                url,
                headers,
                body,
            },
        )
    }

    /// `authorizedFetch(deps, source)(url, init)` with the caller's own headers.
    pub fn request(&self, source: &str, request: &Request) -> Got<Response> {
        if let Err(refused) = crate::profile::managed::rules::source(source) {
            return Some(Err(refused));
        }
        if let Some(token) = &self.token {
            return self.send(source, token, request);
        }
        let read = keychain(connection::read(&self.profile, source))?;
        let mut connection = match read {
            Err(f) => return Some(Err(f)),
            Ok(None) => return Some(Err(not_connected(source))),
            Ok(Some(c)) => c,
        };
        if connection["status"] == "needs-reconnect" {
            return Some(Err(reconnect(source)));
        }
        let mut refreshed = false;
        let expires = connection["expiresAt"]
            .as_str()
            .and_then(crate::shared::formats::schema::iso_ms);
        if expires.is_some_and(|at| at - 60_000 <= crate::shared::state::now_ms()) {
            connection = match self.refresh(source, &connection)? {
                Err(f) => return Some(Err(f)),
                Ok(c) => c,
            };
            refreshed = true;
        }
        let token = connection["accessToken"].as_str()?.to_owned();
        let response = match self.send(source, &token, request)? {
            Err(f) => return Some(Err(f)),
            Ok(r) => r,
        };
        if response.status != 401 || matches_ci(&response.body, "team not authorized") {
            return Some(Ok(response));
        }
        if matches_ci(&response.body, "scope does not match") {
            return Some(Err(scope(source)));
        }
        if refreshed {
            return Some(Err(self
                .needs_reconnect(source, &connection)?
                .unwrap_or_else(|f| f)));
        }
        connection = match self.refresh(source, &connection)? {
            Err(f) => return Some(Err(f)),
            Ok(c) => c,
        };
        let token = connection["accessToken"].as_str()?.to_owned();
        let again = match self.send(source, &token, request)? {
            Err(f) => return Some(Err(f)),
            Ok(r) => r,
        };
        if again.status == 401 && matches_ci(&again.body, "scope does not match") {
            return Some(Err(scope(source)));
        }
        if again.status == 401 {
            return Some(Err(self
                .needs_reconnect(source, &connection)?
                .unwrap_or_else(|f| f)));
        }
        Some(Ok(again))
    }

    /// A GET.
    pub fn get(&self, source: &str, url: &str) -> Got<Response> {
        self.fetch(source, "GET", url, None)
    }
}

const REFUSED: [&str; 4] = [
    "invalid_grant",
    "unauthorized_client",
    "bad_verification_code",
    "bad_refresh_token",
];

/// `brokerToken`: the new access token, the rotated refresh token and when it expires; `Ok(None)`
/// when the vendor refused the grant.
#[allow(clippy::type_complexity)]
pub fn broker_token(
    source: &str,
    grant: &Value,
) -> Got<Option<(String, Option<String>, Option<String>)>> {
    if let Err(refused) = crate::profile::managed::rules::source(source) {
        return Some(Err(refused));
    }
    let now = crate::shared::state::now_ms();
    let broker = broker();
    let url = format!("{broker}/token/{source}");
    let headers = [("content-type", "application/json")];
    let body = crate::shared::formats::js_json::compact(grant);
    let response = match crate::shared::net::http::request("POST", &url, &headers, Some(&body))? {
        Err(message) => {
            let message = format!("cannot reach the broker at {broker}: TypeError: {message}");
            return Some(Err(Failure::internal(message)));
        }
        Ok(r) => r,
    };
    let body = response.json()?;
    let error = body
        .as_ref()
        .and_then(|b| b.get("error"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    if !response.ok() || error.is_some() {
        if error.as_deref().is_some_and(|e| REFUSED.contains(&e)) {
            return Some(Ok(None));
        }
        if error.as_deref() == Some("not_configured") {
            return Some(Err(not_there(source)));
        }
        let why = error.unwrap_or_else(|| format!("HTTP {}", response.status));
        let message = format!("the broker could not get a {source} token: {why}");
        return Some(Err(Failure::internal(message)));
    }
    let unexpected = || {
        Some(Err(Failure::internal(
            "the broker answered an unexpected token",
        )))
    };
    let Some(body) = body.filter(Value::is_object) else {
        return unexpected();
    };
    let Some(access) = body.get("access_token").and_then(Value::as_str) else {
        return unexpected();
    };
    let refresh = match body.get("refresh_token") {
        None => None,
        Some(Value::String(r)) => Some(r.clone()),
        Some(_) => return unexpected(),
    };
    let expires = match body.get("expires_in") {
        None => None,
        Some(n) => match n.as_f64() {
            Some(s) => Some(crate::shared::state::iso(now + (s * 1000.0).trunc() as i64)),
            None => return unexpected(),
        },
    };
    Some(Ok(Some((access.to_owned(), refresh, expires))))
}
