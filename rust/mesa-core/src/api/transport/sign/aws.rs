//! AWS Signature Version 4 in the URL. curl signs the header form itself.
use super::{INVALID, Moment, Place, Resolved, Signed, encode, joined};
use crate::api::transport::auth::valid;
use crate::shared::state;
use data_encoding::HEXLOWER;
use ring::{digest, hmac};
use url::{Position, form_urlencoded};

/// Seconds a signed URL is good for, as Postman sets it.
const EXPIRES: &str = "86400";

fn sha(bytes: &[u8]) -> String {
    HEXLOWER.encode(digest::digest(&digest::SHA256, bytes).as_ref())
}

pub(super) fn presign(
    hop: &Resolved<'_>,
    moment: &Moment,
    [access, secret, region, service]: [&String; 4],
    session: &str,
) -> Result<Signed, &'static str> {
    if !valid(access) || !valid(secret) || !(session.is_empty() || valid(session)) {
        return Err(INVALID);
    }
    let payload = match service.as_str() {
        "s3" => "UNSIGNED-PAYLOAD".to_owned(),
        _ if hop.upload.is_some() => return Err(super::UPLOAD),
        _ => sha(hop.body.as_bytes()),
    };
    let time = format!("{}Z", state::iso(moment.ms)[..19].replace(['-', ':'], ""));
    let day = &time[..8];
    let scope = format!("{day}/{region}/{service}/aws4_request");
    let mut params: Vec<(String, String)> = [
        ("X-Amz-Algorithm", "AWS4-HMAC-SHA256"),
        ("X-Amz-Credential", &format!("{access}/{scope}")),
        ("X-Amz-Date", &time),
        ("X-Amz-Expires", EXPIRES),
        ("X-Amz-Security-Token", session),
        ("X-Amz-SignedHeaders", "host"),
    ]
    .into_iter()
    .filter(|(_, value)| !value.is_empty())
    .map(|(key, value)| (key.to_owned(), encode(value)))
    .collect();
    let mut pairs = params.clone();
    pairs.extend(hop.url.query_pairs().map(|(k, v)| (encode(&k), encode(&v))));
    pairs.sort_unstable();
    // Every service but S3 signs the path encoded a second time.
    let path = match service.as_str() {
        // S3 signs the object's name encoded once, however the URL wrote it.
        "s3" => {
            let path = hop.url.path().replace('+', "%2B").replace('&', "%26");
            let path = format!("={path}");
            let name = form_urlencoded::parse(path.as_bytes()).next();
            encode(&name.map(|(_, name)| name).unwrap_or_default()).replace("%2F", "/")
        }
        _ => encode(hop.url.path()).replace("%2F", "/"),
    };
    let host = &hop.url[Position::BeforeHost..Position::AfterPort];
    let request = format!(
        "{}\n{path}\n{}\nhost:{host}\n\nhost\n{payload}",
        hop.method,
        joined(&pairs)
    );
    let text = format!(
        "AWS4-HMAC-SHA256\n{time}\n{scope}\n{}",
        sha(request.as_bytes())
    );
    let mut key = format!("AWS4{secret}").into_bytes();
    for part in [day, region, service, "aws4_request", &text] {
        let mac = hmac::Key::new(hmac::HMAC_SHA256, &key);
        key = hmac::sign(&mac, part.as_bytes()).as_ref().to_vec();
    }
    let signature = HEXLOWER.encode(&key);
    params.push(("X-Amz-Signature".into(), signature.clone()));
    Ok(Signed {
        place: Place::Query(params),
        private: vec![
            access.clone(),
            secret.clone(),
            session.to_owned(),
            signature,
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::transport::sign::tests::{hop, moment};

    #[test]
    fn an_object_name_is_signed_the_same_however_it_is_written() {
        let [access, secret, region, service] = ["id", "key", "us-east-1", "s3"].map(String::from);
        let sign = |name: &str| {
            let hop = hop(
                "GET",
                &format!("https://b.s3.amazonaws.com/a/{name}"),
                "",
                "",
            );
            let keys = [&access, &secret, &region, &service];
            let made = presign(&hop, &moment(1_369_353_600), keys, "");
            made.ok().and_then(|signed| signed.private.last().cloned())
        };
        assert_eq!(sign("r(1)+=&@.pdf"), sign("r%281%29%2B%3D%26%40.pdf"));
        assert_ne!(sign("r(1).pdf"), sign("r%25281%2529.pdf"));
    }

    /// The signed URL of the example in Amazon's S3 guide, for AWS's documented example keys.
    #[test]
    fn a_signed_url_is_the_one_amazon_documents() {
        let hop = hop(
            "GET",
            "https://examplebucket.s3.amazonaws.com/test.txt",
            "",
            "",
        );
        let access = ["AKIA", "IOSFODNN7EXAMPLE"].concat();
        let secret = ["wJalrXUtnFEMI/K7MDENG/", "bPxRfiCYEXAMPLEKEY"].concat();
        let ends = ["us-east-1".to_owned(), "s3".to_owned()];
        let made = presign(
            &hop,
            &moment(1_369_353_600),
            [&access, &secret, &ends[0], &ends[1]],
            "",
        );
        assert_eq!(
            made.ok()
                .and_then(|signed| signed.private.last().cloned())
                .as_deref(),
            Some("aeeed9bbccd4d02ee5c0109b86d86835f995330da4c265957d157751f604d404")
        );
    }
}
