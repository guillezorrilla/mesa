//! A company's identity provider on 127.0.0.1, with tokens signed by a key made for the run. Each case
//! changes one thing of what a right one answers.

use std::process::Command;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

use ring::digest::{SHA256, digest};
use ring::rand::SystemRandom;
use ring::rsa::{KeyPair, PublicKeyComponents};
use ring::signature::RSA_PKCS1_SHA256;
use serde_json::{Value, json};

use super::Live;
use super::http::{Answer, Request, serve};

pub const CLIENT: &str = "mesa-test-client";
pub const SECRET: &str = "test-client-secret";
pub const REFRESH: &str = "test-refresh-token";
pub const TENANT: &str = "7c1b2f04-3c5e-4f0a-9a51-0d2b7f6f8f10";
/// Where the sign-in is kept: the fake Keychain's file.
pub const KEPT: &str = "keychain/mesa.sign-in.company";

/// Made by openssl for this run, as no key belongs in the repository.
static KEY: LazyLock<KeyPair> = LazyLock::new(|| {
    let args = "genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -outform DER";
    let made = Command::new("openssl").args(args.split(' ')).output();
    let der = made.expect("openssl").stdout;
    KeyPair::from_pkcs8(&der)
        .or_else(|_| KeyPair::from_der(&der))
        .expect("an RSA key")
});

pub fn encode(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut text = String::new();
    for three in bytes.chunks(3) {
        let bits = three
            .iter()
            .fold(0u32, |all, byte| all << 8 | u32::from(*byte))
            << (8 * (3 - three.len()));
        for place in 0..=three.len() {
            text.push(LETTERS[(bits >> (18 - 6 * place)) as usize & 63] as char);
        }
    }
    text
}

fn decode(text: &str) -> String {
    let plus = text.replace('+', " ");
    let mut parts = plus.split('%');
    let mut bytes = parts.next().unwrap_or_default().as_bytes().to_vec();
    for part in parts {
        bytes.push(u8::from_str_radix(&part[..2], 16).unwrap());
        bytes.extend(&part.as_bytes()[2..]);
    }
    String::from_utf8(bytes).unwrap()
}

/// Field `name` of a form or a query.
pub fn field(form: &str, name: &str) -> Option<String> {
    let mut pairs = form.split('&').filter_map(|pair| pair.split_once('='));
    pairs.find(|(n, _)| *n == name).map(|(_, v)| decode(v))
}

/// What one case changes: a field set to null is left out.
#[derive(Clone, Default)]
pub struct Plan {
    pub claims: Value,
    pub head: Value,
    pub key: Value,
    pub discovery: Value,
    /// Of the answer in the browser.
    pub back: Value,
    /// Of the token endpoint's answer.
    pub tokens: Value,
    /// The token endpoint's status and error in place of an answer.
    pub fails: Option<(u16, &'static str)>,
    pub unsigned: bool,
    pub date: Option<&'static str>,
}

#[derive(Default)]
struct State {
    plan: Plan,
    /// The query the browser was sent to.
    asked: String,
    /// What the token endpoint was sent.
    bodies: Vec<String>,
}

pub struct Identity {
    /// For MESA_TEST_BASE_URL.
    pub base: String,
    issuer: &'static str,
    state: Arc<Mutex<State>>,
}

fn over(mut value: Value, change: &Value) -> Value {
    for (key, new) in change.as_object().into_iter().flatten() {
        match new {
            Value::Null => {
                value.as_object_mut().unwrap().remove(key);
            }
            new => value[key] = new.clone(),
        }
    }
    value
}

fn seconds() -> i64 {
    let now = std::time::UNIX_EPOCH.elapsed().unwrap();
    now.as_secs() as i64
}

fn token(issuer: &str, plan: &Plan, nonce: Option<String>) -> String {
    let now = seconds();
    let claims = json!({"iss": issuer.replace("{tenantid}", TENANT), "aud": CLIENT, "sub": "person-1",
        "hd": "larkfield.example", "tid": TENANT, "oid": "object-1", "iat": now, "exp": now + 3600,
        "nonce": nonce, "email": "ines@larkfield.example", "name": "Ines Moreau"});
    // A renewal's token has none.
    let claims = match nonce {
        Some(_) => claims,
        None => over(claims, &json!({"nonce": null})),
    };
    let claims = over(claims, &plan.claims);
    let head = over(
        json!({"alg": "RS256", "typ": "JWT", "kid": "k1"}),
        &plan.head,
    );
    let part = |value: &Value| encode(value.to_string().as_bytes());
    let text = format!("{}.{}", part(&head), part(&claims));
    let mut signature = vec![0; KEY.public().modulus_len()];
    let random = SystemRandom::new();
    KEY.sign(&RSA_PKCS1_SHA256, &random, text.as_bytes(), &mut signature)
        .unwrap();
    if plan.unsigned {
        signature[9] ^= 1;
    }
    format!("{text}.{}", encode(&signature))
}

fn said(status: u16, headers: &str, value: &Value) -> Option<Answer> {
    let headers = format!("Content-Type: application/json\r\n{headers}");
    Some((status, headers, value.to_string().into_bytes()))
}

fn answer(issuer: &str, request: Request, state: &mut State) -> Option<Answer> {
    let plan = state.plan.clone();
    let target = request.line.split(' ').nth(1)?;
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    if path.ends_with("/.well-known/openid-configuration") {
        let at = |name: &str| format!("https://id.larkfield.example/{name}");
        let known = json!({"issuer": issuer, "authorization_endpoint": at("authorize"),
            "token_endpoint": at("token"), "jwks_uri": at("keys")});
        return said(200, "", &over(known, &plan.discovery));
    }
    if path.ends_with("/authorize") {
        state.asked = query.to_owned();
        let back = json!({"code": "the-code", "state": field(query, "state")});
        let back = over(back, &plan.back);
        let pairs = back.as_object()?.iter();
        let pairs: Vec<String> = pairs
            .map(|(name, value)| format!("{name}={}", value.as_str().unwrap()))
            .collect();
        let to = format!("{}?{}", field(query, "redirect_uri")?, pairs.join("&"));
        return Some((302, format!("Location: {to}\r\n"), Vec::new()));
    }
    if path.ends_with("/keys") {
        let public: PublicKeyComponents<Vec<u8>> = KEY.public().into();
        let key = json!({"kid": "k1", "kty": "RSA", "use": "sig", "alg": "RS256",
            "issuer": issuer, "n": encode(&public.n), "e": encode(&public.e)});
        return said(200, "", &json!({"keys": [over(key, &plan.key)]}));
    }
    let body = String::from_utf8(request.body).ok()?;
    state.bodies.push(body.clone());
    let clock = Command::new("date")
        .args(["-u", "+%a, %d %b %Y %H:%M:%S GMT"])
        .env("LC_ALL", "C")
        .output();
    let now = String::from_utf8(clock.ok()?.stdout).ok()?;
    let date = format!("Date: {}\r\n", plan.date.unwrap_or(now.trim()));
    if let Some((status, error)) = plan.fails {
        return said(status, &date, &json!({"error": error}));
    }
    let first = field(&body, "grant_type")? == "authorization_code";
    if first {
        let verifier = field(&body, "code_verifier")?;
        let challenge = encode(digest(&SHA256, verifier.as_bytes()).as_ref());
        if field(&state.asked, "code_challenge")? != challenge {
            return said(400, &date, &json!({"error": "bad_verifier"}));
        }
    }
    let nonce = field(&state.asked, "nonce").filter(|_| first);
    let tokens = json!({"access_token": "test-access-token", "refresh_token": REFRESH,
        "id_token": token(issuer, &plan, nonce)});
    said(200, &date, &over(tokens, &plan.tokens))
}

impl Identity {
    /// The provider `issuer`, and a browser that signs in at once.
    pub fn new(live: &Live, issuer: &'static str) -> Identity {
        let state = Arc::new(Mutex::new(State::default()));
        let theirs = state.clone();
        let base = serve(live, move |request| {
            answer(issuer, request, &mut theirs.lock().unwrap())
        });
        let identity = Identity {
            base,
            issuer,
            state,
        };
        identity.browser(live);
        identity
    }

    pub fn google(live: &Live) -> Identity {
        Identity::new(live, "https://accounts.google.com")
    }

    /// `open` as a browser whose person signs in.
    pub fn browser(&self, live: &Live) {
        let body = format!(
            "printf '%s\\n' \"$1\" >> \"$HOME/opened\"\nurl=\"{}/$(printf %s \"$1\" | sed 's,^https://,,')\"\n(/usr/bin/curl -s -L --noproxy '*' \"$url\" >/dev/null 2>&1 &)\n",
            self.base
        );
        live.tool("open", &body);
    }

    pub fn plan(&self, plan: Plan) {
        self.lock().plan = plan;
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    pub fn asked(&self) -> String {
        self.lock().asked.clone()
    }

    pub fn bodies(&self) -> Vec<String> {
        self.lock().bodies.clone()
    }

    pub fn issuer(&self) -> &str {
        self.issuer
    }

    /// The answer of `mesa <args>` with this provider within reach.
    pub fn mesa(&self, live: &Live, args: &[&str]) -> Value {
        let args = [args, &["--json"]].concat();
        live.said(&args, "", &[("MESA_TEST_BASE_URL", &self.base)])
    }
}

/// Google as a company requires it.
pub fn required() -> Value {
    json!({"org": {"id": "larkfield", "name": "Larkfield"}, "signIn": {"required": true,
        "provider": "google", "clientId": CLIENT, "clientSecret": SECRET,
        "companies": ["larkfield.example"]}})
}

/// The kept sign-in, changed.
pub fn kept(live: &Live, change: impl FnOnce(&mut Value)) {
    let mut value: Value = serde_json::from_str(live.read(KEPT).trim()).unwrap();
    change(&mut value);
    live.write(KEPT, &value.to_string());
}

/// The kept sign-in as it would be after `hours` without a check.
pub fn aged(live: &Live, hours: i64) {
    kept(live, |kept| {
        for time in ["checked", "up", "seen", "tried"] {
            let was = kept[time].as_i64().unwrap();
            kept[time] = json!(was - hours * 3_600_000);
        }
    });
}
