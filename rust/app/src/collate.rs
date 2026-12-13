//! `localeCompare` with Node's ICU root collation, for printable ASCII: punctuation and symbols
//! in CLDR's order, then digits, then letters case-insensitively; at equal letters the shorter
//! string first, then lowercase before uppercase at the first difference.

use std::cmp::Ordering;

/// CLDR root order of the ASCII space, punctuation and symbols (all before digits).
const SYMBOLS: &str = " _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";

fn weight(c: u8) -> Option<u16> {
    match c {
        b'0'..=b'9' => Some(100 + u16::from(c - b'0')),
        b'a'..=b'z' | b'A'..=b'Z' => Some(200 + u16::from(c.to_ascii_lowercase())),
        _ => SYMBOLS.bytes().position(|s| s == c).map(|i| i as u16),
    }
}

/// JavaScript's `<` and `>` on strings: UTF-16 code unit order.
pub fn js_cmp(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `a.localeCompare(b)`, or `None` when either holds a character outside printable ASCII.
pub fn locale_cmp(a: &str, b: &str) -> Option<Ordering> {
    let keys = |s: &str| s.bytes().map(weight).collect::<Option<Vec<u16>>>();
    let (ka, kb) = (keys(a)?, keys(b)?);
    let primary = ka.cmp(&kb);
    if primary != Ordering::Equal {
        return Some(primary);
    }
    let case = a
        .bytes()
        .zip(b.bytes())
        .find(|(x, y)| x != y)
        .map(|(x, _)| {
            if x.is_ascii_lowercase() {
                Ordering::Less
            } else {
                Ordering::Greater
            }
        });
    Some(case.unwrap_or(Ordering::Equal))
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
        ] {
            assert_eq!(locale_cmp(a, b), Some(Less), "{a} < {b}");
            assert_eq!(locale_cmp(b, a), Some(Greater), "{b} > {a}");
        }
        assert_eq!(locale_cmp("x", "x"), Some(Equal));
        assert_eq!(locale_cmp("é", "e"), None);
    }
}
