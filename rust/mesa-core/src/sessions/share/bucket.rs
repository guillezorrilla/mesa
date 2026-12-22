//! A person's own S3-compatible bucket as a share store (ADR-0041): AWS S3, R2, Backblaze B2, MinIO, or
//! Google Cloud Storage through its XML API. Every request is a signed URL of one object.

use std::path::Path;

use serde_json::{Value, json};

use super::link::{Address, SIGNED_MAX, SITE, SITES, is_host};
use super::place::To;
use super::seal::SEALED_MAX;
use super::sigv4::{self, Keys};
use crate::cli::output::Failure;
use crate::shared::http::{Binary, binary};
use crate::shared::state::{iso, now_ms};

const SECONDS: u64 = 60;
/// How long a request of this Mac's own is signed for.
const BRIEFLY: u64 = 300;
pub(super) const DAY: u64 = 86_400;
/// The longest a link into a bucket opens: a signed URL's 7 days.
pub(super) const MAX_DAYS: u64 = SIGNED_MAX / DAY;
const GCS: &str = "https://storage.googleapis.com";

/// Where a bucket is and what its shares are called; nothing here is secret.
#[derive(Clone)]
pub(super) struct Bucket {
    host: String,
    name: String,
    region: String,
    prefix: String,
    gcs: bool,
}

pub(crate) fn is_endpoint(text: &str) -> bool {
    // An address with its scheme's own port is spelled without it: the host is signed as it is sent.
    let host = text.strip_prefix("https://");
    host.is_some_and(|host| is_host(host) && !host.ends_with(":443"))
}

pub(crate) fn is_name(text: &str) -> bool {
    let known = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b);
    let ends = |b: Option<&u8>| b.is_some_and(u8::is_ascii_alphanumeric);
    let bytes = text.as_bytes();
    (3..=63).contains(&text.len())
        && text.bytes().all(known)
        && ends(bytes.first())
        && ends(bytes.last())
}

pub(crate) fn is_region(text: &str) -> bool {
    let known = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    (1..=40).contains(&text.len()) && text.bytes().all(known)
}

/// Folders, each ending in a slash.
pub(crate) fn is_prefix(text: &str) -> bool {
    let known = |b: u8| b.is_ascii_alphanumeric() || b"._-".contains(&b);
    let folder = |f: &str| !f.is_empty() && !f.starts_with('.') && f.bytes().all(known);
    text.len() <= 200
        && text
            .strip_suffix('/')
            .is_some_and(|t| t.split('/').all(folder))
}

/// The verb a bucket takes for `to`.
fn verb(to: To) -> &'static str {
    match to {
        To::Send => "PUT",
        To::Open => "GET",
        To::Remove => "DELETE",
    }
}

impl Bucket {
    /// The bucket `sharing.bucket` is, which the config's schema checked.
    pub(super) fn of(value: &Value) -> Option<Bucket> {
        let text = |key: &str| value[key].as_str().map(str::to_owned);
        let gcs = value["kind"] == "gcs";
        let endpoint = text("endpoint")?;
        Some(Bucket {
            host: is_endpoint(&endpoint).then(|| endpoint["https://".len()..].to_owned())?,
            name: text("bucket").filter(|t| is_name(t))?,
            region: text("region").filter(|t| is_region(t))?,
            prefix: text("prefix").filter(|t| is_prefix(t))?,
            gcs,
        })
    }

    pub(super) fn value(&self) -> Value {
        json!({"kind": if self.gcs { "gcs" } else { "s3" }, "endpoint": format!("https://{}", self.host),
            "bucket": self.name, "region": self.region, "prefix": self.prefix})
    }

    /// Google Cloud Storage's bucket `name`.
    pub(super) fn google(name: &str, prefix: &str) -> Value {
        json!({"kind": "gcs", "endpoint": GCS, "bucket": name, "region": "auto", "prefix": prefix})
    }

    /// What one access key is for: the bucket at its host, whatever the folder.
    pub(super) fn place(&self) -> String {
        format!("{}/{}", self.host, self.name)
    }

    pub(super) fn host(&self) -> &str {
        &self.host
    }

    pub(super) fn name(&self) -> &str {
        &self.name
    }

    /// The bucket in words: its host, name and prefix.
    pub(super) fn shown(&self) -> String {
        format!("{}/{}/{}", self.host, self.name, self.prefix)
    }

    /// The bucket without a signature, as a stranger would ask for it.
    pub(super) fn unsigned(&self, id: Option<&str>) -> String {
        let path = id.map_or_else(
            || format!("{}?list-type=2&max-keys=1", self.name),
            |id| format!("{}/{}{id}", self.name, self.prefix),
        );
        format!("https://{}/{path}", self.host)
    }

    fn signed(&self, keys: &Keys, to: To, id: &str, time: (i64, u64)) -> String {
        let path = format!("/{}/{}{id}", self.name, self.prefix);
        self.signed_path(keys, verb(to), &path, time)
    }

    fn signed_path(
        &self,
        keys: &Keys,
        verb: &str,
        path: &str,
        (from, seconds): (i64, u64),
    ) -> String {
        let at: String = iso(from)
            .chars()
            .filter(|c| !matches!(c, '-' | ':'))
            .take(15)
            .chain(['Z'])
            .collect();
        let at = (&*at, seconds);
        sigv4::signed(verb, (&self.host, path), &self.region, keys, at)
    }

    /// What `keys` may do that sharing does not need: list the bucket, delete outside its folder (one
    /// file of a name nobody has), or list every bucket. None where the store cannot say less.
    pub(super) fn excess(
        &self,
        keys: &Keys,
        (folder, listing): (bool, bool),
    ) -> Result<Vec<&'static str>, Failure> {
        let may = |verb: &str, path: &str| {
            let url = self.signed_path(keys, verb, path, (now_ms(), BRIEFLY));
            let answer = asked(verb, &url, &self.host, None)?;
            Ok::<bool, Failure>(match answer.status {
                200..300 => true,
                // Allowed, and nothing was there.
                404 => verb == "DELETE" && code(&answer) != "NoSuchBucket",
                _ => false,
            })
        };
        let mut can = Vec::new();
        if listing && may("GET", &format!("/{}?list-type=2&max-keys=1", self.name))? {
            can.push("list the files in the bucket");
        }
        if folder
            && may(
                "DELETE",
                &format!("/{}/{}", self.name, super::seal::new_id()?),
            )?
        {
            can.push("delete files outside Mesa's folder");
        }
        if !folder && may("GET", "/")? {
            can.push("open your other buckets");
        }
        Ok(can)
    }

    /// Object `id`'s address for anyone with it, for `days` from now, and when it ends.
    pub(super) fn address(
        &self,
        keys: &Keys,
        id: &str,
        days: u64,
    ) -> Result<(Address, String), Failure> {
        let (now, seconds) = (now_ms(), days * DAY);
        let url = self.signed(keys, To::Open, id, (now, seconds));
        let broken = || Failure::usage("this bucket's address does not fit in a share link");
        let address = Address::parse(&url).ok_or_else(broken)?;
        // The signature counts from its whole second.
        let ends = now / 1000 * 1000 + (seconds * 1000) as i64;
        Ok((address, iso(ends)))
    }

    /// Object `id` made or replaced from `file`, or deleted.
    pub(super) fn call(
        &self,
        keys: &Keys,
        to: To,
        id: &str,
        file: Option<&Path>,
    ) -> Result<(), Failure> {
        let url = self.signed(keys, to, id, (now_ms(), BRIEFLY));
        let answer = asked(verb(to), &url, &self.host, file)?;
        match answer.status {
            200..300 => Ok(()),
            404 if to == To::Remove && code(&answer) != "NoSuchBucket" => Ok(()),
            _ => Err(refusal(&answer, to, &self.host)),
        }
    }

    /// The rule that lets Mesa's page read this bucket, as its provider takes it.
    pub(super) fn cors_rule(&self) -> String {
        let rule = match self.gcs {
            true => json!([{"origin": SITES, "method": ["GET"],
                "responseHeader": ["Content-Type"], "maxAgeSeconds": 3600}]),
            false => json!([{"AllowedOrigins": SITES, "AllowedMethods": ["GET"],
                "AllowedHeaders": [], "MaxAgeSeconds": 3600}]),
        };
        serde_json::to_string_pretty(&rule).unwrap_or_default()
    }
}

/// `file` as `path` in the bucket `value` is, whose key is `access` and `secret`, for what is no share.
pub(crate) fn put(
    value: &Value,
    (access, secret): (String, String),
    path: &str,
    file: &Path,
) -> Result<(), Failure> {
    let bucket = Bucket::of(value).ok_or_else(|| Failure::internal("the bucket does not read"))?;
    bucket.call(&Keys { access, secret }, To::Send, path, Some(file))
}

/// The bucket `value` is, in words.
pub(crate) fn shown(value: &Value) -> Option<String> {
    Bucket::of(value).map(|bucket| bucket.shown())
}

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
pub(super) fn fetch(address: &Address) -> Result<Vec<u8>, Failure> {
    let answer = asked("GET", &address.url, &address.host, None)?;
    match answer.status {
        200 => Ok(answer.body),
        _ => Err(refusal(&answer, To::Open, &address.host)),
    }
}

/// The `<Code>` of an S3 error, one of those Mesa has words for.
fn code(answer: &Binary) -> &'static str {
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
fn refusal(answer: &Binary, to: To, host: &str) -> Failure {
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
        (_, "NoSuchBucket") => (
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
        (404, _) => (
            "usage",
            "bucket",
            format!("{host} has no such bucket: check its name and the endpoint"),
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
    fn a_bucket_signs_an_address_its_own_link_reads() {
        let at = |endpoint: &str, prefix: &str| {
            Bucket::of(
                &json!({"kind": "s3", "endpoint": endpoint, "bucket": "lantern.cove",
                "region": "eu-west-1", "prefix": prefix}),
            )
        };
        let bucket = at("https://s3.cove.example:9000", "mesa-shares/ada/").unwrap();
        assert_eq!(Bucket::of(&bucket.value()).unwrap().shown(), bucket.shown());
        let keys = Keys {
            access: "AK.cove-1".to_owned(),
            secret: "tide".to_owned(),
        };
        let (address, ends) = bucket.address(&keys, &"-".repeat(22), 7).unwrap();
        assert_eq!(address.host, "s3.cove.example:9000");
        assert!(ends > iso(now_ms() + 6 * 86_400_000) && ends.ends_with(".000Z"));
        for endpoint in [
            "http://s3.cove.example",
            "https://s3.cove.example/",
            "https://s3.cove.example:443",
            "https://ada:key@s3.cove.example",
            "https://10.0.0.1",
            "https://minio",
        ] {
            assert!(at(endpoint, "a/").is_none(), "{endpoint}");
        }
        for prefix in ["", "/", "a", "/a/", "a//", "../a/", "a/./", "a b/"] {
            assert!(at("https://s3.cove.example", prefix).is_none(), "{prefix}");
        }
    }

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
            said.details.unwrap()["reason"].as_str().unwrap().to_owned()
        };
        assert_eq!(say(403, "InvalidAccessKeyId", To::Send), "credentials");
        assert_eq!(say(403, "AccessDenied", To::Send), "permission");
        assert_eq!(say(404, "NoSuchBucket", To::Send), "bucket");
        assert_eq!(say(301, "PermanentRedirect", To::Send), "region");
        assert_eq!(say(403, "AccessDenied", To::Open), "unknown_share");
        assert_eq!(say(500, "curl evil", To::Send), "store_failed");
    }
}
