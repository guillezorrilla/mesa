//! AWS Signature Version 4 in a URL's query, which every S3-compatible store reads: one request of an
//! object, signed for a while. The body is not signed, so an upload and a browser's read sign alike.

use ring::hmac;
use sha2::{Digest, Sha256};

/// A bucket's access key. No `Debug`: it is never printed.
pub(super) struct Keys {
    pub access: String,
    pub secret: String,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hmac(key: &[u8], text: &str) -> hmac::Tag {
    hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, key), text.as_bytes())
}

/// The key that signs for `day`, a region and a service.
fn signing_key(secret: &str, [day, region, service]: [&str; 3]) -> hmac::Tag {
    let first = hmac(format!("AWS4{secret}").as_bytes(), day);
    [region, service, "aws4_request"]
        .iter()
        .fold(first, |key, part| hmac(key.as_ref(), part))
}

/// `https://<host><path>` signed for `method` from `at` (`20130524T000000Z`) for `seconds`. `path`
/// holds no character a URL would encode, but may end in a query of sorted names in small letters.
pub(super) fn signed(
    method: &str,
    (host, path): (&str, &str),
    region: &str,
    keys: &Keys,
    (at, seconds): (&str, u64),
) -> String {
    let day = at.split('T').next().unwrap_or_default();
    let scope = format!("{day}/{region}/s3/aws4_request");
    let who = crate::shared::http::encode_uri_component(&format!("{}/{scope}", keys.access));
    let (path, more) = path.split_once('?').unwrap_or((path, ""));
    let more = if more.is_empty() {
        String::new()
    } else {
        format!("&{more}")
    };
    let query = format!(
        "X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential={who}&X-Amz-Date={at}&X-Amz-Expires={seconds}&X-Amz-SignedHeaders=host{more}"
    );
    let request = format!("{method}\n{path}\n{query}\nhost:{host}\n\nhost\nUNSIGNED-PAYLOAD");
    let request = hex(&Sha256::digest(request.as_bytes()));
    let text = format!("AWS4-HMAC-SHA256\n{at}\n{scope}\n{request}");
    let key = signing_key(&keys.secret, [day, region, "s3"]);
    let signature = hex(hmac(key.as_ref(), &text).as_ref());
    format!("https://{host}{path}?{query}&X-Amz-Signature={signature}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Authenticating Requests: Using Query Parameters", Amazon S3 API Reference.
    #[test]
    fn a_url_is_signed_as_amazon_publishes_it() {
        let keys = Keys {
            access: "AKIAIOSFODNN7EXAMPLE".to_owned(),
            secret: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".to_owned(),
        };
        let at = ("examplebucket.s3.amazonaws.com", "/test.txt");
        let when = ("20130524T000000Z", 86400);
        assert_eq!(
            signed("GET", at, "us-east-1", &keys, when),
            "https://examplebucket.s3.amazonaws.com/test.txt?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=AKIAIOSFODNN7EXAMPLE%2F20130524%2Fus-east-1%2Fs3%2Faws4_request&X-Amz-Date=20130524T000000Z&X-Amz-Expires=86400&X-Amz-SignedHeaders=host&X-Amz-Signature=aeeed9bbccd4d02ee5c0109b86d86835f995330da4c265957d157751f604d404"
        );
    }

    /// "Deriving the signing key", AWS General Reference.
    #[test]
    fn the_signing_key_is_derived_as_amazon_publishes_it() {
        let secret = "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY";
        assert_eq!(
            hex(signing_key(secret, ["20120215", "us-east-1", "iam"]).as_ref()),
            "f4780e2d9f65fa895f9c67b32ce1baf0b0d8a43505a000a1a9e090d414db404d"
        );
    }
}
