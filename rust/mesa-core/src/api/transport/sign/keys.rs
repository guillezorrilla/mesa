//! Signs text with a key typed for one send.
use data_encoding::{BASE64, BASE64URL_NOPAD};
use ring::{
    digest, hmac,
    rand::SystemRandom,
    rsa::KeyPair,
    signature::{self, EcdsaKeyPair, RsaEncoding},
};

const KEY: &str =
    "Use an RSA or EC private key as PKCS#8 PEM, or its Base64 DER without the header lines.";
const ALGORITHM: &str = "Choose a supported signing algorithm.";

/// PEM or its bare Base64, whose line breaks a single-line field may have dropped.
fn der(key: &str) -> Result<Vec<u8>, &'static str> {
    let body = match key.split_once("-----BEGIN ") {
        Some((_, rest)) => rest
            .split_once("-----")
            .and_then(|(_, body)| body.split_once("-----END"))
            .map(|(body, _)| body)
            .ok_or(KEY)?,
        None => key,
    };
    let text: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    match BASE64.decode(text.as_bytes()) {
        Ok(der) if !der.is_empty() => Ok(der),
        _ => Err(KEY),
    }
}

/// A PKCS#1 v1.5 or PSS signature, as `encoding` says.
pub(super) fn rsa(
    encoding: &'static dyn RsaEncoding,
    key: &str,
    text: &[u8],
) -> Result<Vec<u8>, &'static str> {
    let der = der(key)?;
    let pair = KeyPair::from_pkcs8(&der)
        .or_else(|_| KeyPair::from_der(&der))
        .map_err(|_| KEY)?;
    let mut signature = vec![0; pair.public().modulus_len()];
    pair.sign(encoding, &SystemRandom::new(), text, &mut signature)
        .map_err(|_| "Could not sign with this private key.")?;
    Ok(signature)
}

pub(super) fn mac(algorithm: hmac::Algorithm, key: &[u8], text: &str) -> String {
    let key = hmac::Key::new(algorithm, key);
    BASE64.encode(hmac::sign(&key, text.as_bytes()).as_ref())
}

pub(super) fn hash(algorithm: &'static digest::Algorithm, bytes: &[u8]) -> String {
    BASE64.encode(digest::digest(algorithm, bytes).as_ref())
}

/// The raw signature of a JSON Web Token's text.
pub(super) fn token(
    algorithm: &str,
    key: &str,
    base64: bool,
    text: &[u8],
) -> Result<Vec<u8>, &'static str> {
    let shared = match algorithm {
        "HS256" => Some(hmac::HMAC_SHA256),
        "HS384" => Some(hmac::HMAC_SHA384),
        "HS512" => Some(hmac::HMAC_SHA512),
        _ => None,
    };
    if let Some(shared) = shared {
        let secret = if base64 {
            BASE64
                .decode(key.as_bytes())
                .or_else(|_| BASE64URL_NOPAD.decode(key.trim_end_matches('=').as_bytes()))
                .map_err(|_| "The secret is not Base64.")?
        } else {
            key.as_bytes().to_vec()
        };
        if secret.is_empty() {
            return Err("Enter the signing secret.");
        }
        return Ok(hmac::sign(&hmac::Key::new(shared, &secret), text)
            .as_ref()
            .to_vec());
    }
    let curve = match algorithm {
        "ES256" => Some(&signature::ECDSA_P256_SHA256_FIXED_SIGNING),
        "ES384" => Some(&signature::ECDSA_P384_SHA384_FIXED_SIGNING),
        _ => None,
    };
    if let Some(curve) = curve {
        let random = SystemRandom::new();
        let pair = EcdsaKeyPair::from_pkcs8(curve, &der(key)?, &random).map_err(|_| KEY)?;
        let signature = pair.sign(&random, text).map_err(|_| KEY)?;
        return Ok(signature.as_ref().to_vec());
    }
    let encoding: &'static dyn RsaEncoding = match algorithm {
        "RS256" => &signature::RSA_PKCS1_SHA256,
        "RS384" => &signature::RSA_PKCS1_SHA384,
        "RS512" => &signature::RSA_PKCS1_SHA512,
        "PS256" => &signature::RSA_PSS_SHA256,
        "PS384" => &signature::RSA_PSS_SHA384,
        "PS512" => &signature::RSA_PSS_SHA512,
        _ => return Err(ALGORITHM),
    };
    rsa(encoding, key, text)
}
