//! A key made in memory in place of one behind Touch ID or a security key, and SSH signatures by it as
//! ssh-keygen writes them (PROTOCOL.sshsig, PROTOCOL.u2f). Core's own signature tests use it too.

use ring::digest::{SHA256, SHA512, digest};
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};

const ECDSA: &str = "sk-ecdsa-sha2-nistp256@openssh.com";

pub struct Touch {
    /// The private key, for another process that signs with it.
    #[allow(dead_code)]
    pub kept: Vec<u8>,
    pair: EcdsaKeyPair,
    blob: Vec<u8>,
}

fn string(bytes: &[u8]) -> Vec<u8> {
    [&(bytes.len() as u32).to_be_bytes(), bytes].concat()
}

fn mpint(n: &[u8]) -> Vec<u8> {
    let n = &n[n.iter().take_while(|b| **b == 0).count()..];
    string(&[if n[0] > 127 { &[0][..] } else { &[] }, n].concat())
}

/// Padded standard base64.
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = (0..3).fold(0, |n, i| (n << 8) | u32::from(*chunk.get(i).unwrap_or(&0)));
        for i in 0..4 {
            let digit = ALPHABET[((n >> (18 - 6 * i)) & 63) as usize] as char;
            out.push(if i <= chunk.len() { digit } else { '=' });
        }
    }
    out
}

impl Touch {
    pub fn new() -> Touch {
        let algorithm = &ECDSA_P256_SHA256_FIXED_SIGNING;
        let made = EcdsaKeyPair::generate_pkcs8(algorithm, &SystemRandom::new()).unwrap();
        Touch::of(made.as_ref().to_vec())
    }

    /// The one whose private key is `kept`.
    pub fn of(kept: Vec<u8>) -> Touch {
        let (random, algorithm) = (SystemRandom::new(), &ECDSA_P256_SHA256_FIXED_SIGNING);
        let pair = EcdsaKeyPair::from_pkcs8(algorithm, &kept, &random).unwrap();
        let blob = [
            string(ECDSA.as_bytes()),
            string(b"nistp256"),
            string(pair.public_key().as_ref()),
            string(b"ssh:"),
        ]
        .concat();
        Touch { kept, pair, blob }
    }

    /// The public key, `<type> <base64>`.
    pub fn text(&self) -> String {
        format!("{ECDSA} {}", base64(&self.blob))
    }

    /// A signature of `message`; `flags` is 1 when a person touched.
    pub fn sign(&self, message: &[u8], namespace: &str, flags: u8) -> String {
        let head = [string(namespace.as_bytes()), string(b""), string(b"sha512")].concat();
        let hashed = digest(&SHA512, message);
        let signed = [&b"SSHSIG"[..], &head, &string(hashed.as_ref())].concat();
        let told = [
            digest(&SHA256, b"ssh:").as_ref(),
            &[flags, 0, 0, 0, 7],
            digest(&SHA256, &signed).as_ref(),
        ]
        .concat();
        let raw = self.pair.sign(&SystemRandom::new(), &told).unwrap();
        let (r, s) = raw.as_ref().split_at(32);
        let signature = [
            string(ECDSA.as_bytes()),
            string(&[mpint(r), mpint(s)].concat()),
            vec![flags, 0, 0, 0, 7],
        ]
        .concat();
        let blob = [
            &b"SSHSIG"[..],
            &1u32.to_be_bytes(),
            &string(&self.blob),
            &head,
            &string(&signature),
        ]
        .concat();
        let text = base64(&blob);
        let lines: Vec<&str> = text
            .as_bytes()
            .chunks(70)
            .map(|l| std::str::from_utf8(l).unwrap())
            .collect();
        format!(
            "-----BEGIN SSH SIGNATURE-----\n{}\n-----END SSH SIGNATURE-----\n",
            lines.join("\n")
        )
    }
}
