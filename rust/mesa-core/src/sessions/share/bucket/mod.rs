//! A person's own S3-compatible bucket as a share store (ADR-0041): AWS S3, R2, Backblaze B2, MinIO, or
//! Google Cloud Storage through its XML API. Every request is a signed URL of one object.

pub(super) mod answer;
pub(crate) mod check;
pub(crate) mod keys;
pub(crate) mod own;
mod setup;
pub(super) mod sigv4;

use std::path::Path;

use serde_json::{Value, json};

use super::link::{Address, SIGNED_MAX, SITES, is_host};
use super::place::To;
use crate::cli::output::Failure;
use crate::shared::state::{iso, now_ms};
use answer::{asked, code, refusal};
use sigv4::Keys;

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
}
