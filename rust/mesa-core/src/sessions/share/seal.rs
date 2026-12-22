//! The seal of a share (ADR-0041): gzip, then AES-256-GCM with a new nonce each time; the sealed
//! bytes are the nonce, the ciphertext and the tag.

use std::io::{Read, Write};

use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::hkdf::{HKDF_SHA256, Salt};
use ring::rand::{SecureRandom, SystemRandom};

use crate::cli::output::Failure;
use crate::shared::base64url;

/// The most bytes a sealed share may have; apps/broker/src/shares-limits.ts keeps the same.
pub(crate) const SEALED_MAX: usize = 500_000;
/// Where a reader stops unpacking.
pub(crate) const UNPACKED_MAX: usize = 20_000_000;
const AAD: &[u8] = b"mesa-share-v1";
/// What a key made with a company's is for.
const COMPANY: &[u8] = b"mesa-share-company-v1";

/// A share's key. No `Debug`: it is never printed but in the share's own link.
pub(crate) struct Key([u8; 32]);

fn random<const N: usize>() -> Result<[u8; N], Failure> {
    let mut bytes = [0u8; N];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| Failure::internal("this Mac gave no random bytes"))?;
    Ok(bytes)
}

/// A new share's id, where this Mac makes it and not the store.
pub(super) fn new_id() -> Result<String, Failure> {
    random::<16>().map(|bytes| base64url::encode(&bytes))
}

impl Key {
    pub(crate) fn new() -> Result<Key, Failure> {
        loop {
            let key = Key(random()?);
            // As `--key <key>` a leading dash would read as a flag; 1 key in 64 is drawn again.
            if !key.text().starts_with('-') {
                return Ok(key);
            }
        }
    }

    /// The key `text` is, 43 base64url characters; none for any other text.
    pub(crate) fn parse(text: &str) -> Option<Key> {
        let key = Key(base64url::decode(text)?.try_into().ok()?);
        // Leftover bits set would be a second spelling of one key.
        (key.text() == text).then_some(key)
    }

    pub(crate) fn text(&self) -> String {
        base64url::encode(&self.0)
    }

    /// The key made of this one and a `company`'s (HKDF-SHA256): neither gives it without the other.
    pub(super) fn with(&self, company: &[u8; 32]) -> Result<Key, Failure> {
        let mut made = [0; 32];
        let both = Salt::new(HKDF_SHA256, &self.0).extract(company);
        both.expand(&[COMPANY], HKDF_SHA256)
            .and_then(|key| key.fill(&mut made))
            .map_err(|_| Failure::internal("the company's key could not be used"))?;
        Ok(Key(made))
    }

    fn cipher(&self) -> Result<LessSafeKey, Failure> {
        UnboundKey::new(&AES_256_GCM, &self.0)
            .map(LessSafeKey::new)
            .map_err(|_| Failure::internal("the share's key could not be used"))
    }
}

pub(crate) fn seal(key: &Key, plain: &[u8]) -> Result<Vec<u8>, Failure> {
    let broke = |_| Failure::internal("the share could not be sealed");
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    let packed = gzip.write_all(plain).and_then(|()| gzip.finish());
    let mut packed = packed.map_err(|e| Failure::internal(e.to_string()))?;
    let nonce: [u8; NONCE_LEN] = random()?;
    key.cipher()?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(AAD),
            &mut packed,
        )
        .map_err(broke)?;
    Ok([&nonce[..], &packed].concat())
}

/// What `sealed` holds; refused for another key, a changed byte, or more than UNPACKED_MAX.
pub(crate) fn open(key: &Key, sealed: &[u8]) -> Result<Vec<u8>, Failure> {
    let shut = || {
        Failure::usage("this share does not open: the key is wrong, or it was changed")
            .with(serde_json::json!({"reason": "wrong_key"}))
    };
    let (nonce, packed) = sealed.split_first_chunk().ok_or_else(shut)?;
    let mut packed = packed.to_vec();
    let packed = key
        .cipher()?
        .open_in_place(
            Nonce::assume_unique_for_key(*nonce),
            Aad::from(AAD),
            &mut packed,
        )
        .map_err(|_| shut())?;
    let mut plain = Vec::new();
    flate2::read::GzDecoder::new(&*packed)
        .take(UNPACKED_MAX as u64 + 1)
        .read_to_end(&mut plain)
        .map_err(|_| Failure::usage("this share does not unpack"))?;
    if plain.len() > UNPACKED_MAX {
        return Err(Failure::usage(
            "this share is over 20 MB unpacked, more than Mesa reads",
        ));
    }
    Ok(plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_opens_with_its_key_alone_and_unchanged() {
        let key = Key::new().unwrap();
        let sealed = seal(&key, b"tides").unwrap();
        assert_eq!(open(&key, &sealed).unwrap(), b"tides");
        assert_ne!(
            sealed,
            seal(&key, b"tides").unwrap(),
            "a new nonce each time"
        );
        assert!(open(&Key::new().unwrap(), &sealed).is_err());
        for at in [0, NONCE_LEN, sealed.len() - 1] {
            let mut changed = sealed.clone();
            changed[at] ^= 1;
            assert!(open(&key, &changed).is_err(), "byte {at}");
        }
        assert!(open(&key, b"short").is_err());
    }

    #[test]
    fn a_new_key_never_reads_as_a_flag() {
        for _ in 0..1000 {
            assert!(!Key::new().unwrap().text().starts_with('-'));
        }
    }

    #[test]
    fn a_key_has_one_spelling() {
        let text = Key([7; 32]).text();
        assert_eq!(text.len(), 43);
        assert!(Key::parse(&text).is_some());
        let last = text.chars().last().unwrap() as u8 + 1;
        let twin = format!("{}{}", &text[..42], last as char);
        for bad in [
            &*twin,
            &text[..42],
            "",
            &format!("{text}A"),
            &format!("{text}="),
        ] {
            assert!(Key::parse(bad).is_none(), "{bad}");
        }
    }

    /// The expected key is node:crypto's: hkdfSync('sha256', company, link, 'mesa-share-company-v1', 32).
    #[test]
    fn a_key_made_with_a_companys_is_standard_hkdf() {
        let made = Key([7; 32]).with(&[9; 32]).unwrap();
        assert_eq!(made.text(), "sIIvMWaz6gz4mFiiXVXX-KWrcDu0Puha-D0qMN1m8Xc");
    }

    #[test]
    fn unpacking_stops_at_its_limit() {
        let key = Key::new().unwrap();
        let sealed = seal(&key, &vec![0; UNPACKED_MAX + 1]).unwrap();
        assert!(sealed.len() < SEALED_MAX);
        assert!(open(&key, &sealed).unwrap_err().message.contains("20 MB"));
    }
}
