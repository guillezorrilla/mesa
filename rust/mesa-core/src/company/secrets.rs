//! What the company's file holds that nobody else may read, in the login Keychain and never in the draft:
//! the key that company-only shares are sealed with, and the secret of the company's own Google client.

use crate::cli::output::Failure;
use crate::shared::keychain::{self, asked};

const SHARES: &str = "share-key";
const GOOGLE: &str = "google-client-secret";
pub(crate) const ACCOUNTS: [&str; 2] = [SHARES, GOOGLE];

pub(crate) fn service(profile: &str) -> String {
    format!("mesa.{profile}.company")
}

/// The key of the company's shares. It is made once: with another one, shares made before no longer
/// open. `made` says that this company has one, so that a lost key is not replaced without a word.
pub(super) fn share_key(profile: &str, made: bool) -> Result<String, Failure> {
    if let Some(key) = asked(keychain::get(&service(profile), SHARES))? {
        return Ok(key);
    }
    if made {
        return Err(Failure::usage(keychain::said(
            "This Mac's Keychain no longer has your company's key. It is in the file you gave your device management: put it back with mesa company key.",
        ))
        .with(serde_json::json!({"reason": "no_key", "part": "sharing"})));
    }
    let key = crate::shared::formats::base64url::standard(&crate::shared::random::bytes::<32>()?);
    asked(keychain::set(&service(profile), SHARES, &key))?;
    Ok(key)
}

/// Puts back a key the company has.
pub(super) fn keep_share_key(profile: &str, key: &str) -> Result<(), Failure> {
    if crate::profile::managed::company_key(key).is_none() {
        return Err(Failure::usage("a company key is 32 bytes in base64"));
    }
    asked(keychain::set(&service(profile), SHARES, key))
}

pub(super) fn google(profile: &str) -> Result<String, Failure> {
    asked(keychain::get(&service(profile), GOOGLE))?.ok_or_else(|| {
        Failure::usage(keychain::said(
            "Give your Google client's secret again: this Mac's Keychain has none.",
        ))
        .with(serde_json::json!({"part": "sign-in", "field": "signIn.clientSecret"}))
    })
}

pub(super) fn keep_google(profile: &str, secret: &str) -> Result<(), Failure> {
    asked(keychain::set(&service(profile), GOOGLE, secret))
}

pub(crate) fn copy(from: &str, to: &str) -> Result<(), String> {
    for account in ACCOUNTS {
        if let Some(kept) = keychain::answered(keychain::get(&service(from), account))? {
            keychain::answered(keychain::set(&service(to), account, &kept))?;
        }
    }
    Ok(())
}
