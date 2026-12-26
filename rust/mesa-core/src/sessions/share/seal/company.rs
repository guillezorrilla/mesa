//! The seal of a share for the people of one company (ADR-0041). It has two layers: the bundle sealed
//! with a key made of the company's and the link's, inside a layer sealed as every share is, with the
//! link's key, that says which company key it needs. The company's keys are the Managed config's; they
//! are in no link, record, log or request, and this type has no `Debug`.

use ring::digest::{Context, SHA256};
use serde_json::{Value, json};

use super::Key;
use crate::cli::output::Failure;
use crate::profile::managed::{self, Managed};
use crate::sessions::share::seal;
use crate::shared::formats::base64url;
use crate::shared::text::untrusted::short;

/// The layer's version where a bundle has its own, so that an older Mesa says it needs an update. A
/// bundle's next version is 3.
const VERSION: u64 = 2;
const NAME_CHARS: usize = 80;

pub(in crate::sessions::share) struct Company {
    name: Option<String>,
    /// The first seals, and all open.
    keys: Vec<[u8; 32]>,
}

/// What a layer calls the company key that opens it: the start of its hash, which gives nothing of it.
fn id(key: &[u8; 32]) -> String {
    let mut hash = Context::new(&SHA256);
    hash.update(b"mesa-company-key-v1");
    hash.update(key);
    base64url::encode(&hash.finish().as_ref()[..16])
}

/// `people at Lantern Cove`
fn people(name: Option<&str>) -> String {
    name.map_or("people in one company".to_owned(), |n| {
        format!("people at {n}")
    })
}

impl Company {
    /// The company whose keys `managed` has; none without one.
    pub(in crate::sessions::share) fn of(managed: &Managed) -> Option<Company> {
        let keys = managed.only("sharing.companyKeys").as_array()?;
        let keys = keys.iter().map(|key| managed::company_key(key.as_str()?));
        let keys: Vec<_> = keys.collect::<Option<_>>()?;
        let name = managed.only("org.name").as_str();
        (!keys.is_empty()).then(|| Company {
            name: name.and_then(|name| short(name, NAME_CHARS)),
            keys,
        })
    }

    pub(in crate::sessions::share) fn people(&self) -> String {
        people(self.name.as_deref())
    }

    /// `plain` in both layers.
    pub(in crate::sessions::share) fn seal(
        &self,
        link: &Key,
        plain: &[u8],
    ) -> Result<Vec<u8>, Failure> {
        let none = || Failure::internal("the company has no key");
        let first = self.keys.first().ok_or_else(none)?;
        let sealed = seal::seal(&link.with(first)?, plain)?;
        let layer = json!({"version": VERSION, "company": id(first), "name": self.name,
            "sealed": base64url::encode(&sealed)});
        seal::seal(link, layer.to_string().as_bytes())
    }
}

/// The bundle in `sealed`, a share anyone may have made, opened with its `link`'s key and, when it is
/// for one company, with the key of `here` that it names. One made for a company opens in no other way.
fn open_as(here: Option<&Company>, link: &Key, sealed: &[u8]) -> Result<Vec<u8>, Failure> {
    let plain = seal::open(link, sealed)?;
    let layer: Value = serde_json::from_slice(&plain).unwrap_or_default();
    if layer["version"] != VERSION {
        return Ok(plain);
    }
    let inner = layer["sealed"].as_str().and_then(base64url::decode);
    let (Some(needs), Some(inner)) = (layer["company"].as_str(), inner) else {
        return Err(Failure::usage("this share holds no session Mesa can read"));
    };
    let mut keys = here.into_iter().flat_map(|company| &company.keys);
    match keys.find(|key| id(key) == needs) {
        Some(key) => seal::open(&link.with(key)?, &inner),
        None => Err(theirs(&layer, here.is_some())),
    }
}

/// `open_as` on this Mac.
pub(in crate::sessions::share) fn open(link: &Key, sealed: &[u8]) -> Result<Vec<u8>, Failure> {
    let managed = managed::current()?;
    open_as(
        managed.as_ref().and_then(Company::of).as_ref(),
        link,
        sealed,
    )
}

/// The refusal of a share for a company whose key is not here; `other` when this Mac has some. The
/// name is whatever the share's maker wrote.
fn theirs(layer: &Value, other: bool) -> Failure {
    let name = layer["name"].as_str().and_then(|n| short(n, NAME_CHARS));
    let next = match other {
        true => {
            "This Mac has another company key: if you work there, the key may have changed, so ask your administrator"
        }
        false => {
            "If you work there, open it in Mesa on your work Mac. If not, ask the person who sent it to you"
        }
    };
    let message = format!("this session is for {}. {next}", people(name.as_deref()));
    let details = json!({"reason": "company_only", "company": name, "otherKey": other});
    Failure::usage(message).with(details)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUNDLE: &[u8] = br#"{"version":1,"title":"Tides"}"#;

    fn company(keys: &[u8]) -> Company {
        Company {
            name: Some("Lantern Cove".into()),
            keys: keys.iter().map(|k| [*k; 32]).collect(),
        }
    }

    fn reason(refused: Result<Vec<u8>, Failure>) -> String {
        let details = refused.unwrap_err().details.unwrap_or_default();
        details["reason"].as_str().unwrap_or_default().to_owned()
    }

    /// The outer layer of `sealed`, as whoever has the link can read it, changed and sealed again.
    fn changed(link: &Key, sealed: &[u8], change: impl FnOnce(&mut Value)) -> Vec<u8> {
        let mut layer = serde_json::from_slice(&seal::open(link, sealed).unwrap()).unwrap();
        change(&mut layer);
        seal::seal(link, layer.to_string().as_bytes()).unwrap()
    }

    #[test]
    fn it_opens_with_both_keys_and_not_with_one() {
        let (link, theirs) = (Key::new().unwrap(), company(&[1]));
        let sealed = theirs.seal(&link, BUNDLE).unwrap();
        assert_eq!(open_as(Some(&theirs), &link, &sealed).unwrap(), BUNDLE);
        let other = Key::new().unwrap();
        assert_eq!(reason(open_as(Some(&theirs), &other, &sealed)), "wrong_key");
        for (here, has_other) in [(None, false), (Some(company(&[2, 3])), true)] {
            let refused = open_as(here.as_ref(), &link, &sealed).unwrap_err();
            let details = refused.details.unwrap();
            assert_eq!(
                details,
                json!({"reason": "company_only", "company": "Lantern Cove", "otherKey": has_other})
            );
            assert!(refused.message.contains("people at Lantern Cove"));
        }
    }

    #[test]
    fn the_first_key_seals_and_every_listed_one_opens() {
        let link = Key::new().unwrap();
        let (old, new) = (company(&[1]), company(&[2, 1]));
        let (before, after) = (
            old.seal(&link, BUNDLE).unwrap(),
            new.seal(&link, BUNDLE).unwrap(),
        );
        for sealed in [&before, &after] {
            assert_eq!(open_as(Some(&new), &link, sealed).unwrap(), BUNDLE);
        }
        assert!(open_as(Some(&company(&[1, 2])), &link, &after).is_ok());
        assert_eq!(reason(open_as(Some(&old), &link, &after)), "company_only");
        // Taken off the list, a key opens nothing any more.
        let gone = open_as(Some(&company(&[2])), &link, &before);
        assert_eq!(reason(gone), "company_only");
    }

    #[test]
    fn a_layer_changed_by_who_has_the_link_does_not_open() {
        let (link, here) = (Key::new().unwrap(), company(&[1, 2]));
        let sealed = here.seal(&link, BUNDLE).unwrap();
        let try_it = |sealed: &[u8]| reason(open_as(Some(&here), &link, sealed));
        // Another of the company's keys, and one of nobody's, named in its place.
        let swapped = changed(&link, &sealed, |l| l["company"] = json!(id(&[2; 32])));
        assert_eq!(try_it(&swapped), "wrong_key");
        let nobody = changed(&link, &sealed, |l| l["company"] = json!(id(&[9; 32])));
        assert_eq!(try_it(&nobody), "company_only");
        let bytes = |l: &Value| base64url::decode(l["sealed"].as_str().unwrap()).unwrap();
        for at in [0, 12, 40] {
            let flipped = changed(&link, &sealed, |l| {
                let mut inner = bytes(l);
                inner[at] ^= 1;
                l["sealed"] = json!(base64url::encode(&inner));
            });
            assert_eq!(try_it(&flipped), "wrong_key", "byte {at}");
        }
        // The inner layer of another link's share.
        let other = Key::new().unwrap();
        let from = here.seal(&other, BUNDLE).unwrap();
        let from: Value = serde_json::from_slice(&seal::open(&other, &from).unwrap()).unwrap();
        let moved = changed(&link, &sealed, |l| l["sealed"] = from["sealed"].clone());
        assert_eq!(try_it(&moved), "wrong_key");
    }

    #[test]
    fn an_open_share_does_not_pass_for_a_companys() {
        let (link, here) = (Key::new().unwrap(), company(&[1]));
        let sealed = here.seal(&link, BUNDLE).unwrap();
        // Its inside sealed with the link's key alone, or not sealed at all.
        let open = seal::seal(&link, BUNDLE).unwrap();
        let passed = changed(&link, &sealed, |l| {
            l["sealed"] = json!(base64url::encode(&open));
        });
        assert_eq!(reason(open_as(Some(&here), &link, &passed)), "wrong_key");
        for inside in [json!(null), json!("not base64!"), json!({"version": 1})] {
            let bare = changed(&link, &sealed, |l| {
                l["sealed"] = inside;
                l["messages"] = json!([]);
            });
            assert!(open_as(Some(&here), &link, &bare).is_err());
        }
        // And an open one is only ever what it is.
        assert_eq!(open_as(Some(&here), &link, &open).unwrap(), BUNDLE);
    }

    #[test]
    fn the_layer_names_the_company_and_never_its_key() {
        let link = Key::new().unwrap();
        let sealed = company(&[9]).seal(&link, BUNDLE).unwrap();
        let layer = seal::open(&link, &sealed).unwrap();
        let layer: Value = serde_json::from_slice(&layer).unwrap();
        // node:crypto's sha256 of the label and the key, its first 16 bytes.
        assert_eq!(layer["company"], "HCXC4l6VOZZ2zH2dcrnOxQ");
        assert_eq!(layer["name"], "Lantern Cove");
        assert_eq!(layer["version"], VERSION);
        assert_eq!(layer.as_object().unwrap().len(), 4);
        let text = layer.to_string();
        for spelled in [
            base64url::encode(&[9; 32]),
            base64url::standard(&[9; 32]),
            link.text(),
            "Tides".to_owned(),
        ] {
            assert!(!text.contains(&spelled), "{text}");
        }
    }

    #[test]
    fn a_name_is_one_short_plain_line() {
        let layer = json!({"name": format!("Cove\n\u{202e}{}", "x".repeat(200))});
        let details = theirs(&layer, false).details.unwrap();
        let name = details["company"].as_str().unwrap();
        assert!(name.chars().count() <= NAME_CHARS + 3, "{name}");
        assert!(!name.contains(['\n', '\u{202e}']), "{name:?}");
    }
}
