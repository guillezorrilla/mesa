//! SSH signatures as `git` and `ssh-keygen -Y` write them (PROTOCOL.sshsig), read by Mesa itself: only
//! keys that need a touch count (`sk-` keys, PROTOCOL.u2f), and only a signature that says one was
//! given. Anything else, and anything that does not read to its last byte, is no signature.

use ring::digest::{SHA256, SHA512, digest};
use ring::signature::{ECDSA_P256_SHA256_FIXED, ED25519, UnparsedPublicKey};

const ECDSA: &str = "sk-ecdsa-sha2-nistp256@openssh.com";
const ED: &str = "sk-ssh-ed25519@openssh.com";
const BEGIN: &str = "-----BEGIN SSH SIGNATURE-----\n";
const END: &str = "-----END SSH SIGNATURE-----";
/// The authenticator's flag that a person was there (PROTOCOL.u2f, SSH_SK_USER_PRESENCE_REQD).
const TOUCHED: u8 = 1;

/// A public key that signs with a touch: its line's `<type> <base64>`, and the bytes a signature names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub text: String,
    blob: Vec<u8>,
}

impl Key {
    /// A short code two people can compare, `7Q2M-K9TX-4HWB`: 60 bits, so nobody finds another key
    /// with the same one.
    pub fn code(&self) -> String {
        const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
        let hash = digest(&SHA256, &self.blob);
        let letter = |b: &u8| LETTERS[usize::from(b % 32)] as char;
        let code: Vec<char> = hash.as_ref()[..12].iter().map(letter).collect();
        let four = |part: &[char]| part.iter().collect::<String>();
        code.chunks(4).map(four).collect::<Vec<_>>().join("-")
    }
}

/// SSH's wire format, read from the front.
struct Wire<'a>(&'a [u8]);

impl<'a> Wire<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    fn number(&mut self) -> Option<u32> {
        Some(u32::from_be_bytes(self.take(4)?.try_into().ok()?))
    }

    fn string(&mut self) -> Option<&'a [u8]> {
        let n = self.number()?;
        self.take(n as usize)
    }

    fn text(&mut self) -> Option<&'a str> {
        std::str::from_utf8(self.string()?).ok()
    }

    fn done(&self) -> Option<()> {
        self.0.is_empty().then_some(())
    }
}

/// Padded standard base64, as OpenSSH writes it.
pub(crate) fn base64(text: &str) -> Option<Vec<u8>> {
    let url = text
        .trim_end_matches('=')
        .replace('+', "-")
        .replace('/', "_");
    let bytes = crate::shared::formats::base64url::decode(&url)?;
    // Only the one way to write them counts.
    (crate::shared::formats::base64url::standard(&bytes) == text).then_some(bytes)
}

/// The key's type, its point or bytes, and its application.
fn parts(blob: &[u8]) -> Option<(&str, &[u8], &[u8])> {
    let mut wire = Wire(blob);
    let kind = wire.text()?;
    let key = match kind {
        ECDSA if wire.text()? == "nistp256" => wire.string()?,
        ED => wire.string()?,
        _ => return None,
    };
    let application = wire.string()?;
    wire.done()?;
    Some((kind, key, application))
}

/// The key of `<type> <base64>`; `None` for one that needs no touch or does not read.
pub fn key(kind: &str, encoded: &str) -> Option<Key> {
    let blob = base64(encoded)?;
    (parts(&blob)?.0 == kind).then(|| Key {
        text: format!("{kind} {encoded}"),
        blob,
    })
}

/// A signature kept in one line, as `signer` reads it.
pub fn armored(line: &str) -> String {
    format!("{BEGIN}{line}\n{END}\n")
}

/// The one of `keys` that signed `message` for `namespace` with a touch, by its place.
pub fn signer(armored: &str, message: &[u8], namespace: &str, keys: &[Key]) -> Option<usize> {
    let body = armored.strip_prefix(BEGIN)?;
    let body = body.strip_suffix('\n').unwrap_or(body).strip_suffix(END)?;
    let blob = base64(&body.replace('\n', ""))?;
    let mut wire = Wire(&blob);
    (wire.take(6)? == b"SSHSIG" && wire.number()? == 1).then_some(())?;
    let public = wire.string()?;
    let named = wire.string()?;
    let reserved = wire.string()?;
    let hash = wire.string()?;
    let signature = wire.string()?;
    wire.done()?;
    let at = keys.iter().position(|k| k.blob == public)?;
    (named == namespace.as_bytes()).then_some(())?;
    let hashed = match hash {
        b"sha256" => digest(&SHA256, message),
        b"sha512" => digest(&SHA512, message),
        _ => return None,
    };
    let mut signed = b"SSHSIG".to_vec();
    for part in [named, reserved, hash, hashed.as_ref()] {
        signed.extend((part.len() as u32).to_be_bytes());
        signed.extend(part);
    }
    let (kind, point, application) = parts(public)?;
    let mut wire = Wire(signature);
    (wire.text()? == kind).then_some(())?;
    let raw = wire.string()?;
    let flags = wire.take(1)?[0];
    let counter = wire.take(4)?;
    wire.done()?;
    (flags & TOUCHED != 0).then_some(())?;
    let told = [
        digest(&SHA256, application).as_ref(),
        &[flags],
        counter,
        digest(&SHA256, &signed).as_ref(),
    ]
    .concat();
    let good = if kind == ED {
        UnparsedPublicKey::new(&ED25519, point).verify(&told, raw)
    } else {
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point).verify(&told, &fixed(raw)?)
    };
    good.is_ok().then_some(at)
}

/// An ECDSA signature's two numbers (each an mpint) as 32 bytes each.
fn fixed(raw: &[u8]) -> Option<Vec<u8>> {
    let mut wire = Wire(raw);
    let mut out = Vec::new();
    for _ in 0..2 {
        let n = wire.string()?;
        let n = n.strip_prefix(&[0]).unwrap_or(n);
        out.extend(std::iter::repeat_n(0, 32usize.checked_sub(n.len())?));
        out.extend(n);
    }
    wire.done()?;
    Some(out)
}

#[cfg(test)]
#[path = "../../../../mesa-cli/tests/common/touch.rs"]
pub(crate) mod touch;

#[cfg(test)]
mod tests {
    use super::touch::{Touch, base64 as encoded};
    use super::*;

    fn public(touch: &Touch) -> Key {
        let text = touch.text();
        let (kind, encoded) = text.split_once(' ').unwrap();
        key(kind, encoded).unwrap()
    }

    #[test]
    fn only_a_touch_of_a_known_key_on_this_text_counts() {
        let (ada, eve) = (Touch::new(), Touch::new());
        let keys = [public(&Touch::new()), public(&ada)];
        let told = |signature: &str, text: &[u8]| signer(signature, text, "git", &keys);
        let good = ada.sign(b"tide", "git", 1);
        assert_eq!(told(&good, b"tide"), Some(1));
        assert_eq!(told(&good, b"tides"), None);
        assert_eq!(signer(&good, b"tide", "file", &keys), None);
        assert_eq!(told(&ada.sign(b"tide", "file", 1), b"tide"), None);
        assert_eq!(told(&ada.sign(b"tide", "git", 0), b"tide"), None);
        assert_eq!(told(&eve.sign(b"tide", "git", 1), b"tide"), None);
        assert_eq!(told(&format!("{good}x"), b"tide"), None);
        assert_eq!(told("", b"tide"), None);
    }

    #[test]
    fn a_key_that_needs_no_touch_is_no_key() {
        let blob = [
            &11u32.to_be_bytes()[..],
            b"ssh-ed25519",
            &32u32.to_be_bytes(),
            &[7; 32],
        ];
        let plain = encoded(&blob.concat());
        assert_eq!(key("ssh-ed25519", &plain), None);
        assert_eq!(key(ED, &plain), None);
        assert_eq!(key(ECDSA, "not base64"), None);
    }
}
