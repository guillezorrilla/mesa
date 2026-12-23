//! Whether a file is a release of Mesa's: signed with the updater's key, for the version it is offered
//! as (ADR-0018, ADR-0049). The app's updater asks the same of a Mac's; this is Linux's.

use minisign_verify::{PublicKey, Signature};
use serde_json::Value;

/// Where the app's updater has the key, so there is one.
const APP: &str = include_str!("../../../../apps/desktop/src-tauri/tauri.conf.json");

fn key() -> Option<String> {
    #[cfg(debug_assertions)]
    if let Ok(key) = std::env::var("MESA_TEST_UPDATE_KEY") {
        return Some(key);
    }
    let app: Value = serde_json::from_str(APP).ok()?;
    Some(app["plugins"]["updater"]["pubkey"].as_str()?.to_owned())
}

/// Tauri writes a key and a signature as the base64 of minisign's file.
fn text(encoded: &str) -> Option<String> {
    let bytes = crate::library::signing::signature::base64(encoded.trim())?;
    String::from_utf8(bytes).ok()
}

/// Nothing when `bytes` are Mesa `version`, by the feed's `signature` of them; else why not.
pub fn check(bytes: &[u8], signature: &str, version: &str) -> Result<(), String> {
    by(&key().unwrap_or_default(), bytes, signature, version)
}

fn by(key: &str, bytes: &[u8], signature: &str, version: &str) -> Result<(), String> {
    let key = text(key).and_then(|key| PublicKey::decode(&key).ok());
    let key = key.ok_or("this Mesa has no key to check it with")?;
    let signature = text(signature).and_then(|text| Signature::decode(&text).ok());
    let signature = signature.ok_or("it has no signature that reads")?;
    // A release signs the hash of its file; a signature of the older kind, of the file itself, is refused.
    let checked = key.verify(bytes, &signature, false);
    checked.map_err(|_| "its signature is not Mesa's")?;
    // Signed with the rest, so a feed cannot offer an older release as a newer one.
    let mut said = signature.trusted_comment().split('\t');
    match said.find_map(|part| part.strip_prefix("version:")) {
        Some(signed) if signed == version => Ok(()),
        Some(signed) => Err(format!("it was signed as version {signed}")),
        None => Err("its signature names no version".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::formats::base64url::standard;

    const KEY: &str = include_str!("../../../mesa-cli/tests/fixtures/update/key.pub");
    const FILE: &[u8] = include_bytes!("../../../mesa-cli/tests/fixtures/update/mesa.gz");
    const SIGNED: &str = include_str!("../../../mesa-cli/tests/fixtures/update/99.0.0.sig");
    /// BLAKE2b-512 of FILE, what SIGNED signs.
    const HASH: &str = "fd51201c0ea20e8331f71db396e63ed162fb597263312bb84b74f218d7c9e490a7eebddf763574e608d986d2f18503d87be29db8d3d0db699d33168639131e90";

    #[test]
    fn a_release_is_the_file_and_the_version_its_key_signed() {
        assert_eq!(by(KEY, FILE, SIGNED, "99.0.0"), Ok(()));
        let why = |key: &str, bytes: &[u8], signature: &str, version: &str| {
            by(key, bytes, signature, version).unwrap_err()
        };
        let changed = [FILE, b"\n"].concat();
        assert!(why(KEY, &changed, SIGNED, "99.0.0").contains("not Mesa's"));
        assert!(why(KEY, FILE, "", "99.0.0").contains("no signature"));
        assert!(why(KEY, FILE, SIGNED, "99.0.1").contains("signed as version 99.0.0"));
        // The key the app has, which signed none of these.
        let app: Value = serde_json::from_str(APP).unwrap();
        let theirs = app["plugins"]["updater"]["pubkey"].as_str().unwrap();
        assert!(why(theirs, FILE, SIGNED, "99.0.0").contains("not Mesa's"));
    }

    #[test]
    fn a_comment_changed_after_signing_is_refused() {
        let older = include_str!("../../../mesa-cli/tests/fixtures/update/98.0.0.sig");
        let newer = text(older).unwrap().replace("98.0.0", "99.0.0");
        let why = by(KEY, FILE, &standard(newer.as_bytes()), "99.0.0").unwrap_err();
        assert!(why.contains("not Mesa's"), "{why}");
    }

    #[test]
    fn a_signature_of_the_older_kind_is_refused() {
        let hash: Vec<u8> = (0..64)
            .map(|i| u8::from_str_radix(&HASH[i * 2..i * 2 + 2], 16).unwrap())
            .collect();
        // The same signature marked as one of the hash's bytes themselves, which it truly is.
        let signed = text(SIGNED).unwrap();
        let line = signed.lines().nth(1).unwrap();
        let mut bytes = crate::library::signing::signature::base64(line).unwrap();
        assert_eq!(&bytes[..2], b"ED");
        bytes[1] = b'd';
        let legacy = signed.replace(line, &standard(&bytes));
        let key = PublicKey::decode(&text(KEY).unwrap()).unwrap();
        let signature = Signature::decode(&legacy).unwrap();
        assert!(key.verify(&hash, &signature, true).is_ok());
        assert!(by(KEY, &hash, &standard(legacy.as_bytes()), "99.0.0").is_err());
    }
}
