//! A share's link (ADR-0041): the page's, `https://mesa-hq.pages.dev/s/<id>#<key>`, and the app's,
//! `mesa://share/<id>#<key>`. Either names a share in Mesa's own store and nothing more: a link comes
//! from anywhere, so one with any other part is no link.

use std::cell::OnceCell;

use super::seal::Key;
use crate::shared::js_regex::JsRegex;

const PAGE: &str = "https://mesa-hq.pages.dev/s/";
const APP: &str = "mesa://share/";

/// No `Debug`: it holds the key.
pub(crate) struct Link {
    pub id: String,
    pub key: Key,
}

impl Link {
    pub(crate) fn parse(text: &str) -> Option<Link> {
        let rest = text.strip_prefix(PAGE).or(text.strip_prefix(APP))?;
        let (id, key) = rest.split_once('#')?;
        Some(Link {
            id: is_id(id).then(|| id.to_owned())?,
            key: Key::parse(key)?,
        })
    }

    pub(crate) fn url(&self) -> String {
        format!("{PAGE}{}#{}", self.id, self.key.text())
    }
}

/// A share's id at the store: 22 base64url characters.
pub(crate) fn is_id(id: &str) -> bool {
    let known = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
    id.len() == 22 && id.bytes().all(known)
}

/// `text` with the key of each share link in it as `***`.
pub(crate) fn hidden(text: &str) -> String {
    thread_local! {
        static KEY: OnceCell<JsRegex> = const { OnceCell::new() };
    }
    if !text.contains('#') {
        return text.to_owned();
    }
    KEY.with(|key| {
        key.get_or_init(|| JsRegex::new(r"(\/(?:s|share)\/[\w-]{22}#)[\w-]+", ""))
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
}
