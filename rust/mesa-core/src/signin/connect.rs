//! A sign-in in the browser: the authorization code flow with PKCE (S256), `state` and `nonce`, back to a
//! listener on 127.0.0.1.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::cli::output::Failure;
use crate::profile::managed::Managed;
use crate::shared::net::http::form_param;
use crate::shared::net::loopback::{Loopback, listen};
use crate::shared::random;
use crate::signin::clock::now;
use crate::signin::exchange::{self, Endpoints, Got, No, code_of, form};
use crate::signin::kept::{self, Kept, Person};
use crate::signin::provider::{Kind, Provider};
use crate::signin::{token, words};

const PAGE: &str = "<!doctype html><meta charset=\"utf-8\"><title>Mesa</title><p>You can close this tab and return to Mesa.</p>";
const WAIT: Duration = Duration::from_secs(5 * 60);

/// A sign-in the browser is open for, in ~/.mesa, so that the app can show its link and end it. It holds
/// no token: the code verifier stays in the process that waits.
pub struct Waiting {
    id: String,
}

fn waiting_file() -> PathBuf {
    kept::file("sign-in.json")
}

fn waiting_now() -> Option<Value> {
    let text = std::fs::read_to_string(waiting_file()).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    crate::shared::process::alive(value["pid"].as_f64()?).then_some(value)
}

/// The address the person signs in at, while a sign-in waits for the browser.
pub fn link() -> Option<String> {
    waiting_now()?["url"].as_str().map(str::to_owned)
}

/// Ends a sign-in that waits; false when none does.
pub fn cancel() -> bool {
    let waits = waiting_now().is_some();
    let _ = std::fs::remove_file(waiting_file());
    waits
}

impl Waiting {
    /// Takes the place of one that waits, which then ends.
    fn begin() -> Result<Waiting, Failure> {
        let waiting = Waiting { id: secret()? };
        waiting.at(None)?;
        Ok(waiting)
    }

    fn at(&self, url: Option<&str>) -> Result<(), Failure> {
        let value = json!({"id": self.id, "pid": std::process::id(), "url": url});
        crate::shared::state::written(&waiting_file(), value.to_string().as_bytes(), 0o600)
    }

    fn goes_on(&self) -> bool {
        waiting_now().is_some_and(|value| value["id"] == self.id.as_str())
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        if self.goes_on() {
            let _ = std::fs::remove_file(waiting_file());
        }
    }
}

/// 32 random bytes as text.
fn secret() -> Result<String, Failure> {
    random::bytes::<32>().map(|bytes| crate::shared::formats::base64url::encode(&bytes))
}

/// Listens where the browser comes back to. With a fixed port the sign-in this one takes the place of
/// may need a moment to leave it.
fn listener(port: u16) -> Result<Loopback, Failure> {
    let mut tries = 0;
    loop {
        match listen(port) {
            Ok(listener) => return Ok(listener),
            Err(_) if port != 0 && tries < 20 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) if port != 0 => {
                let message = format!(
                    "the sign-in needs port {port} of this Mac (signIn.port), which another program holds: {e}"
                );
                return Err(Failure::new("sign_in_failed", message));
            }
            Err(e) => {
                let message = crate::shared::state::node_error(&e, "listen", "127.0.0.1");
                return Err(Failure::internal(message));
            }
        }
    }
}

/// What one sign-in sends and must get back.
struct Asked {
    state: String,
    nonce: String,
    verifier: String,
    back: String,
}

fn address(provider: &Provider, client: &str, endpoints: &Endpoints, asked: &Asked) -> String {
    let challenge = Sha256::digest(asked.verifier.as_bytes());
    let challenge = crate::shared::formats::base64url::encode(&challenge);
    let scopes = provider.scopes().join(" ");
    let mut fields = vec![
        ("client_id", client),
        ("redirect_uri", &asked.back),
        ("response_type", "code"),
        ("scope", &scopes),
        ("state", &asked.state),
        ("nonce", &asked.nonce),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
    ];
    if provider.kind != Kind::Other {
        // Someone with a personal account in the browser can pick the other one.
        fields.push(("prompt", "select_account"));
    }
    if provider.kind == Kind::Google {
        fields.push(("access_type", "offline"));
        // A hint for the list of accounts and no check: that is `hd` in the token.
        fields.push(match &provider.companies[..] {
            [one] => ("hd", one),
            _ => ("hd", "*"),
        });
    }
    let joint = match endpoints.authorize.contains('?') {
        true => '&',
        false => '?',
    };
    format!("{}{joint}{}", endpoints.authorize, form(&fields))
}

/// The code in the browser's answer `query`.
fn code(provider: &Provider, endpoints: &Endpoints, asked: &Asked, query: &str) -> Got<String> {
    let param = |name: &str| form_param(query, name).filter(|value| !value.is_empty());
    if param("state").as_deref() != Some(&asked.state) {
        return Err(No::refused("state"));
    }
    // Microsoft's issuer is a template until the token names the tenant; the token's own is checked.
    if provider.kind != Kind::Microsoft {
        match param("iss") {
            Some(iss) if iss != provider.issuer => return Err(No::refused("answer_iss")),
            None if endpoints.names_itself => return Err(No::refused("answer_iss")),
            _ => {}
        }
    }
    if let Some(error) = param("error") {
        return Err(No::refused(&code_of(&error)));
    }
    param("code").ok_or_else(|| No::refused("no_code"))
}

/// The person behind `code`, and the refresh token.
fn redeem(
    provider: &Provider,
    client: &str,
    endpoints: &Endpoints,
    asked: &Asked,
    code: &str,
) -> Got<(Person, String)> {
    let grant = [
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", &asked.back),
        ("code_verifier", &asked.verifier),
    ];
    let tokens = exchange::tokens(provider, client, endpoints, &grant)?;
    let seconds = now().wall / 1000;
    let nonce = &asked.nonce;
    let person = token::verify(
        provider,
        client,
        endpoints,
        &tokens.id_token,
        nonce,
        false,
        seconds,
    )?;
    // Without one the sign-in could never be checked again.
    let refresh = tokens
        .refresh
        .ok_or_else(|| No::refused("no_refresh_token"))?;
    Ok((person, refresh))
}

/// Signs a person in where `show` sends them, and keeps it. A refusal by Mesa or the provider has its
/// `reason` in the details.
pub fn sign_in(
    managed: &Managed,
    provider: &Provider,
    show: impl Fn(&str) -> Result<(), Failure>,
) -> Result<Kept, Failure> {
    let kept = tried(managed, provider, show)?;
    kept::locked(|| kept::write(&kept))
        .unwrap_or_else(|| Err(kept::BUSY.into()))
        .map_err(Failure::internal)?;
    Ok(kept)
}

/// The same with nothing kept, for whoever sets the sign-in up.
pub fn tried(
    managed: &Managed,
    provider: &Provider,
    show: impl Fn(&str) -> Result<(), Failure>,
) -> Result<Kept, Failure> {
    let client = provider.usable()?;
    let refused = |no: No| words::refused(&no, provider, managed);
    let endpoints = exchange::endpoints(provider).map_err(refused)?;
    let waiting = Waiting::begin()?;
    let listener = listener(provider.port)?;
    let asked = Asked {
        state: secret()?,
        nonce: secret()?,
        verifier: secret()?,
        back: format!("http://{}:{}/callback", provider.back(), listener.port),
    };
    let url = address(provider, client, &endpoints, &asked);
    waiting.at(Some(&url))?;
    show(&url)?;
    let Some(query) = listener.callback(WAIT, PAGE, || waiting.goes_on())? else {
        return Err(match waiting.goes_on() {
            true => Failure::new(
                "timeout",
                "the sign-in did not come back in time; try again",
            ),
            false => Failure::new("cancelled", "the sign-in was cancelled"),
        });
    };
    drop(listener);
    let code = code(provider, &endpoints, &asked, &query).map_err(refused)?;
    let (person, refresh) = redeem(provider, client, &endpoints, &asked, &code).map_err(refused)?;
    Ok(Kept::new(person, client.to_owned(), refresh, &now()))
}
