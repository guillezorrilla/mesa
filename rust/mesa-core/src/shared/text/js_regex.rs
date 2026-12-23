//! JavaScript's `RegExp`, the one owner of every pattern core matches: the source compiled with
//! its flags by `regress` (ECMAScript syntax and semantics: lookaround, backreferences, lazy counts,
//! JS's `\s`, `\w` and `\b`), run over the text's UTF-16 code units as V8 runs it: one unit at a
//! time without the `u` flag, surrogate pairs read as one character with it.

use std::ops::Range;

pub struct JsRegex {
    re: regress::Regex,
    unicode: bool,
    /// Non-`u` `i` over a source that names only ASCII: see `exec_units`.
    ascii_icase: bool,
}

/// One match: each group's range in UTF-16 units (`[0]` the whole match), `None` for a group
/// that took no part, over the units it was found in.
pub struct Exec<'a> {
    units: &'a [u16],
    pub groups: Vec<Option<Range<usize>>>,
}

impl Exec<'_> {
    /// Group `i`'s text (`match[i]`); a lone surrogate half it holds reads as U+FFFD.
    pub fn text(&self, i: usize) -> Option<String> {
        let r = self.groups.get(i)?.clone()?;
        Some(String::from_utf16_lossy(&self.units[r]))
    }
}

impl JsRegex {
    /// `new RegExp(source, flags)`; core's sources are fixed, so one that does not compile is a
    /// bug here, not an input to answer.
    pub fn new(source: &str, flags: &str) -> JsRegex {
        let re = regress::Regex::with_flags(source, flags)
            .unwrap_or_else(|e| panic!("RegExp /{source}/{flags}: {e}"));
        let unicode = flags.contains('u') || flags.contains('v');
        JsRegex {
            re,
            unicode,
            ascii_icase: !unicode
                && flags.contains('i')
                && source.is_ascii()
                && !source.contains("\\u")
                && !source.contains("\\x"),
        }
    }

    /// `regex.exec(text)` from UTF-16 unit `start` (`lastIndex`).
    pub fn exec_units(&self, units: &[u16], start: usize) -> Option<Vec<Option<Range<usize>>>> {
        // regress folds a class by Unicode case folding even without `u`, so [a-z] takes U+017F
        // and U+212A (s and k folded), which JS's Canonicalize keeps apart from ASCII. A source of
        // ASCII alone can name them only as "not this", which a stand-in of the same kind (a
        // letter past ASCII with no ASCII case) answers alike.
        let swapped: Vec<u16>;
        let units = if self.ascii_icase && units.iter().any(|u| matches!(u, 0x17f | 0x212a)) {
            swapped = units
                .iter()
                .map(|u| match u {
                    0x17f => 0x180,
                    0x212a => 0x2129,
                    u => *u,
                })
                .collect();
            &swapped
        } else {
            units
        };
        let m = if self.unicode {
            self.re.find_from_utf16(units, start).next()
        } else {
            self.re.find_from_ucs2(units, start).next()
        }?;
        Some(std::iter::once(Some(m.range)).chain(m.captures).collect())
    }

    /// `regex.exec(text)`, over `units` (`text.encode_utf16()`).
    pub fn exec<'a>(&self, units: &'a [u16]) -> Option<Exec<'a>> {
        let groups = self.exec_units(units, 0)?;
        Some(Exec { units, groups })
    }

    /// `regex.test(text)`.
    pub fn test(&self, text: &str) -> bool {
        self.exec_units(&text.encode_utf16().collect::<Vec<_>>(), 0)
            .is_some()
    }

    /// `text.matchAll(regex)` (`g`): each match left to right; an empty one steps one unit on,
    /// as JS's `lastIndex` does.
    pub fn find_all<'a>(&self, units: &'a [u16]) -> Vec<Exec<'a>> {
        let mut found = Vec::new();
        let mut at = 0;
        while at <= units.len() {
            let Some(groups) = self.exec_units(units, at) else {
                break;
            };
            let whole = groups[0].clone().unwrap_or(at..at);
            at = if whole.is_empty() {
                whole.end + 1
            } else {
                whole.end
            };
            found.push(Exec { units, groups });
        }
        found
    }

    /// `text.replace(regex, f)` with the `g` flag: each match replaced by `f` of its groups.
    pub fn replace_all(&self, text: &str, mut f: impl FnMut(&Exec) -> String) -> String {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut out: Vec<u16> = Vec::with_capacity(units.len());
        let mut copied = 0;
        for e in self.find_all(&units) {
            let whole = e.groups[0].clone().unwrap_or(copied..copied);
            out.extend_from_slice(&units[copied..whole.start]);
            out.extend(f(&e).encode_utf16());
            copied = whole.end;
        }
        out.extend_from_slice(&units[copied..]);
        String::from_utf16_lossy(&out)
    }

    /// `text.replace(regex, f)` without the `g` flag: the first match replaced by `f` of its groups.
    pub fn replace_first(&self, text: &str, f: impl FnOnce(&Exec) -> String) -> String {
        let units: Vec<u16> = text.encode_utf16().collect();
        let Some(e) = self.exec(&units) else {
            return text.to_owned();
        };
        let whole = e.groups[0].clone().unwrap_or(0..0);
        let mut out = units[..whole.start].to_vec();
        out.extend(f(&e).encode_utf16());
        out.extend_from_slice(&units[whole.end..]);
        String::from_utf16_lossy(&out)
    }

    /// `text.split(regex)` for a regex with no groups: the pieces between its non-empty matches.
    pub fn split(&self, text: &str) -> Vec<String> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut pieces = Vec::new();
        let mut p = 0;
        for e in self.find_all(&units) {
            let whole = e.groups[0].clone().unwrap_or(p..p);
            if whole.end == p || whole.start >= units.len() {
                continue;
            }
            pieces.push(String::from_utf16_lossy(&units[p..whole.start]));
            p = whole.end;
        }
        pieces.push(String::from_utf16_lossy(&units[p..]));
        pieces
    }
}

#[cfg(test)]
mod tests {
    use super::JsRegex;

    #[test]
    fn matches_as_javascript_does() {
        // Each checked against node's RegExp.
        assert!(JsRegex::new(r"(a)\1(?=b)", "").test("xaab"));
        assert!(!JsRegex::new(r"^\w$", "").test("\u{e9}"));
        assert!(JsRegex::new(r"^.$", "u").test("\u{1f600}"));
        assert!(!JsRegex::new(r"^.$", "").test("\u{1f600}"));
        assert!(JsRegex::new(r"^\s$", "").test("\u{feff}"));
        assert!(!JsRegex::new(r"[a-z]", "i").test("\u{17f}\u{212a}"));
        assert!(JsRegex::new(r"a$", "m").test("a\u{2028}b"));
        let units: Vec<u16> = "zy".encode_utf16().collect();
        let e = JsRegex::new(r"(x)?(y)", "").exec(&units).unwrap();
        assert_eq!((e.text(0), e.text(1)), (Some("y".into()), None));
        assert_eq!(
            JsRegex::new(r"\d+|", "g").replace_all("a12b", |_| "#".into()),
            "#a##b#"
        );
        assert_eq!(JsRegex::new(r"\s+", "").split(" a  b "), ["", "a", "b", ""]);
        assert_eq!(
            JsRegex::new(r"(\d)", "")
                .replace_first("a1b2", |e| format!("<{}>", e.text(1).unwrap())),
            "a<1>b2"
        );
    }

    /// The fuzz twin: `JS_REGEX_TWIN=<cases.jsonl>`, each `{source, flags, units, expect}` with
    /// node's `exec` indices (or null), written by a node script beside it.
    #[test]
    #[ignore]
    fn twin_against_node() {
        let path = std::env::var("JS_REGEX_TWIN").unwrap();
        let (mut ok, mut refused, mut bad) = (0, 0, Vec::new());
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let case: serde_json::Value = serde_json::from_str(line).unwrap();
            let (source, flags) = (
                case["source"].as_str().unwrap(),
                case["flags"].as_str().unwrap(),
            );
            if regress::Regex::with_flags(source, flags).is_err() {
                refused += 1;
                continue;
            }
            let units: Vec<u16> = case["units"]
                .as_array()
                .unwrap()
                .iter()
                .map(|u| u.as_u64().unwrap() as u16)
                .collect();
            let got = JsRegex::new(source, flags).exec_units(&units, 0).map(|g| {
                g.into_iter()
                    .map(|r| r.map(|r| vec![r.start, r.end]))
                    .collect::<Vec<_>>()
            });
            if serde_json::to_value(&got).unwrap() == case["expect"] {
                ok += 1;
            } else if bad.len() < 20 {
                bad.push(format!(
                    "/{source}/{flags} on {:?}: rust {got:?} node {}",
                    String::from_utf16_lossy(&units),
                    case["expect"]
                ));
            } else {
                bad.push(String::new());
            }
        }
        eprintln!(
            "{}",
            serde_json::json!({"ok": ok, "refused": refused, "bad": bad.len()})
        );
        assert!(bad.is_empty() && refused == 0, "{bad:#?}");
    }
}
