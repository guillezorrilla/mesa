//! `localeCompare` as V8 runs it with no locale given: ICU's root collation (CLDR's order, which
//! the default `en` locale does not tailor) at tertiary strength, by icu_collator; and JS's `<`.
//! JS's `toLowerCase` and `toUpperCase` are Rust's `to_lowercase` and `to_uppercase` (full
//! mappings, final sigma included, the same Unicode as node's), as `case_twin_against_node` shows.

use std::cmp::Ordering;
use std::sync::LazyLock;

use icu_collator::options::{CollatorOptions, Strength};
use icu_collator::preferences::CollationNumericOrdering;
use icu_collator::{CollatorBorrowed, CollatorPreferences};

static ROOT: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| root(None));
static BASE: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| root(Some(Strength::Primary)));
static NATURAL: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| {
    let mut preferences = CollatorPreferences::default();
    preferences.numeric_ordering = Some(CollationNumericOrdering::True);
    CollatorBorrowed::try_new(preferences, CollatorOptions::default())
        .expect("the root collation is compiled in")
});

fn root(strength: Option<Strength>) -> CollatorBorrowed<'static> {
    let mut options = CollatorOptions::default();
    options.strength = strength;
    CollatorBorrowed::try_new(Default::default(), options)
        .expect("the root collation is compiled in")
}

/// JavaScript's `<` and `>` on strings: UTF-16 code unit order.
pub fn js_cmp(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `a.localeCompare(b)`.
pub fn locale_cmp(a: &str, b: &str) -> Ordering {
    ROOT.compare(a, b)
}

/// `locale_cmp` with each run of digits read as its number, as Finder orders names: 9, 99, 100.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    NATURAL.compare(a, b)
}

/// `a.localeCompare(b, undefined, {sensitivity: 'base'})`: base letters only.
pub fn locale_cmp_base(a: &str, b: &str) -> Ordering {
    BASE.compare(a, b)
}

#[cfg(test)]
mod tests {
    use super::locale_cmp;
    use std::cmp::Ordering::*;

    #[test]
    fn orders_as_nodes_locale_compare() {
        // Each pair checked against Node's localeCompare.
        for (a, b) in [
            ("mesa.yaml", "README.md"),
            ("_a", "-a"),
            ("-a", ".a"),
            (".a", "0"),
            ("9", "a"),
            ("a", "A"),
            ("a", "ab"),
            ("ab", "Ab"),
            ("a b", "a_b"),
            ("a.b", "ab"),
            ("10", "9"),
            ("e", "\u{e9}"),
            ("\u{e9}", "f"),
        ] {
            assert_eq!(locale_cmp(a, b), Less, "{a} < {b}");
            assert_eq!(locale_cmp(b, a), Greater, "{b} > {a}");
        }
        assert_eq!(locale_cmp("x", "x"), Equal);
        assert_eq!(super::locale_cmp_base("Tide", "t\u{ee}de"), Equal);
    }

    /// The fuzz twin: `COLLATE_TWIN=<cases.jsonl>`, each `[a, b, node's sign, its sign at base]`.
    #[test]
    #[ignore]
    fn twin_against_node() {
        let path = std::env::var("COLLATE_TWIN").unwrap();
        let (mut ok, mut bad) = (0, Vec::new());
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let (a, b, sign, base): (String, String, i8, i8) = serde_json::from_str(line).unwrap();
            if locale_cmp(&a, &b) as i8 == sign && super::locale_cmp_base(&a, &b) as i8 == base {
                ok += 1;
            } else {
                bad.push(format!("{a:?} {b:?} node {sign}"));
            }
        }
        eprintln!("{}", serde_json::json!({"ok": ok, "bad": bad.len()}));
        assert!(bad.is_empty(), "{:#?}", &bad[..bad.len().min(20)]);
    }

    /// `CASE_TWIN=<cases.jsonl>`, each `[s, s.toLowerCase(), s.toUpperCase()]`: every code point
    /// node maps, then strings around final sigma; a code point not listed maps to itself in both.
    #[test]
    #[ignore]
    fn case_twin_against_node() {
        let path = std::env::var("CASE_TWIN").unwrap();
        let (mut ok, mut bad, mut listed) = (0, Vec::new(), std::collections::HashSet::new());
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let (s, lower, upper): (String, String, String) = serde_json::from_str(line).unwrap();
            listed.insert(s.clone());
            if s.to_lowercase() == lower && s.to_uppercase() == upper {
                ok += 1;
            } else {
                bad.push(format!("{s:?}: node {lower:?} {upper:?}"));
            }
        }
        for c in (0..=0x10ffff).filter_map(char::from_u32) {
            let s = c.to_string();
            if !listed.contains(&s) {
                if s.to_lowercase() == s && s.to_uppercase() == s {
                    ok += 1;
                } else {
                    bad.push(format!("{s:?} maps in Rust only"));
                }
            }
        }
        eprintln!("{}", serde_json::json!({"ok": ok, "bad": bad.len()}));
        assert!(bad.is_empty(), "{:#?}", &bad[..bad.len().min(20)]);
    }
}
