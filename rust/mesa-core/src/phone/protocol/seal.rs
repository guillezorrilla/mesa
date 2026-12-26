//! packages/core/src/phone/protocol/seal.ts, envelope.ts and notice.ts, the Mac's half: X25519 to
//! make a key pair and agree a key, HKDF-SHA256 for one key per direction, ChaCha20-Poly1305 to
//! seal a notice and open a box, and `openMessage` as far as a phone's `hello` needs it. Written
//! here over sha2 alone, held to vectors.json.

use serde_json::Value;
use sha2::{Digest, Sha256};

const VERSION: &str = "mesa-phone/v1";
const NONCE: usize = 12;
const NOT_32: &str = "a key is not 32 bytes";
const LOW_ORDER: &str = "invalid private or public key received";

// --- X25519 (RFC 7748), field elements as five 51-bit limbs ---

type Fe = [u64; 5];
const MASK: u64 = (1 << 51) - 1;

fn load(b: &[u8], at: usize) -> u64 {
    let mut word = [0u8; 8];
    word.copy_from_slice(&b[at..at + 8]);
    u64::from_le_bytes(word)
}

fn fe_from(bytes: &[u8; 32]) -> Fe {
    let mut b = [0u8; 40];
    b[..32].copy_from_slice(bytes);
    b[31] &= 127;
    [
        load(&b, 0) & MASK,
        (load(&b, 6) >> 3) & MASK,
        (load(&b, 12) >> 6) & MASK,
        (load(&b, 19) >> 1) & MASK,
        (load(&b, 24) >> 12) & MASK,
    ]
}

fn carry(mut h: Fe) -> Fe {
    for i in 0..4 {
        h[i + 1] += h[i] >> 51;
        h[i] &= MASK;
    }
    h[0] += 19 * (h[4] >> 51);
    h[4] &= MASK;
    h[1] += h[0] >> 51;
    h[0] &= MASK;
    h
}

fn add(a: Fe, b: Fe) -> Fe {
    carry([
        a[0] + b[0],
        a[1] + b[1],
        a[2] + b[2],
        a[3] + b[3],
        a[4] + b[4],
    ])
}

/// `a - b` as `a + 2p - b`, both carried.
fn sub(a: Fe, b: Fe) -> Fe {
    let two_p = [
        0xF_FFFF_FFFF_FFDA,
        0xF_FFFF_FFFF_FFFE,
        0xF_FFFF_FFFF_FFFE,
        0xF_FFFF_FFFF_FFFE,
        0xF_FFFF_FFFF_FFFE,
    ];
    carry([
        a[0] + two_p[0] - b[0],
        a[1] + two_p[1] - b[1],
        a[2] + two_p[2] - b[2],
        a[3] + two_p[3] - b[3],
        a[4] + two_p[4] - b[4],
    ])
}

fn mul(a: Fe, b: Fe) -> Fe {
    let m = |x: u64, y: u64| u128::from(x) * u128::from(y);
    let [a0, a1, a2, a3, a4] = a;
    let [b0, b1, b2, b3, b4] = b;
    let (b1, b2, b3, b4, c1, c2, c3, c4) = (b1, b2, b3, b4, b1 * 19, b2 * 19, b3 * 19, b4 * 19);
    let r = [
        m(a0, b0) + m(a1, c4) + m(a2, c3) + m(a3, c2) + m(a4, c1),
        m(a0, b1) + m(a1, b0) + m(a2, c4) + m(a3, c3) + m(a4, c2),
        m(a0, b2) + m(a1, b1) + m(a2, b0) + m(a3, c4) + m(a4, c3),
        m(a0, b3) + m(a1, b2) + m(a2, b1) + m(a3, b0) + m(a4, c4),
        m(a0, b4) + m(a1, b3) + m(a2, b2) + m(a3, b1) + m(a4, b0),
    ];
    let mut out = [0u64; 5];
    let mut c: u128 = 0;
    for i in 0..5 {
        let v = r[i] + c;
        out[i] = (v as u64) & MASK;
        c = v >> 51;
    }
    out[0] += (c as u64) * 19;
    carry(out)
}

/// `z^(p-2)`: the inverse, by the bits of `2^255 - 21`.
fn invert(z: Fe) -> Fe {
    let mut result: Fe = [1, 0, 0, 0, 0];
    for bit in (0..255).rev() {
        result = mul(result, result);
        // p - 2 has every bit set below 255 but bits 2 and 4.
        if bit != 2 && bit != 4 {
            result = mul(result, z);
        }
    }
    result
}

fn fe_bytes(h: Fe) -> [u8; 32] {
    let mut h = carry(carry(h));
    let mut q = (h[0] + 19) >> 51;
    for limb in &h[1..] {
        q = (limb + q) >> 51;
    }
    h[0] += 19 * q;
    for i in 0..4 {
        h[i + 1] += h[i] >> 51;
        h[i] &= MASK;
    }
    h[4] &= MASK;
    let mut out = [0u8; 32];
    let mut acc: u128 = 0;
    let mut bits = 0;
    let mut at = 0;
    for limb in h {
        acc |= u128::from(limb) << bits;
        bits += 51;
        while bits >= 8 && at < 32 {
            out[at] = acc as u8;
            acc >>= 8;
            bits -= 8;
            at += 1;
        }
    }
    if at < 32 {
        out[at] = acc as u8;
    }
    out
}

fn ladder(scalar: &[u8; 32], u: Fe) -> Fe {
    let mut k = *scalar;
    k[0] &= 248;
    k[31] &= 127;
    k[31] |= 64;
    let (x1, mut x2, mut z2, mut x3, mut z3) = (u, [1, 0, 0, 0, 0], [0; 5], u, [1, 0, 0, 0, 0]);
    let mut swap = 0;
    for t in (0..255).rev() {
        let bit = (k[t / 8] >> (t % 8)) & 1;
        if swap ^ bit == 1 {
            std::mem::swap(&mut x2, &mut x3);
            std::mem::swap(&mut z2, &mut z3);
        }
        swap = bit;
        let a = add(x2, z2);
        let aa = mul(a, a);
        let b = sub(x2, z2);
        let bb = mul(b, b);
        let e = sub(aa, bb);
        let c = add(x3, z3);
        let d = sub(x3, z3);
        let da = mul(d, a);
        let cb = mul(c, b);
        let sum = add(da, cb);
        x3 = mul(sum, sum);
        let diff = sub(da, cb);
        z3 = mul(x1, mul(diff, diff));
        x2 = mul(aa, bb);
        z2 = mul(e, add(aa, mul([121_665, 0, 0, 0, 0], e)));
    }
    if swap == 1 {
        std::mem::swap(&mut x2, &mut x3);
        std::mem::swap(&mut z2, &mut z3);
    }
    mul(x2, invert(z2))
}

/// The u coordinates noble refuses before its ladder (0, 1, p - 1, the two of order 8), as bytes.
const LOW_ORDER_U: [&str; 5] = [
    "0000000000000000000000000000000000000000000000000000000000000000",
    "0100000000000000000000000000000000000000000000000000000000000000",
    "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    "e0eb7a7c3b41b8ae1656e3faf19fc46ada098deb9c32b1fd866205165f49b800",
    "5f9c95bca3508c24b1d0b1559c83ef5b04445cc4581c8e86d8224eddd09f1157",
];

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// noble's `x25519.getSharedSecret` (scalarMult).
fn shared(secret: &[u8; 32], peer: &[u8; 32]) -> Result<[u8; 32], String> {
    let u = fe_from(peer);
    if LOW_ORDER_U.contains(&hex(&fe_bytes(u)).as_str()) {
        return Err(LOW_ORDER.into());
    }
    let out = fe_bytes(ladder(secret, u));
    if out == [0; 32] {
        return Err(LOW_ORDER.into());
    }
    Ok(out)
}

// --- HKDF-SHA256 ---

fn hmac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner = Sha256::new();
    inner.update(block.map(|b| b ^ 0x36));
    for p in parts {
        inner.update(p);
    }
    let mut outer = Sha256::new();
    outer.update(block.map(|b| b ^ 0x5c));
    outer.update(inner.finalize());
    outer.finalize().into()
}

/// `hkdf(sha256, ikm, salt, info, 32)`: one block of expand.
fn hkdf32(ikm: &[u8], salt: &[u8], info: &[u8]) -> [u8; 32] {
    let prk = hmac(salt, &[ikm]);
    hmac(&prk, &[info, &[1]])
}

// --- ChaCha20-Poly1305 (RFC 8439), opening only ---

fn chacha_block(key: &[u8; 32], counter: u32, nonce: &[u8]) -> [u8; 64] {
    let word = |b: &[u8], i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let mut s = [0u32; 16];
    s[..4].copy_from_slice(&[0x6170_7865, 0x3320_646e, 0x7962_2d32, 0x6b20_6574]);
    for i in 0..8 {
        s[4 + i] = word(key, i * 4);
    }
    s[12] = counter;
    for i in 0..3 {
        s[13 + i] = word(nonce, i * 4);
    }
    let mut x = s;
    let quarter = |x: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize| {
        x[a] = x[a].wrapping_add(x[b]);
        x[d] = (x[d] ^ x[a]).rotate_left(16);
        x[c] = x[c].wrapping_add(x[d]);
        x[b] = (x[b] ^ x[c]).rotate_left(12);
        x[a] = x[a].wrapping_add(x[b]);
        x[d] = (x[d] ^ x[a]).rotate_left(8);
        x[c] = x[c].wrapping_add(x[d]);
        x[b] = (x[b] ^ x[c]).rotate_left(7);
    };
    for _ in 0..10 {
        quarter(&mut x, 0, 4, 8, 12);
        quarter(&mut x, 1, 5, 9, 13);
        quarter(&mut x, 2, 6, 10, 14);
        quarter(&mut x, 3, 7, 11, 15);
        quarter(&mut x, 0, 5, 10, 15);
        quarter(&mut x, 1, 6, 11, 12);
        quarter(&mut x, 2, 7, 8, 13);
        quarter(&mut x, 3, 4, 9, 14);
    }
    let mut out = [0u8; 64];
    for i in 0..16 {
        out[i * 4..i * 4 + 4].copy_from_slice(&x[i].wrapping_add(s[i]).to_le_bytes());
    }
    out
}

/// Poly1305 over `data`, whose length is a multiple of 16 (the AEAD's padded input).
fn poly1305(key: &[u8; 32], data: &[u8]) -> [u8; 16] {
    let le =
        |b: &[u8], i: usize| u64::from(u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]));
    let m26 = 0x3ff_ffff;
    let r = [
        le(key, 0) & 0x3ff_ffff,
        (le(key, 3) >> 2) & 0x3ff_ff03,
        (le(key, 6) >> 4) & 0x3ff_c0ff,
        (le(key, 9) >> 6) & 0x3f0_3fff,
        (le(key, 12) >> 8) & 0x00f_ffff,
    ];
    let s = [0, r[1] * 5, r[2] * 5, r[3] * 5, r[4] * 5];
    let mut h = [0u64; 5];
    for m in data.chunks(16) {
        h[0] += le(m, 0) & m26;
        h[1] += (le(m, 3) >> 2) & m26;
        h[2] += (le(m, 6) >> 4) & m26;
        h[3] += (le(m, 9) >> 6) & m26;
        h[4] += (le(m, 12) >> 8) | (1 << 24);
        let d = [
            h[0] * r[0] + h[1] * s[4] + h[2] * s[3] + h[3] * s[2] + h[4] * s[1],
            h[0] * r[1] + h[1] * r[0] + h[2] * s[4] + h[3] * s[3] + h[4] * s[2],
            h[0] * r[2] + h[1] * r[1] + h[2] * r[0] + h[3] * s[4] + h[4] * s[3],
            h[0] * r[3] + h[1] * r[2] + h[2] * r[1] + h[3] * r[0] + h[4] * s[4],
            h[0] * r[4] + h[1] * r[3] + h[2] * r[2] + h[3] * r[1] + h[4] * r[0],
        ];
        let mut c = 0;
        for i in 0..5 {
            let v = d[i] + c;
            h[i] = v & m26;
            c = v >> 26;
        }
        h[0] += c * 5;
        h[1] += h[0] >> 26;
        h[0] &= m26;
    }
    let mut c = 0;
    for limb in h.iter_mut().skip(1) {
        *limb += c;
        c = *limb >> 26;
        *limb &= m26;
    }
    h[0] += c * 5;
    h[1] += h[0] >> 26;
    h[0] &= m26;
    let mut g = [0u64; 5];
    let mut c = 5;
    for i in 0..5 {
        let v = h[i] + c;
        g[i] = v & m26;
        c = v >> 26;
    }
    // c is 1 when h + 5 reached 2^130, that is h >= p: then h - p is g.
    if c == 1 {
        h = g;
    }
    let packed = [
        (h[0] | (h[1] << 26)) & 0xffff_ffff,
        ((h[1] >> 6) | (h[2] << 20)) & 0xffff_ffff,
        ((h[2] >> 12) | (h[3] << 14)) & 0xffff_ffff,
        ((h[3] >> 18) | (h[4] << 8)) & 0xffff_ffff,
    ];
    let mut out = [0u8; 16];
    let mut f = 0u64;
    for i in 0..4 {
        f = packed[i] + le(key, 16 + i * 4) + (f >> 32);
        out[i * 4..i * 4 + 4].copy_from_slice(&(f as u32).to_le_bytes());
    }
    out
}

/// The AEAD's tag over `aad` and the ciphertext `text`.
fn tag_of(key: &[u8; 32], nonce: &[u8], aad: &[u8], text: &[u8]) -> [u8; 16] {
    let first = chacha_block(key, 0, nonce);
    let mut otk = [0u8; 32];
    otk.copy_from_slice(&first[..32]);
    let pad = |v: &mut Vec<u8>| v.resize(v.len().div_ceil(16) * 16, 0);
    let mut mac = aad.to_vec();
    pad(&mut mac);
    mac.extend_from_slice(text);
    pad(&mut mac);
    mac.extend_from_slice(&(aad.len() as u64).to_le_bytes());
    mac.extend_from_slice(&(text.len() as u64).to_le_bytes());
    poly1305(&otk, &mac)
}

/// ChaCha20 from block 1: encrypts and decrypts alike.
fn stream(key: &[u8; 32], nonce: &[u8], text: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len());
    for (i, chunk) in text.chunks(64).enumerate() {
        let block = chacha_block(key, u32::try_from(i + 1).ok()?, nonce);
        out.extend(chunk.iter().zip(block).map(|(b, k)| b ^ k));
    }
    Some(out)
}

/// `chacha20poly1305(key, nonce, aad).decrypt(sealed)`; `None` when the tag does not hold.
fn aead_open(key: &[u8; 32], nonce: &[u8], aad: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    let (text, tag) = sealed.split_at(sealed.len().checked_sub(16)?);
    if tag_of(key, nonce, aad, text) != tag {
        return None;
    }
    stream(key, nonce, text)
}

/// `randomBytes(32)`.
fn random32() -> Option<[u8; 32]> {
    let mut bytes = [0u8; 32];
    std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom").ok()?, &mut bytes).ok()?;
    Some(bytes)
}

/// `newKeyPair`: (private, public), both base64url; the public key is the ladder over u = 9.
pub fn new_key_pair() -> Option<(String, String)> {
    let secret = random32()?;
    let mut nine = [0u8; 32];
    nine[0] = 9;
    let public = fe_bytes(ladder(&secret, fe_from(&nine)));
    Some((
        crate::shared::formats::base64url::encode(&secret),
        crate::shared::formats::base64url::encode(&public),
    ))
}

/// `newSecret`: 32 random bytes, base64url.
pub fn new_secret() -> Option<String> {
    Some(crate::shared::formats::base64url::encode(&random32()?))
}

/// `hashOf`: SHA-256 of the text, base64url.
pub fn hash_of(text: &str) -> String {
    crate::shared::formats::base64url::encode(&Sha256::digest(text.as_bytes()))
}

/// `seal` with `nonce`: base64url of the nonce, the ciphertext and its tag.
fn seal_with(key: &[u8; 32], pairing_id: &str, text: &str, nonce: &[u8; NONCE]) -> Option<String> {
    let aad = format!("{VERSION} {pairing_id}");
    let sealed = stream(key, nonce, text.as_bytes())?;
    let tag = tag_of(key, nonce, aad.as_bytes(), &sealed);
    let mut out = nonce.to_vec();
    out.extend(sealed);
    out.extend(tag);
    Some(crate::shared::formats::base64url::encode(&out))
}

/// notice.ts `clip`: control characters as spaces, at most `max` code points.
fn clip(text: &str, max: usize) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(max)
        .collect()
}

/// notice.ts `sealNotice` with a random nonce: title, body and session clipped.
pub fn seal_notice(
    seal_key: &[u8; 32],
    pairing_id: &str,
    title: &str,
    body: &str,
    session: Option<&str>,
) -> Option<String> {
    let mut notice = serde_json::json!({
        "v": 1,
        "kind": "notice",
        "title": clip(title, 120),
        "body": clip(body, 400),
    });
    if let Some(session) = session.filter(|s| !s.is_empty()) {
        notice["session"] = Value::from(clip(session, 64));
    }
    let nonce: [u8; NONCE] = random32()?[..NONCE].try_into().ok()?;
    seal_with(
        seal_key,
        pairing_id,
        &crate::shared::formats::js_json::compact(&notice),
        &nonce,
    )
}

// --- seal.ts and envelope.ts ---

/// `sideKeys` for the Mac: (seal, open), or the error it throws.
pub fn mac_keys(
    private_key: &str,
    phone_key: &str,
    pairing_id: &str,
) -> Result<([u8; 32], [u8; 32]), String> {
    let key = |text: &str| -> Option<[u8; 32]> {
        crate::shared::formats::base64url::decode(text)?
            .try_into()
            .ok()
    };
    let (Some(secret), Some(peer)) = (key(private_key), key(phone_key)) else {
        return Err(NOT_32.into());
    };
    let shared = shared(&secret, &peer)?;
    let direction = |d: &str| {
        hkdf32(
            &shared,
            pairing_id.as_bytes(),
            format!("{VERSION} {d}").as_bytes(),
        )
    };
    Ok((direction("mac-to-phone"), direction("phone-to-mac")))
}

/// `seal` with a random nonce.
pub fn seal(key: &[u8; 32], pairing_id: &str, text: &str) -> Option<String> {
    let nonce: [u8; NONCE] = random32()?[..NONCE].try_into().ok()?;
    seal_with(key, pairing_id, text, &nonce)
}

/// `open`: the box's text, or `None` when it is not one sealed with `key` for this pairing.
pub fn open(key: &[u8; 32], pairing_id: &str, sealed: &str) -> Option<String> {
    let bytes = crate::shared::formats::base64url::decode(sealed)?;
    if bytes.len() < NONCE + 16 {
        return None;
    }
    let aad = format!("{VERSION} {pairing_id}");
    let text = aead_open(key, &bytes[..NONCE], aad.as_bytes(), &bytes[NONCE..])?;
    // TextDecoder: invalid sequences replaced, a leading BOM dropped.
    let text = String::from_utf8_lossy(&text);
    Some(text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned())
}

/// `openMessage(keys, box, 0)` when it opens to a `hello`: its seq and secret. `Some(None)` for
/// any other box (unreadable, or another kind); `None` where JSON.parse and serde_json part.
pub fn hello(
    open_key: &[u8; 32],
    pairing_id: &str,
    sealed: &str,
) -> Option<Option<(Value, String)>> {
    let Some(text) = open(open_key, pairing_id, sealed) else {
        return Some(None);
    };
    let Some(raw) = crate::shared::formats::js_json::parse(&text)? else {
        return Some(None);
    };
    let seq = raw.get("seq").and_then(Value::as_f64);
    let head = raw.get("v").and_then(Value::as_f64) == Some(1.0)
        && seq.is_some_and(|s| s > 0.0 && s.fract() == 0.0 && s <= 9_007_199_254_740_991.0)
        && raw.get("at").is_some_and(Value::is_string);
    let secret = raw.get("secret").and_then(Value::as_str);
    match (head, raw.get("kind").and_then(Value::as_str), secret) {
        (true, Some("hello"), Some(secret)) => Some(Some((raw["seq"].clone(), secret.to_owned()))),
        _ => Some(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VECTORS: &str =
        include_str!("../../../../../packages/core/src/phone/protocol/vectors.json");

    #[test]
    fn the_vectors_hold() {
        let v: Value = serde_json::from_str(VECTORS).unwrap();
        let s = |k: &str| v[k].as_str().unwrap();
        let b64 = |b: &[u8]| crate::shared::formats::base64url::encode(b);
        let id = s("pairingId");
        let (seal, open_key) = mac_keys(s("macPrivateKey"), s("phonePublicKey"), id).unwrap();
        assert_eq!(b64(&seal), s("macToPhoneKey"));
        assert_eq!(b64(&open_key), s("phoneToMacKey"));
        // The phone's side agrees the same secret, so the same two keys.
        assert_eq!(
            mac_keys(s("phonePrivateKey"), s("macPublicKey"), id),
            Ok((seal, open_key))
        );
        let mut nine = [0u8; 32];
        nine[0] = 9;
        let private: [u8; 32] = crate::shared::formats::base64url::decode(s("macPrivateKey"))
            .unwrap()
            .try_into()
            .unwrap();
        assert_eq!(b64(&shared(&private, &nine).unwrap()), s("macPublicKey"));
        assert_eq!(
            open(&seal, id, s("macToPhoneBox")).as_deref(),
            Some(s("plaintext"))
        );
        assert_eq!(
            open(&seal, id, s("macToPhoneNotice")).as_deref(),
            Some(s("noticePlaintext"))
        );
        assert_eq!(open(&seal, "other", s("macToPhoneBox")), None);
        assert_eq!(open(&open_key, id, s("macToPhoneBox")), None);
        assert_eq!(hello(&seal, id, s("macToPhoneBox")), Some(None));
        let nonce: [u8; NONCE] = crate::shared::formats::base64url::decode(s("nonce"))
            .unwrap()
            .try_into()
            .unwrap();
        assert_eq!(
            seal_with(&seal, id, s("noticePlaintext"), &nonce).as_deref(),
            Some(s("macToPhoneNotice"))
        );
        assert_eq!(clip("a\u{7}b\u{85}c", 4), "a b ");
        assert_eq!(
            mac_keys("AAAA", s("phonePublicKey"), id),
            Err(NOT_32.into())
        );
        let one = crate::shared::formats::base64url::encode(&{
            let mut b = [0u8; 32];
            b[0] = 1;
            b
        });
        assert_eq!(
            mac_keys(s("macPrivateKey"), &one, id),
            Err(LOW_ORDER.into())
        );
    }
}
