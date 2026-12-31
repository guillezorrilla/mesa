//! One public-client grant against a non-interactive loopback provider. All replies stay in process.
use super::{
    Resolved,
    auth::{Credentials, valid},
    endpoint, parse,
    sign::bearer,
};
use crate::api::{Auth, Response, Scheme, SendInput};
use crate::shared::{
    formats::base64url,
    net::{http, loopback},
    process, random,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    process::Command,
    time::{Duration, Instant},
};
use url::{Url, form_urlencoded};

const LOCAL: &str = "Use HTTP authorization and token URLs on one loopback IP origin and a loopback API destination.";
const FAILED: &str = "Local OAuth 2 authorization failed before sending this hop.";
const CANCEL: &str = "OAuth 2 cancelled before sending this hop.";
const REPLY_LIMIT: usize = 128 << 10;
const EXPIRED: &str = "OAuth 2 token expired. Authorize again.";

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    token_type: String,
    expires_in: u64,
    refresh_token: Option<String>,
}

pub(super) struct Grant<'a> {
    endpoint: Url,
    client: &'a str,
    deadline: Instant,
    stopped: &'a dyn Fn() -> bool,
    access: String,
    expires: Instant,
    refresh: Option<String>,
}

fn secret() -> Result<String, &'static str> {
    random::bytes::<32>()
        .map(|b| base64url::encode(&b))
        .map_err(|_| FAILED)
}

fn provider(raw: &str) -> Result<Url, &'static str> {
    let url = endpoint(raw, None).map_err(|_| LOCAL)?;
    if !super::local(&url)
        || url.scheme() != "http"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(LOCAL);
    }
    Ok(url)
}

/// One small exchange with a provider, whose answer stays in this process.
pub(super) fn fetch(
    url: &Url,
    form: Option<String>,
    options: String,
    deadline: Instant,
    stopped: &dyn Fn() -> bool,
) -> Result<Response, &'static str> {
    if stopped() {
        return Err(CANCEL);
    }
    let left = deadline
        .saturating_duration_since(Instant::now())
        .as_millis() as u64;
    if left == 0 {
        return Err("OAuth 2 timed out before sending this hop.");
    }
    let request = Resolved {
        url: url.clone(),
        method: if form.is_some() { "POST" } else { "GET" },
        body: form.unwrap_or_default(),
        headers: vec![],
        private: vec![],
        signed: vec![],
        upload: None,
        options,
    };
    let mut command = Command::new(process::program(http::CURL));
    command.env_clear().args(["-q", "-K", "-"]);
    let result = process::capture_until(
        &mut command,
        left.div_ceil(1000),
        Some(&request.curl_input(left)),
        (REPLY_LIMIT + 1) as u64,
        stopped,
    );
    if stopped() {
        return Err(CANCEL);
    }
    let Some(process::Launched::Done(status, bytes, _)) = result else {
        return Err(FAILED);
    };
    if !status.success() || bytes.len() > REPLY_LIMIT {
        return Err(FAILED);
    }
    parse(&bytes, 0, None, false)
        .map(|r| r.0)
        .map_err(|_| FAILED)
}

impl<'a> Grant<'a> {
    pub(super) fn begin(
        send: &'a SendInput,
        hop: &mut Resolved<'_>,
        started: Instant,
        stopped: &'a dyn Fn() -> bool,
    ) -> Result<Option<Self>, String> {
        if !matches!(send.request.auth, Some(Auth::Curl(Scheme::Oauth2Pkce))) {
            return Ok(None);
        }
        let Some(Credentials::Pkce {
            authorize_url,
            token_url,
            client_id,
        }) = &send.connection.credentials
        else {
            return Err("Supply local OAuth 2 endpoints and a public client ID.".into());
        };
        let mut authorize = provider(authorize_url)?;
        let token = provider(token_url)?;
        let settings = &send.request.settings;
        if authorize.origin() != token.origin()
            || !valid(client_id)
            || !super::local(&hop.url)
            || settings.proxy
            || !settings.verify_tls
        {
            return Err(LOCAL.into());
        }
        let mut grant = Self {
            endpoint: token,
            client: client_id,
            deadline: started + Duration::from_millis(settings.timeout_ms),
            stopped,
            access: String::new(),
            expires: started,
            refresh: None,
        };
        let state = secret()?;
        let verifier = secret()?;
        let challenge = base64url::encode(&Sha256::digest(verifier.as_bytes()));
        // Reserve the callback port. Consume the redirect directly, never follow a provider URL.
        let listener = loopback::listen(0).map_err(|_| FAILED)?;
        let back = format!("http://127.0.0.1:{}/callback", listener.port);
        authorize.query_pairs_mut().extend_pairs([
            ("client_id", client_id.as_str()),
            ("response_type", "code"),
            ("redirect_uri", &back),
            ("state", &state),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
        ]);
        let answer = grant.request(&authorize, None)?;
        let mut locations = answer.headers.iter().filter(|h| h.key == "location");
        let location = &locations.next().ok_or(FAILED)?.value;
        if !matches!(answer.status, 302 | 303)
            || locations.next().is_some()
            || location.contains('#')
        {
            return Err(FAILED.into());
        }
        let query = location
            .strip_prefix(&back)
            .and_then(|s| s.strip_prefix('?'))
            .ok_or(FAILED)?;
        let mut denied = false;
        let mut code = None;
        let mut returned = None;
        for (name, value) in form_urlencoded::parse(query.as_bytes()) {
            match name.as_ref() {
                "state" if returned.is_none() => returned = Some(value.into_owned()),
                "code" if code.is_none() && valid(&value) => code = Some(value.into_owned()),
                "error" if !denied && value == "access_denied" => denied = true,
                _ => return Err(FAILED.into()),
            }
        }
        if returned.as_ref() != Some(&state) {
            return Err(FAILED.into());
        }
        if denied && code.is_none() {
            return Err(CANCEL.into());
        }
        if denied {
            return Err(FAILED.into());
        }
        let code = code.ok_or(FAILED)?;
        grant.exchange(
            &[
                ("grant_type", "authorization_code"),
                ("redirect_uri", &back),
                ("code", &code),
                ("code_verifier", &verifier),
            ],
            &mut hop.private,
        )?;
        hop.private
            .extend([client_id.clone(), code, verifier, state]);
        Ok(Some(grant))
    }

    fn request(&self, url: &Url, form: Option<String>) -> Result<Response, &'static str> {
        fetch(url, form, String::new(), self.deadline, self.stopped)
    }

    fn exchange(
        &mut self,
        fields: &[(&str, &str)],
        private: &mut Vec<String>,
    ) -> Result<(), &'static str> {
        let form = form_urlencoded::Serializer::new(String::new())
            .append_pair("client_id", self.client)
            .extend_pairs(fields.iter().copied())
            .finish();
        let issued = Instant::now();
        let reply = self.request(&self.endpoint, Some(form))?;
        if reply.status != 200 {
            return Err(FAILED);
        }
        let tokens: Tokens = serde_json::from_str(&reply.body).map_err(|_| FAILED)?;
        if !tokens.token_type.eq_ignore_ascii_case("bearer")
            || tokens.refresh_token.as_deref().is_some_and(|t| !valid(t))
        {
            return Err(FAILED);
        }
        self.access = bearer(&tokens.access_token).map_err(|_| FAILED)?;
        self.expires = issued
            .checked_add(Duration::from_secs(tokens.expires_in))
            .ok_or(FAILED)?;
        self.refresh = tokens.refresh_token;
        private.push(tokens.access_token);
        private.extend(self.refresh.iter().cloned());
        Ok(())
    }

    pub(super) fn authorize(&mut self, hop: &mut Resolved<'_>) -> Result<(), String> {
        if Instant::now() >= self.expires {
            let refresh = self.refresh.take().ok_or(EXPIRED)?;
            self.exchange(
                &[("grant_type", "refresh_token"), ("refresh_token", &refresh)],
                &mut hop.private,
            )?;
            self.refresh = None;
            if Instant::now() >= self.expires {
                return Err(EXPIRED.into());
            }
        }
        hop.options.push_str(&format!(
            "header = {}\n",
            http::quoted(&format!("Authorization: {}", self.access))
        ));
        Ok(())
    }
}
