//! A share's link (ADR-0041). One in Mesa's own store is the page's, `https://mesa-hq.pages.dev/s/<id>#<key>`,
//! or the app's, `mesa://share/<id>#<key>`, and names no store. One in a person's own bucket is
//! `https://mesa-hq.pages.dev/b#<key>.<address>` or `mesa://bucket#<key>.<address>`, the address being the
//! signed URL of its bytes. A link comes from anywhere, so one with any other part is no link.
//! site/share/link.js reads the same forms.

use std::cell::OnceCell;

use super::seal::Key;
use crate::shared::base64url;
use crate::shared::js_regex::JsRegex;

const PAGE: &str = "https://mesa-hq.pages.dev/s/";
const APP: &str = "mesa://share/";
const OWN_PAGE: &str = "https://mesa-hq.pages.dev/b#";
const OWN_APP: &str = "mesa://bucket#";

/// The longest address a link carries, and the longest a signed one opens: 7 days.
const LONGEST: usize = 2048;
pub(super) const SIGNED_MAX: u64 = 604_800;
const SIGNED: &str = r"^https:\/\/([a-z0-9-]+(?:\.[a-z0-9-]+)+(?::[1-9]\d{0,4})?)\/(?:[\w-][\w.-]*\/)+([\w-]{22})\?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=[\w%.-]+&X-Amz-Date=(\d{8}T\d{6}Z)&X-Amz-Expires=([1-9]\d{0,5})&X-Amz-SignedHeaders=host&X-Amz-Signature=[0-9a-f]{64}$";

/// The signed URL of a share in someone's own bucket. No `Debug`: whoever has it can fetch the bytes.
#[derive(Clone)]
pub(crate) struct Address {
    pub url: String,
    /// The bucket's host, and its port when it has one: what a person judges it by.
    pub host: String,
    id: String,
}

/// Whether `host` is a dotted DNS name, with a port or without: an address by number is no name a
/// person can judge.
pub(super) fn is_host(host: &str) -> bool {
    let (name, port) = host.split_once(':').unwrap_or((host, "1"));
    let label = |l: &str| {
        !l.is_empty()
            && l.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    let last = name.rsplit('.').next().unwrap_or_default();
    name.contains('.')
        && name.split('.').all(label)
        && !last.bytes().all(|b| b.is_ascii_digit())
        && !port.starts_with('0')
        && port.bytes().all(|b| b.is_ascii_digit())
        && port.parse::<u16>().is_ok()
}

impl Address {
    pub(crate) fn parse(url: &str) -> Option<Address> {
        thread_local! {
            static FORM: OnceCell<JsRegex> = const { OnceCell::new() };
        }
        if url.len() > LONGEST {
            return None;
        }
        let units: Vec<u16> = url.encode_utf16().collect();
        FORM.with(|form| {
            let found = form.get_or_init(|| JsRegex::new(SIGNED, "")).exec(&units)?;
            let text = |i| found.text(i);
            let (host, seconds) = (text(1)?, text(4)?.parse::<u64>().ok()?);
            let real = started(&text(3)?).is_some() && seconds <= SIGNED_MAX && is_host(&host);
            Some(Address {
                url: real.then(|| url.to_owned())?,
                host,
                id: text(2)?,
            })
        })
    }
}

/// The time `20130524T000000Z` is.
fn started(at: &str) -> Option<i64> {
    let part = |from: usize, to: usize| at.get(from..to);
    crate::shared::schema::iso_ms(&format!(
        "{}-{}-{}T{}:{}:{}Z",
        part(0, 4)?,
        part(4, 6)?,
        part(6, 8)?,
        part(9, 11)?,
        part(11, 13)?,
        part(13, 15)?
    ))
}

/// Where a share's bytes are.
#[derive(Clone)]
pub(crate) enum At {
    /// Mesa's own store, by the share's id.
    Mesa(String),
    Bucket(Address),
}

/// No `Debug`: it holds the key.
pub(crate) struct Link {
    pub at: At,
    pub key: Key,
}

impl Link {
    pub(crate) fn parse(text: &str) -> Option<Link> {
        if let Some(rest) = text.strip_prefix(OWN_PAGE).or(text.strip_prefix(OWN_APP)) {
            let (key, address) = rest.split_once('.')?;
            let url = base64url::decode(address)?;
            // Leftover bits set, or padding, would be a second spelling of one address.
            if base64url::encode(&url) != address {
                return None;
            }
            return Some(Link {
                at: At::Bucket(Address::parse(std::str::from_utf8(&url).ok()?)?),
                key: Key::parse(key)?,
            });
        }
        let rest = text.strip_prefix(PAGE).or(text.strip_prefix(APP))?;
        let (id, key) = rest.split_once('#')?;
        Some(Link {
            at: At::Mesa(is_id(id).then(|| id.to_owned())?),
            key: Key::parse(key)?,
        })
    }

    pub(crate) fn id(&self) -> &str {
        match &self.at {
            At::Mesa(id) => id,
            At::Bucket(address) => &address.id,
        }
    }

    pub(crate) fn url(&self) -> String {
        let key = self.key.text();
        match &self.at {
            At::Mesa(id) => format!("{PAGE}{id}#{key}"),
            At::Bucket(address) => {
                let address = base64url::encode(address.url.as_bytes());
                format!("{OWN_PAGE}{key}.{address}")
            }
        }
    }
}

/// A share's id: 22 base64url characters.
pub(crate) fn is_id(id: &str) -> bool {
    let known = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
    id.len() == 22 && id.bytes().all(known)
}

/// `text` with the key of each share link in it as `***`, and an own bucket's address with it.
pub(crate) fn hidden(text: &str) -> String {
    thread_local! {
        static KEY: OnceCell<JsRegex> = const { OnceCell::new() };
    }
    if !text.contains('#') {
        return text.to_owned();
    }
    KEY.with(|key| {
        let forms = r"(\/(?:s|share)\/[\w-]{22}#|mesa-hq\.pages\.dev\/b#|mesa:\/\/bucket#)[\w.-]+";
        key.get_or_init(|| JsRegex::new(forms, ""))
            .replace_all(text, |m| format!("{}***", m.text(1).unwrap_or_default()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_is_one_of_two_exact_forms() {
        let (id, key) = ("a".repeat(22), "A".repeat(43));
        let page = format!("{PAGE}{id}#{key}");
        for good in [page.clone(), format!("{APP}{id}#{key}")] {
            assert_eq!(Link::parse(&good).unwrap().url(), page);
            assert_eq!(hidden(&good), good.replace(&key, "***"));
        }
        let bad = [
            format!("https://mesa-hq.pages.dev.evil.example/s/{id}#{key}"),
            format!("https://mesa-hq.pages.dev@evil.example/s/{id}#{key}"),
            format!("http://mesa-hq.pages.dev/s/{id}#{key}"),
            format!("https://mesa-hq.pages.dev:8443/s/{id}#{key}"),
            format!("MESA://share/{id}#{key}"),
            format!("mesa://share/{id}?store=evil.example#{key}"),
            format!("mesa://share/evil.example/{id}#{key}"),
            format!("mesa://share/{id}/#{key}"),
            format!("mesa://share/{id}"),
            format!("mesa://share/{id}#{key}&run=1"),
            format!("mesa://share/{id}#{}B", "A".repeat(42)),
            format!("mesa://share/../{}#{key}", "a".repeat(19)),
            format!("{page} "),
        ];
        for bad in bad {
            assert!(Link::parse(&bad).is_none(), "{bad}");
        }
    }

    fn address(at: &str, day: &str, seconds: &str) -> String {
        format!(
            "{at}/{}?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=AK%2F20260101%2Fauto%2Fs3%2Faws4_request&X-Amz-Date={day}&X-Amz-Expires={seconds}&X-Amz-SignedHeaders=host&X-Amz-Signature={}",
            "a".repeat(22),
            "0".repeat(64)
        )
    }

    #[test]
    fn an_own_buckets_link_is_as_strict() {
        let key = "A".repeat(43);
        let (day, week) = ("20260101T000000Z", "604800");
        let good = address("https://s3.cove.example/lantern/mesa-shares", day, week);
        let spelled = |url: &str| base64url::encode(url.as_bytes());
        let page = format!("{OWN_PAGE}{key}.{}", spelled(&good));
        for form in [page.clone(), page.replace(OWN_PAGE, OWN_APP)] {
            let link = Link::parse(&form).unwrap();
            assert_eq!((link.url(), link.id()), (page.clone(), &*"a".repeat(22)));
            let At::Bucket(at) = link.at else { panic!() };
            assert_eq!((at.host, at.url), ("s3.cove.example".into(), good.clone()));
            assert!(hidden(&form).ends_with("#***"), "{}", hidden(&form));
        }
        let with_port = address("https://s3.cove.example:9000/b", day, week);
        assert_eq!(
            Address::parse(&with_port).unwrap().host,
            "s3.cove.example:9000"
        );
        let bad = [
            address("http://s3.cove.example/b", day, week),
            address("https://127.0.0.1/b", day, week),
            address("https://localhost/b", day, week),
            address("https://S3.cove.example/b", day, week),
            address("https://ada@s3.cove.example/b", day, week),
            address("https://s3.cove.example:99999/b", day, week),
            address("https://s3.cove.example/b/..", day, week),
            address("https://s3.cove.example/b//c", day, week),
            address("https://s3.cove.example", day, week),
            address("https://s3.cove.example/b", "20261301T000000Z", week),
            address("https://s3.cove.example/b", day, "604801"),
            address("https://s3.cove.example/b", day, "0"),
            format!("{good}&x=1"),
            format!("{good}#x"),
            format!("{good}\n"),
            good.replace("host&", "host%3Bx&"),
        ];
        for bad in bad {
            assert!(
                Link::parse(&format!("{OWN_PAGE}{key}.{}", spelled(&bad))).is_none(),
                "{bad}"
            );
        }
        for bad in [
            format!("{page}="),
            page.replace("/b#", "/b?x#"),
            page.replace("/b#", "/b/#"),
            page.replace(&key, "A"),
            format!("{OWN_PAGE}{key}"),
        ] {
            assert!(Link::parse(&bad).is_none(), "{bad}");
        }
    }
}
