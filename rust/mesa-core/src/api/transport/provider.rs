//! Local authorization for a single resolved HTTP hop. No provider discovery or key storage.
use super::{
    Resolved,
    auth::{Credentials, valid},
};
use crate::api::Scheme;
use crate::shared::{
    net::http::{form_encode, quoted},
    state,
};
use data_encoding::{BASE64, BASE64URL_NOPAD as URL64};
use ring::{hmac, rand::SystemRandom, rsa::KeyPair, signature::RSA_PKCS1_SHA256};
use serde_json::json;
use url::Position;

const INVALID: &str = "Supply valid single-line credentials for the selected provider.";

fn mac(key: &str, message: &str) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA256, key.as_bytes());
    BASE64.encode(hmac::sign(&key, message.as_bytes()).as_ref())
}

fn identifier(value: &str) -> bool {
    valid(value)
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.:/~".contains(&c))
}

pub(super) fn apply(
    scheme: Scheme,
    values: &Credentials,
    hop: &mut Resolved<'_>,
    verify_tls: bool,
) -> Result<(), String> {
    let url = &hop.url;
    let local = matches!(url.host(), Some(url::Host::Ipv4(ip)) if ip.is_loopback())
        || matches!(url.host(), Some(url::Host::Ipv6(ip)) if ip.is_loopback());
    if !(url.scheme() == "https" && verify_tls || url.scheme() == "http" && local) {
        return Err("Use verified HTTPS or an HTTP loopback IP for provider authorization.".into());
    }
    if matches!(scheme, Scheme::Oauth1 | Scheme::Hawk | Scheme::EdgeGrid)
        && (hop.upload.is_some() || !hop.body.is_empty())
    {
        return Err("This signing method currently requires a request without a body.".into());
    }
    let now = state::now_ms();
    let seconds = now / 1000;
    let nonce = state::uuid().ok_or("Could not create a request nonce.")?;
    let resource = &url[Position::BeforePath..Position::AfterQuery];
    let method = hop.method;
    if matches!(scheme, Scheme::Oauth1 | Scheme::Hawk | Scheme::EdgeGrid)
        && method.bytes().any(|c| c.is_ascii_lowercase())
    {
        return Err("Use an uppercase HTTP method for request signing.".into());
    }
    let private = &mut hop.private;
    let mut protect = |fields: &[&str]| -> Result<(), &'static str> {
        if !fields.iter().all(|s| valid(s)) {
            return Err(INVALID);
        }
        private.extend(fields.iter().map(|s| s.to_string()));
        Ok(())
    };
    let header = match (scheme, values) {
        (Scheme::Oauth2, Credentials::Oauth2 { access_token }) => {
            protect(&[access_token])?;
            let token = access_token.trim_end_matches('=');
            if token.is_empty()
                || !token
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-._~+/".contains(&c))
            {
                return Err(INVALID.into());
            }
            format!("Bearer {access_token}")
        }
        (
            Scheme::Jwt,
            Credentials::Jwt {
                issuer,
                audience,
                signing_secret,
            },
        ) => {
            protect(&[issuer, audience, signing_secret])?;
            if signing_secret.len() < 32 {
                return Err("Use at least 32 bytes for the HS256 secret.".into());
            }
            let text = jwt(
                json!({"alg":"HS256","typ":"JWT"}),
                issuer,
                audience,
                seconds,
                &nonce,
            );
            let key = hmac::Key::new(hmac::HMAC_SHA256, signing_secret.as_bytes());
            let sig = URL64.encode(hmac::sign(&key, text.as_bytes()).as_ref());
            private.push(sig.clone());
            format!("Bearer {text}.{sig}")
        }
        (
            Scheme::Asap,
            Credentials::Asap {
                issuer,
                audience,
                key_id,
                private_key,
            },
        ) => {
            protect(&[issuer, audience, key_id, private_key])?;
            let key = BASE64.decode(private_key.as_bytes()).map_err(|_| INVALID)?;
            let key = KeyPair::from_pkcs8(&key)
                .map_err(|_| "Use an RSA PKCS#8 private key in Base64 DER format.")?;
            let text = jwt(
                json!({"alg":"RS256","typ":"JWT","kid":key_id}),
                issuer,
                audience,
                seconds,
                &nonce,
            );
            let mut signature = vec![0; key.public().modulus_len()];
            key.sign(
                &RSA_PKCS1_SHA256,
                &SystemRandom::new(),
                text.as_bytes(),
                &mut signature,
            )
            .map_err(|_| "Could not sign the ASAP token.")?;
            let sig = URL64.encode(&signature);
            private.push(sig.clone());
            format!("Bearer {text}.{sig}")
        }
        (Scheme::Hawk, Credentials::Hawk { hawk_id, hawk_key }) if identifier(hawk_id) => {
            protect(&[hawk_id, hawk_key])?;
            let host = url.host_str().ok_or(INVALID)?;
            let port = url.port_or_known_default().ok_or(INVALID)?;
            let normalized = format!(
                "hawk.1.header\n{seconds}\n{nonce}\n{method}\n{resource}\n{host}\n{port}\n\n\n"
            );
            let sig = mac(hawk_key, &normalized);
            private.push(sig.clone());
            format!(r#"Hawk id="{hawk_id}", ts="{seconds}", nonce="{nonce}", mac="{sig}""#)
        }
        (
            Scheme::EdgeGrid,
            Credentials::EdgeGrid {
                client_token,
                client_secret,
                access_token,
            },
        ) if identifier(client_token) && identifier(access_token) => {
            protect(&[client_token, client_secret, access_token])?;
            let time = format!("{}+0000", state::iso(now)[..19].replace('-', ""));
            let prefix = format!(
                "EG1-HMAC-SHA256 client_token={client_token};access_token={access_token};timestamp={time};nonce={nonce};"
            );
            let host = &url[Position::BeforeHost..Position::AfterPort];
            let data = format!(
                "{method}\t{}\t{host}\t{resource}\t\t\t{prefix}",
                url.scheme()
            );
            let sig = mac(&mac(client_secret, &time), &data);
            private.push(sig.clone());
            format!("{prefix}signature={sig}")
        }
        (
            Scheme::Oauth1,
            Credentials::Oauth1 {
                consumer_key,
                consumer_secret,
                token,
                token_secret,
            },
        ) => {
            protect(&[consumer_key, consumer_secret, token, token_secret])?;
            let params = [
                ("oauth_consumer_key", encode(consumer_key)),
                ("oauth_nonce", nonce),
                ("oauth_signature_method", "HMAC-SHA1".into()),
                ("oauth_timestamp", seconds.to_string()),
                ("oauth_token", encode(token)),
                ("oauth_version", "1.0".into()),
            ];
            let mut pairs = Vec::new();
            for (key, value) in url.query_pairs() {
                if key.starts_with("oauth_") {
                    return Err("Remove OAuth parameters from the URL before signing.".into());
                }
                pairs.push((encode(&key), encode(&value)));
            }
            pairs.extend(params.iter().map(|(k, v)| (k.to_string(), v.clone())));
            pairs.sort_unstable();
            let query = pairs
                .into_iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("&");
            let base = format!(
                "{method}&{}&{}",
                encode(&url[..Position::AfterPath]),
                encode(&query)
            );
            let key = format!("{}&{}", encode(consumer_secret), encode(token_secret));
            let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, key.as_bytes());
            let sig = BASE64.encode(hmac::sign(&key, base.as_bytes()).as_ref());
            let fields = params
                .iter()
                .map(|(k, v)| format!(r#"{k}="{v}""#))
                .collect::<Vec<_>>()
                .join(", ");
            private.push(sig.clone());
            private.push(encode(token));
            format!(r#"OAuth {fields}, oauth_signature="{}""#, encode(&sig))
        }
        _ => return Err(INVALID.into()),
    };
    private.push(header.split_once(' ').ok_or(INVALID)?.1.to_owned());
    hop.options.push_str(&format!(
        "header = {}\n",
        quoted(&format!("Authorization: {header}"))
    ));
    Ok(())
}

fn jwt(header: serde_json::Value, issuer: &str, audience: &str, now: i64, nonce: &str) -> String {
    let claims = json!({"iss":issuer,"aud":audience,"iat":now,"exp":now+60,"jti":nonce});
    format!(
        "{}.{}",
        URL64.encode(header.to_string().as_bytes()),
        URL64.encode(claims.to_string().as_bytes())
    )
}

fn encode(value: &str) -> String {
    form_encode(value)
        .replace('+', "%20")
        .replace('*', "%2A")
        .replace("%7E", "~")
}
