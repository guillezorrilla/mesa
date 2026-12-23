//! The parts of node-semver core reads (release/versions.ts): `valid` (strict, trimmed, an optional
//! leading `v`), `compare`, `gt`, `lte` and `prerelease`.

use std::cmp::Ordering;

const MAX_SAFE: u64 = (1 << 53) - 1;

/// A prerelease identifier: a number when it is one below MAX_SAFE_INTEGER, else its text.
#[derive(PartialEq, Eq)]
enum Ident {
    Num(u64),
    Text(String),
}

pub struct Version {
    main: [u64; 3],
    pre: Vec<Ident>,
}

fn numeric(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && (s == "0" || !s.starts_with('0'))
}

fn alnum(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// `new SemVer(v)`: `None` for one `valid` refuses.
pub fn parse(v: &str) -> Option<Version> {
    if v.len() > 256 {
        return None;
    }
    let v = v.trim_matches(crate::shared::formats::schema::is_js_space);
    let v = v.strip_prefix('v').unwrap_or(v);
    let (v, build) = match v.split_once('+') {
        Some((v, build)) => (v, Some(build)),
        None => (v, None),
    };
    if build.is_some_and(|b| !b.split('.').all(alnum)) {
        return None;
    }
    let (main, pre) = match v.split_once('-') {
        Some((main, pre)) => (main, Some(pre)),
        None => (v, None),
    };
    let parts: Vec<&str> = main.split('.').collect();
    if parts.len() != 3 || !parts.iter().all(|p| numeric(p)) {
        return None;
    }
    let mut nums = [0u64; 3];
    for (slot, p) in nums.iter_mut().zip(&parts) {
        *slot = p.parse().ok().filter(|n| *n <= MAX_SAFE)?;
    }
    let mut ids = Vec::new();
    if let Some(pre) = pre {
        for id in pre.split('.') {
            let digits = !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit());
            if digits && !numeric(id) || !alnum(id) {
                return None;
            }
            ids.push(match id.parse::<u64>() {
                Ok(n) if digits && n < MAX_SAFE => Ident::Num(n),
                _ => Ident::Text(id.to_owned()),
            });
        }
    }
    Some(Version {
        main: nums,
        pre: ids,
    })
}

/// `compare(a, b)`: the main version, then a prerelease below none, identifier by identifier.
pub fn compare(a: &Version, b: &Version) -> Ordering {
    a.main
        .cmp(&b.main)
        .then_with(|| match (a.pre.is_empty(), b.pre.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => {
                for (x, y) in a.pre.iter().zip(&b.pre) {
                    let order = match (x, y) {
                        (Ident::Num(x), Ident::Num(y)) => x.cmp(y),
                        (Ident::Num(_), Ident::Text(_)) => Ordering::Less,
                        (Ident::Text(_), Ident::Num(_)) => Ordering::Greater,
                        (Ident::Text(x), Ident::Text(y)) => x.cmp(y),
                    };
                    if order != Ordering::Equal {
                        return order;
                    }
                }
                a.pre.len().cmp(&b.pre.len())
            }
        })
}

pub fn prerelease(v: &Version) -> bool {
    !v.pre.is_empty()
}

/// versions.ts `versionsSince`: the versions among `notes` that `running` adds over `seen`,
/// oldest first; none for an unknown `seen`, `None` when `running` is not newer.
pub fn versions_since(notes: &[String], seen: Option<&str>, running: &str) -> Option<Vec<String>> {
    let Some(seen) = seen.filter(|s| !s.is_empty()).and_then(parse) else {
        return Some(Vec::new());
    };
    let running = parse(running).filter(|r| compare(r, &seen).is_gt())?;
    let mut found: Vec<(Version, &String)> = notes
        .iter()
        .filter_map(|v| Some((parse(v)?, v)))
        .filter(|(v, _)| {
            compare(v, &seen).is_gt()
                && compare(v, &running).is_le()
                && (prerelease(&running) || !prerelease(v))
        })
        .collect();
    found.sort_by(|a, b| compare(&a.0, &b.0));
    Some(found.into_iter().map(|(_, v)| v.clone()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_since_keeps_the_newer_stable_ones_in_order() {
        let notes: Vec<String> = ["0.9.0", "0.9.0-beta.2", "0.8.2", "0.8.1", "bad"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            versions_since(&notes, Some("0.8.1"), "0.9.0"),
            Some(vec!["0.8.2".to_string(), "0.9.0".to_string()])
        );
        assert_eq!(versions_since(&notes, Some("0.9.0"), "0.8.1"), None);
        assert_eq!(versions_since(&notes, None, "0.9.0"), Some(vec![]));
        assert!(parse("v1.2.3-rc.1+b.5").is_some() && parse("01.2.3").is_none());
        let (a, b) = (
            parse("1.0.0-alpha.1").unwrap(),
            parse("1.0.0-alpha.beta").unwrap(),
        );
        assert!(compare(&a, &b).is_lt());
    }
}
