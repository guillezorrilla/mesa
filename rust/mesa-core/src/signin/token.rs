//! The checks an ID token has to pass, in the order docs/spikes/company-sign-in.md gives (OpenID Connect
//! Core 3.1.3.7). TLS would let a client leave the signature out; Mesa does not.

use ring::signature::{RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents};
use serde_json::Value;

use crate::shared::formats::base64url::decode;
use crate::signin::exchange::{Endpoints, Got, No, document};
use crate::signin::kept::Person;
use crate::signin::provider::{Kind, Provider};

/// The tenant of every personal Microsoft account, which is no company even when a config lists it.
const MICROSOFT_PERSONAL: &str = "9188040d-6c67-4c5b-b112-36a304b66dad";
/// How far the token's times may be from the Mac's clock, in seconds.
const SKEW: i64 = crate::signin::clock::SKEW / 1000;

fn no<T>(code: &str) -> Got<T> {
    Err(No::refused(code))
}

/// The person `token` is about; only when every check passed. `nonce` is the one sent at the sign-in,
/// which a renewal's token may leave out. `now` is in seconds.
pub fn verify(
    provider: &Provider,
    client: &str,
    endpoints: &Endpoints,
    token: &str,
    nonce: &str,
    renewal: bool,
    now: i64,
) -> Got<Person> {
    let parts: Vec<&str> = token.split('.').collect();
    let [head_text, claims_text, signature] = parts[..] else {
        return no("token_shape");
    };
    let read = |text: &str| {
        let value: Value = serde_json::from_slice(&decode(text)?).ok()?;
        value.is_object().then_some(value)
    };
    let (Some(head), Some(signature)) = (read(head_text), decode(signature)) else {
        return no("token_shape");
    };
    // The algorithm is Mesa's choice and never the token's.
    if head["alg"] != "RS256" {
        return no("alg");
    }
    if head.get("crit").is_some() {
        return no("crit");
    }
    let Some(kid) = head["kid"].as_str() else {
        return no("kid");
    };
    // Read each time and never kept: a rotated key is found at once, and a withdrawn one stops at once.
    let keys = document(&endpoints.keys)?;
    let named = keys["keys"].as_array().into_iter().flatten();
    let named: Vec<&Value> = named.filter(|key| key["kid"] == kid).collect();
    let [key] = named[..] else {
        return no("unknown_key");
    };
    let is = |field: &str, wanted: &str| key[field].is_null() || key[field] == wanted;
    let number = |field: &str| key[field].as_str().and_then(decode);
    let (Some(n), Some(e), true) = (
        number("n"),
        number("e"),
        key["kty"] == "RSA" && is("use", "sig") && is("alg", "RS256"),
    ) else {
        return no("key");
    };
    let signed = format!("{head_text}.{claims_text}");
    let key_parts = RsaPublicKeyComponents { n: &n, e: &e };
    if key_parts
        .verify(&RSA_PKCS1_2048_8192_SHA256, signed.as_bytes(), &signature)
        .is_err()
    {
        return no("signature");
    }

    let Some(claims) = read(claims_text) else {
        return no("token_shape");
    };
    let text = |name: &str| claims[name].as_str().filter(|value| !value.is_empty());
    let Some(iss) = text("iss") else {
        return no("iss");
    };
    let issuer = provider.issuer.as_str();
    // One spelling of the issuer is kept, so that Google's other one is not another person later.
    let (iss, company) = match provider.kind {
        Kind::Google => {
            if iss != issuer && Some(iss) != issuer.strip_prefix("https://") {
                return no("iss");
            }
            match text("hd") {
                Some(hd) => (issuer, hd),
                None => return no("no_company"),
            }
        }
        Kind::Microsoft => {
            let Some(tenant) = text("tid") else {
                return no("no_company");
            };
            let guid =
                tenant.len() == 36 && tenant.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-');
            if !guid || tenant.eq_ignore_ascii_case(MICROSOFT_PERSONAL) {
                return no("no_company");
            }
            if iss != issuer.replace("{tenantid}", tenant) {
                return no("iss");
            }
            // The key says which issuer it may sign for: one tenant's, or the template for all.
            let signs_for = key["issuer"].as_str().unwrap_or_default();
            if signs_for.replace("{tenantid}", tenant) != iss {
                return no("key_issuer");
            }
            (iss, tenant)
        }
        Kind::Other if iss != issuer => return no("iss"),
        Kind::Other => (iss, iss),
    };
    let audience = match &claims["aud"] {
        Value::Array(all) if all.len() == 1 => &all[0],
        one => one,
    };
    if audience != client {
        return no("aud");
    }
    if claims.get("azp").is_some_and(|azp| azp != client) {
        return no("azp");
    }
    let (Some(expires), Some(issued)) = (claims["exp"].as_i64(), claims["iat"].as_i64()) else {
        return no("times");
    };
    if expires <= now - SKEW {
        return no("expired");
    }
    let begins = claims["nbf"].as_i64().unwrap_or(issued);
    if issued > now + SKEW || begins > now + SKEW {
        return no("not_yet");
    }
    match claims.get("nonce") {
        None if renewal => {}
        Some(given) if given == nonce => {}
        _ => return no("nonce"),
    }
    let Some(subject) = text("sub") else {
        return no("sub");
    };
    // Microsoft's sub differs for each client; oid is the person in that tenant.
    let id = match provider.kind {
        Kind::Microsoft => match text("oid") {
            Some(object) => object,
            None => return no("oid"),
        },
        _ => subject,
    };
    if !provider.allows(company) {
        return Err(No::Refused {
            code: "company".into(),
            about: Some(company.to_owned()),
        });
    }
    let shown = |name: &str| text(name).map(|value| value.chars().take(200).collect());
    Ok(Person {
        iss: iss.to_owned(),
        company: company.to_owned(),
        id: id.to_owned(),
        nonce: nonce.to_owned(),
        email: shown("email"),
        name: shown("name"),
    })
}
