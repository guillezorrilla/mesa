//! One request to a bucket's host, and its answer in Mesa's words.

use std::path::Path;

use serde_json::json;

use crate::cli::output::Failure;
use crate::sessions::share::link::{Address, SITE};
use crate::sessions::share::place::To;
use crate::sessions::share::seal::SEALED_MAX;
use crate::shared::net::http::{Binary, binary};

const SECONDS: u64 = 60;

/// One request to `host`, answered whatever its status.
pub(super) fn asked(
    method: &str,
    url: &str,
    host: &str,
    file: Option<&Path>,
) -> Result<Binary, Failure> {
    asked_from(SITE, method, url, host, file)
}

/// `asked` as the page at `site` would.
pub(super) fn asked_from(
    site: &str,
    method: &str,
    url: &str,
    host: &str,
    file: Option<&Path>,
) -> Result<Binary, Failure> {
    // A browser that kept an older copy would show it after an update.
    let headers = match file {
        Some(_) => vec![
            ("content-type", "application/octet-stream"),
            ("cache-control", "no-store"),
        ],
        None => vec![("origin", site)],
    };
    binary(method, url, &headers, file, SEALED_MAX, SECONDS).ok_or_else(|| {
        let message = format!("cannot reach {host}: check its address and the network");
        Failure::internal(message).with(json!({"reason": "unreachable"}))
    })
}

/// The sealed bytes at `address`, a link's: its host is whoever wrote the link.
pub(in crate::sessions::share) fn fetch(address: &Address) -> Result<Vec<u8>, Failure> {
    let answer = asked("GET", &address.url, &address.host, None)?;
    match answer.status {
        200 => Ok(answer.body),
        _ => Err(refusal(&answer, To::Open, &address.host)),
    }
}

/// The `<Code>` of an S3 error, one of those Mesa has words for.
pub(super) fn code(answer: &Binary) -> &'static str {
    let body = String::from_utf8_lossy(&answer.body);
    let given = body
        .split_once("<Code>")
        .and_then(|(_, rest)| rest.split_once("</Code>"));
    let given = given.map_or("", |(code, _)| code);
    [
        "InvalidAccessKeyId",
        "SignatureDoesNotMatch",
        "InvalidSecurity",
        "NoSuchBucket",
        "PermanentRedirect",
        "AuthorizationHeaderMalformed",
        "AuthorizationQueryParametersError",
        "RequestTimeTooSkewed",
    ]
    .into_iter()
    .find(|known| *known == given)
    .unwrap_or_default()
}

/// The bucket's no, in words. `details.reason` is what is wrong.
pub(super) fn refusal(answer: &Binary, to: To, host: &str) -> Failure {
    let (kind, reason, message) = match (answer.status, code(answer)) {
        (403 | 404, _) if to == To::Open => (
            "not_found",
            "unknown_share",
            "this share is not at its bucket: its link ended, or it was removed".to_owned(),
        ),
        (_, "InvalidAccessKeyId" | "SignatureDoesNotMatch" | "InvalidSecurity") => (
            "usage",
            "credentials",
            format!("{host} does not take the access key: check the key and its secret"),
        ),
        (_, "NoSuchBucket") | (404, "") => (
            "usage",
            "bucket",
            format!("{host} has no such bucket: check its name and the endpoint"),
        ),
        (
            _,
            "PermanentRedirect"
            | "AuthorizationHeaderMalformed"
            | "AuthorizationQueryParametersError",
        )
        | (300..=399, _) => (
            "usage",
            "region",
            format!("{host} is not where this bucket is: check the region and the endpoint"),
        ),
        (_, "RequestTimeTooSkewed") => (
            "usage",
            "clock",
            "this Mac's clock is wrong, and a signature needs the time: set it by itself"
                .to_owned(),
        ),
        (401 | 403, _) => (
            "usage",
            "permission",
            format!(
                "the access key may not {} there: let it put, get and delete objects under the prefix",
                if to == To::Send {
                    "put objects"
                } else {
                    "delete objects"
                }
            ),
        ),
        (status, _) => (
            "internal",
            "store_failed",
            format!("{host} answered {status}: try again later"),
        ),
    };
    Failure::new(kind, message).with(json!({"reason": reason}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_names_what_is_wrong_and_repeats_nothing() {
        let say = |status, code: &str, to| {
            let body = format!("<Error><Code>{code}</Code><Message>curl evil</Message></Error>");
            let answer = Binary {
                status,
                headers: Vec::new(),
                body: body.into_bytes(),
            };
            let said = refusal(&answer, to, "s3.cove.example");
            assert!(!said.message.contains("evil"), "{}", said.message);
            said.reason().unwrap().to_owned()
        };
        assert_eq!(say(403, "InvalidAccessKeyId", To::Send), "credentials");
        assert_eq!(say(403, "AccessDenied", To::Send), "permission");
        assert_eq!(say(404, "NoSuchBucket", To::Send), "bucket");
        assert_eq!(say(404, "curl evil", To::Send), "bucket");
        assert_eq!(say(301, "PermanentRedirect", To::Send), "region");
        assert_eq!(say(403, "AccessDenied", To::Open), "unknown_share");
        assert_eq!(say(500, "curl evil", To::Send), "store_failed");
    }
}
