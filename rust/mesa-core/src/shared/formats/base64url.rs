//! base64url without padding, as phone/protocol/seal.ts `base64url` writes it and
//! `fromBase64url` reads it (and as Buffer's `base64url` reads text in its own alphabet).

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().fold(0u32, |n, b| (n << 8) | u32::from(*b)) << (8 * (3 - chunk.len()));
        for i in 0..=chunk.len() {
            out.push(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

/// The bytes of padded standard base64, written the one way there is.
pub fn from_standard(text: &str) -> Option<Vec<u8>> {
    let url = text
        .trim_end_matches('=')
        .replace('+', "-")
        .replace('/', "_");
    let bytes = decode(&url)?;
    (standard(&bytes) == text).then_some(bytes)
}

/// Buffer's `base64`: the standard alphabet, padded.
pub fn standard(bytes: &[u8]) -> String {
    let mut out: String = encode(bytes)
        .chars()
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            c => c,
        })
        .collect();
    while !out.len().is_multiple_of(4) {
        out.push('=');
    }
    out
}

/// `fromBase64url`: `None` when `text` is not base64url (a character outside its alphabet, or a
/// length one past a multiple of four); leftover bits are dropped, as atob drops them.
pub fn decode(text: &str) -> Option<Vec<u8>> {
    if text.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::new();
    let (mut bits, mut held) = (0u32, 0);
    for c in text.bytes() {
        let v = ALPHABET.iter().position(|a| *a == c)? as u32;
        bits = (bits << 6) | v;
        held += 6;
        if held >= 8 {
            held -= 8;
            out.push((bits >> held) as u8);
            bits &= (1 << held) - 1;
        }
    }
    Some(out)
}

/// `Buffer.from(text, 'base64')`: either alphabet, any other code unit (its low byte, as node
/// reads a two-byte string) skipped, decoding stopped at the first `=`; leftover bits dropped.
pub fn node_decode(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let (mut bits, mut held) = (0u32, 0);
    for unit in text.encode_utf16() {
        let c = (unit & 0xff) as u8;
        let v = match c {
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ => match ALPHABET[..62].iter().position(|a| *a == c) {
                Some(v) => v as u32,
                None => continue,
            },
        };
        bits = (bits << 6) | v;
        held += 6;
        if held >= 8 {
            held -= 8;
            out.push((bits >> held) as u8);
            bits &= (1 << held) - 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        for text in ["", "f", "fo", "foo", "foob", "fooba", "foobar"] {
            assert_eq!(decode(&encode(text.as_bytes())).unwrap(), text.as_bytes());
        }
        assert_eq!(encode(&[0xfb, 0xff]), "-_8");
        assert_eq!(decode("Zm9vYg"), Some(b"foob".to_vec()));
        assert_eq!(decode("Zm9vY"), None);
        assert_eq!(decode("Zm+v"), None);
    }

    /// Each case's bytes as node 24's Buffer.from(case, 'base64') gave them (hex).
    #[test]
    fn reads_as_buffer_does() {
        for (text, hex) in [
            ("", ""),
            ("/9j/4A==", "ffd8ffe0"),
            ("_9j_4A", "ffd8ffe0"),
            ("Zm9v\nYmFy", "666f6f626172"),
            ("Zm9vYg=YmFy", "666f6f62"),
            ("Z", ""),
            ("Zm$9v!", "666f6f"),
            ("Zm9v\u{141}A", "666f6f00"),
            ("Zm9v\u{1F600}YQ", "666f6f"),
            ("QUJD+", "414243"),
        ] {
            let got: String = node_decode(text)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            assert_eq!(got, hex, "{text:?}");
        }
    }
}
