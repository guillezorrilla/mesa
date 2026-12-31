//! Gets an OAuth 2 access token from a provider the person names. Nothing is kept.
use super::{auth::valid, endpoint, local, oauth};
use crate::shared::{
    formats::base64url,
    net::{http, loopback},
    random,
};
use data_encoding::BASE64;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};
use url::{Url, form_urlencoded};

const SIGN_IN: Duration = Duration::from_secs(300);
const REPLY: Duration = Duration::from_secs(30);
const PAGE: &str =
    "<!doctype html><title>Mesa</title><p>Signed in. You can close this tab and return to Mesa.";
const CANCELLED: &str = "Getting a token was cancelled or took over five minutes.";
const UNREADABLE: &str = "The provider's answer has no usable access token.";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Grant {
    AuthorizationCode,
    ClientCredentials,
    Password,
    RefreshToken,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::api) struct Ask {
    grant: Grant,
    token_url: String,
    client_id: String,
    #[serde(default)]
    client_secret: String,
    /// Send the client's secret in the body instead of a Basic header.
    #[serde(default)]
    client_in_body: bool,
    #[serde(default)]
    scope: String,
    #[serde(default)]
    authorize_url: String,
    /// Where the browser returns: /callback on a loopback port of this Mac.
    #[serde(default)]
    callback: String,
    #[serde(default)]
    pkce: bool,
    #[serde(default)]
    state: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    refresh_token: String,
    pub attempt: Option<String>,
}

fn secret() -> Result<String, String> {
    random::bytes::<32>()
        .map(|bytes| base64url::encode(&bytes))
        .map_err(|_| "Could not create a sign-in state.".into())
}

/// A secret goes to verified HTTPS or to this Mac.
fn provider(raw: &str, name: &str) -> Result<Url, String> {
    endpoint(raw, None)
        .ok()
        .filter(|url| url.fragment().is_none() && (url.scheme() == "https" || local(url)))
        .ok_or_else(|| format!("Enter the {name} as HTTPS, or HTTP on a loopback IP."))
}

fn callback(raw: &str) -> Result<(Url, u16), String> {
    Url::parse(raw)
        .ok()
        .filter(|url| {
            url.scheme() == "http"
                && matches!(url.host_str(), Some("127.0.0.1" | "localhost"))
                && url.path() == "/callback"
                && url.query().is_none()
                && url.fragment().is_none()
        })
        .and_then(|url| url.port().map(|port| (url, port)))
        .ok_or_else(|| "Use a callback such as http://127.0.0.1:8976/callback.".into())
}

/// The provider's own words, short and on one line.
fn refusal(code: &str, description: &str) -> String {
    let clean = |text: &str| -> String {
        let text = text.chars().filter(|c| !c.is_control());
        text.take(200).collect()
    };
    match (clean(code), clean(description)) {
        (code, _) if code.is_empty() => "The provider refused the request.".into(),
        (code, why) if why.is_empty() => format!("The provider refused: {code}."),
        (code, why) => format!("The provider refused: {code}. {why}"),
    }
}

impl Ask {
    /// `browse` opens the provider's page in the person's browser.
    pub(in crate::api) fn token(
        &self,
        stopped: &dyn Fn() -> bool,
        browse: impl FnOnce(&str) -> Result<(), String>,
    ) -> Result<Value, String> {
        let token_url = provider(&self.token_url, "access token URL")?;
        if !valid(&self.client_id) || !(self.client_secret.is_empty() || valid(&self.client_secret))
        {
            return Err("Enter a client ID, and a secret on one line.".into());
        }
        let mut form = vec![];
        match self.grant {
            Grant::ClientCredentials => form.push(("grant_type", "client_credentials".to_owned())),
            Grant::Password => {
                if !valid(&self.username) || !valid(&self.password) {
                    return Err("Enter the username and password.".into());
                }
                form.push(("grant_type", "password".into()));
                form.push(("username", self.username.clone()));
                form.push(("password", self.password.clone()));
            }
            Grant::RefreshToken => {
                if !valid(&self.refresh_token) {
                    return Err("There is no refresh token to use.".into());
                }
                form.push(("grant_type", "refresh_token".into()));
                form.push(("refresh_token", self.refresh_token.clone()));
            }
            Grant::AuthorizationCode => {
                let verifier = if self.pkce { secret()? } else { String::new() };
                let code = self.sign_in(&verifier, stopped, browse)?;
                form.push(("grant_type", "authorization_code".into()));
                form.push(("code", code));
                form.push(("redirect_uri", self.callback.clone()));
                if self.pkce {
                    form.push(("code_verifier", verifier));
                }
            }
        }
        if !self.scope.is_empty() && !matches!(self.grant, Grant::AuthorizationCode) {
            form.push(("scope", self.scope.clone()));
        }
        // GitHub answers with a form unless it is asked for JSON.
        let mut options = "header = \"Accept: application/json\"\n".to_owned();
        if self.client_in_body || self.client_secret.is_empty() {
            form.push(("client_id", self.client_id.clone()));
            if !self.client_secret.is_empty() {
                form.push(("client_secret", self.client_secret.clone()));
            }
        } else {
            let login = format!(
                "{}:{}",
                http::form_encode(&self.client_id),
                http::form_encode(&self.client_secret)
            );
            let basic = format!("Authorization: Basic {}", BASE64.encode(login.as_bytes()));
            options.push_str(&format!("header = {}\n", http::quoted(&basic)));
        }
        let form = form_urlencoded::Serializer::new(String::new())
            .extend_pairs(form)
            .finish();
        let reply = oauth::fetch(
            &token_url,
            Some(form),
            options,
            Instant::now() + REPLY,
            stopped,
        )
        .map_err(|_| "Could not reach the access token URL.")?;
        let body: Value = serde_json::from_str(&reply.body).unwrap_or_default();
        let text = |key: &str| body[key].as_str().unwrap_or_default();
        // Some providers send an empty error beside the token.
        let refused = !matches!(&body["error"], Value::Null) && body["error"] != "";
        if reply.status != 200 || refused {
            return Err(refusal(text("error"), text("error_description")));
        }
        if !valid(text("access_token")) {
            return Err(UNREADABLE.into());
        }
        // Some providers write the seconds as text.
        let seconds = &body["expires_in"];
        let seconds = seconds.as_u64().or_else(|| seconds.as_str()?.parse().ok());
        Ok(json!({
            "accessToken": text("access_token"),
            "tokenType": text("token_type"),
            "refreshToken": body["refresh_token"].as_str().filter(|token| valid(token)),
            "expiresIn": seconds,
            "scope": body["scope"].as_str(),
        }))
    }

    /// The code the browser brings back, once its state matches.
    fn sign_in(
        &self,
        verifier: &str,
        stopped: &dyn Fn() -> bool,
        browse: impl FnOnce(&str) -> Result<(), String>,
    ) -> Result<String, String> {
        let mut page = provider(&self.authorize_url, "auth URL")?;
        let (_, port) = callback(&self.callback)?;
        let state = match self.state.as_str() {
            "" => secret()?,
            state => state.to_owned(),
        };
        let listener = loopback::listen(port)
            .map_err(|_| "Another program uses the callback's port. Choose another one.")?;
        {
            let mut query = page.query_pairs_mut();
            query.extend_pairs([
                ("response_type", "code"),
                ("client_id", &self.client_id),
                ("redirect_uri", &self.callback),
                ("state", &state),
            ]);
            if !self.scope.is_empty() {
                query.append_pair("scope", &self.scope);
            }
            if !verifier.is_empty() {
                let challenge = base64url::encode(&Sha256::digest(verifier.as_bytes()));
                query.append_pair("code_challenge", &challenge);
                query.append_pair("code_challenge_method", "S256");
            }
        }
        browse(page.as_str())?;
        let query = listener
            .callback(SIGN_IN, PAGE, || !stopped())
            .map_err(|_| "Could not wait for the browser.")?
            .ok_or(CANCELLED)?;
        let get = |name: &str| {
            let mut pairs = form_urlencoded::parse(query.as_bytes());
            pairs
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.into_owned())
        };
        if get("state").as_deref() != Some(&state) {
            return Err("The browser came back from a different sign-in. Try again.".into());
        }
        if let Some(code) = get("error") {
            return Err(refusal(
                &code,
                &get("error_description").unwrap_or_default(),
            ));
        }
        get("code")
            .filter(|code| valid(code))
            .ok_or_else(|| "The provider returned no code.".into())
    }
}
