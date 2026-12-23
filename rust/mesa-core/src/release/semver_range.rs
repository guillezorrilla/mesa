//! node-semver 7.8.5's `satisfies(version, range, { includePrerelease: true })`
//! (classes/range.js, classes/comparator.js): the range desugared step for step as range.js does,
//! with internal/re.js's own patterns (its `safeRe` sources) run as JavaScript runs them
//! (shared/text/js_regex.rs); then each comparator tested with release/semver.rs.

use std::sync::LazyLock;

use crate::shared::text::js_regex::{Exec, JsRegex};

use crate::release::semver::{Version, compare, parse};

#[rustfmt::skip]
const BUILD: &str = "(?:\\+([a-zA-Z0-9-]{1,250}(?:\\.[a-zA-Z0-9-]{1,250})*))";
#[rustfmt::skip]
const HYPHENRANGE: &str = "^\\s{0,1}([v=\\s]*(0|[1-9]\\d{0,256}|x|X|\\*)(?:\\.(0|[1-9]\\d{0,256}|x|X|\\*)(?:\\.(0|[1-9]\\d{0,256}|x|X|\\*)(?:(?:-((?:\\d{0,256}[a-zA-Z-][a-zA-Z0-9-]{0,250}|0|[1-9]\\d{0,256})(?:\\.(?:\\d{0,256}[a-zA-Z-][a-zA-Z0-9-]{0,250}|0|[1-9]\\d{0,256}))*)))?(?:\\+([a-zA-Z0-9-]{1,250}(?:\\.[a-zA-Z0-9-]{1,250})*))?)?)?)\\s{1,1}-\\s{1,1}([v=\\s]*(0|[1-9]\\d{0,256}|x|X|\\*)(?:\\.(0|[1-9]\\d{0,256}|x|X|\\*)(?:\\.(0|[1-9]\\d{0,256}|x|X|\\*)(?:(?:-((?:\\d{0,256}[a-zA-Z-][a-zA-Z0-9-]{0,250}|0|[1-9]\\d{0,256})(?:\\.(?:\\d{0,256}[a-zA-Z-][a-zA-Z0-9-]{0,250}|0|[1-9]\\d{0,256}))*)))?(?:\\+([a-zA-Z0-9-]{1,250}(?:\\.[a-zA-Z0-9-]{1,250})*))?)?)?)\\s{0,1}$";
#[rustfmt::skip]
const COMPARATORTRIM: &str = "(\\s{0,1})((?:<|>)?=?)\\s{0,1}([v=\\s]*(\\d{1,256})\\.(\\d{1,256})\\.(\\d{1,256})(?:-?((?:\\d{0,256}[a-zA-Z-][a-zA-Z0-9-]{0,250}|\\d{1,256})(?:\\.(?:\\d{0,256}[a-zA-Z-][a-zA-Z0-9-]{0,250}|\\d{1,256}))*))?(?:\\+([a-zA-Z0-9-]{1,250}(?:\\.[a-zA-Z0-9-]{1,250})*))?|[v=\\s]*(0|[1-9]\\d{0,256}|x|X|\\*)(?:\\.(0|[1-9]\\d{0,256}|x|X|\\*)(?:\\.(0|[1-9]\\d{0,256}|x|X|\\*)(?:(?:-((?:\\d{0,256}[a-zA-Z-][a-zA-Z0-9-]{0,250}|0|[1-9]\\d{0,256})(?:\\.(?:\\d{0,256}[a-zA-Z-][a-zA-Z0-9-]{0,250}|0|[1-9]\\d{0,256}))*)))?(?:\\+([a-zA-Z0-9-]{1,250}(?:\\.[a-zA-Z0-9-]{1,250})*))?)?)?)";
#[rustfmt::skip]
const TILDETRIM: &str = "(\\s{0,1})(?:~>?)\\s{1,1}";
#[rustfmt::skip]
const CARETTRIM: &str = "(\\s{0,1})(?:\\^)\\s{1,1}";
#[rustfmt::skip]
const TILDE: &str = "^(?:~>?)[v=\\s]*(0|[1-9]\\d{0,256}|x|X|\\*)(?:\\.(0|[1-9]\\d{0,256}|x|X|\\*)(?:\\.(0|[1-9]\\d{0,256}|x|X|\\*)(?:(?:-((?:\\d{0,256}[a-zA-Z-][a-zA-Z0-9-]{0,250}|0|[1-9]\\d{0,256})(?:\\.(?:\\d{0,256}[a-zA-Z-][a-zA-Z0-9-]{0,250}|0|[1-9]\\d{0,256}))*)))?(?:\\+([a-zA-Z0-9-]{1,250}(?:\\.[a-zA-Z0-9-]{1,250})*))?)?)?$";
#[rustfmt::skip]
const CARET: &str = "^(?:\\^)[v=\\s]*(0|[1-9]\\d{0,256}|x|X|\\*)(?:\\.(0|[1-9]\\d{0,256}|x|X|\\*)(?:\\.(0|[1-9]\\d{0,256}|x|X|\\*)(?:(?:-((?:\\d{0,256}[a-zA-Z-][a-zA-Z0-9-]{0,250}|0|[1-9]\\d{0,256})(?:\\.(?:\\d{0,256}[a-zA-Z-][a-zA-Z0-9-]{0,250}|0|[1-9]\\d{0,256}))*)))?(?:\\+([a-zA-Z0-9-]{1,250}(?:\\.[a-zA-Z0-9-]{1,250})*))?)?)?$";
#[rustfmt::skip]
const XRANGE: &str = "^((?:<|>)?=?)\\s{0,1}[v=\\s]*(0|[1-9]\\d{0,256}|x|X|\\*)(?:\\.(0|[1-9]\\d{0,256}|x|X|\\*)(?:\\.(0|[1-9]\\d{0,256}|x|X|\\*)(?:(?:-((?:\\d{0,256}[a-zA-Z-][a-zA-Z0-9-]{0,250}|0|[1-9]\\d{0,256})(?:\\.(?:\\d{0,256}[a-zA-Z-][a-zA-Z0-9-]{0,250}|0|[1-9]\\d{0,256}))*)))?(?:\\+([a-zA-Z0-9-]{1,250}(?:\\.[a-zA-Z0-9-]{1,250})*))?)?)?$";
#[rustfmt::skip]
const STAR: &str = "(<|>)?=?\\s{0,1}\\*";
#[rustfmt::skip]
const GTE0PRE: &str = "^\\s{0,1}>=\\s{0,1}0\\.0\\.0-0\\s{0,1}$";
#[rustfmt::skip]
const COMPARATOR: &str = "^((?:<|>)?=?)\\s{0,1}(v?(0|[1-9]\\d{0,256})\\.(0|[1-9]\\d{0,256})\\.(0|[1-9]\\d{0,256})(?:-((?:\\d{0,256}[a-zA-Z-][a-zA-Z0-9-]{0,250}|0|[1-9]\\d{0,256})(?:\\.(?:\\d{0,256}[a-zA-Z-][a-zA-Z0-9-]{0,250}|0|[1-9]\\d{0,256}))*))?(?:\\+([a-zA-Z0-9-]{1,250}(?:\\.[a-zA-Z0-9-]{1,250})*))?)$|^$";
#[rustfmt::skip]
const BUILD_STRIP: &str = "(?:\\+([a-zA-Z0-9-]+(?:\\.[a-zA-Z0-9-]+)*))";

struct Patterns {
    build: JsRegex,
    build_strip: JsRegex,
    hyphen: JsRegex,
    comparator_trim: JsRegex,
    tilde_trim: JsRegex,
    caret_trim: JsRegex,
    tilde: JsRegex,
    caret: JsRegex,
    xrange: JsRegex,
    star: JsRegex,
    gte0: JsRegex,
    comparator: JsRegex,
    spaces: JsRegex,
}

static RE: LazyLock<Patterns> = LazyLock::new(|| {
    let re = |src: &str| JsRegex::new(src, "");
    Patterns {
        build: re(BUILD),
        build_strip: re(BUILD_STRIP),
        hyphen: re(HYPHENRANGE),
        comparator_trim: re(COMPARATORTRIM),
        tilde_trim: re(TILDETRIM),
        caret_trim: re(CARETTRIM),
        tilde: re(TILDE),
        caret: re(CARET),
        xrange: re(XRANGE),
        star: re(STAR),
        gte0: re(GTE0PRE),
        comparator: re(COMPARATOR),
        spaces: re(r"\s+"),
    }
});

/// node-semver's MAX_SAFE_INTEGER + 1, as `+n + 1` prints past it: a version no comparator takes.
const PAST_SAFE: &str = "9007199254740992";

/// `+n + 1` for a numeric identifier: past MAX_SAFE_INTEGER, a number SemVer refuses (so the range
/// throws), as JavaScript's rounded or exponent form is refused too.
fn inc(n: &str) -> String {
    match n.parse::<u64>() {
        Ok(n) if n < (1 << 53) - 1 => (n + 1).to_string(),
        _ => PAST_SAFE.to_owned(),
    }
}

fn trim(s: &str) -> &str {
    s.trim_matches(crate::shared::formats::schema::is_js_space)
}

/// `s.split(/\s+/)`.
fn split_ws(s: &str) -> Vec<String> {
    RE.spaces.split(s)
}

/// Each capture group's text; `None` for one that took no part, as JavaScript's `undefined`.
fn groups(m: &Exec) -> Vec<Option<String>> {
    (0..m.groups.len()).map(|i| m.text(i)).collect()
}

/// `isX`.
fn is_x(id: Option<&str>) -> bool {
    id.is_none_or(|id| id.is_empty() || id == "x" || id == "X" || id == "*")
}

/// A JavaScript truthy string.
fn given(id: Option<&str>) -> bool {
    id.is_some_and(|id| !id.is_empty())
}

/// `hyphenReplace(true)`.
fn hyphen(m: &Exec) -> String {
    let gs = groups(m);
    let g = |i: usize| gs[i].as_deref();
    let (from, f_maj, f_min, f_pat, f_pre) = (g(1), g(2), g(3), g(4), g(5));
    let (t_maj, t_min, t_pat, t_pre) = (g(8), g(9), g(10), g(11));
    let s = |v: Option<&str>| v.unwrap_or_default().to_owned();
    let from = if is_x(f_maj) {
        String::new()
    } else if is_x(f_min) {
        format!(">={}.0.0-0", s(f_maj))
    } else if is_x(f_pat) {
        format!(">={}.{}.0-0", s(f_maj), s(f_min))
    } else if given(f_pre) {
        format!(">={}", s(from))
    } else {
        format!(">={}-0", s(from))
    };
    let to = if is_x(t_maj) {
        String::new()
    } else if is_x(t_min) {
        format!("<{}.0.0-0", inc(&s(t_maj)))
    } else if is_x(t_pat) {
        format!("<{}.{}.0-0", s(t_maj), inc(&s(t_min)))
    } else if given(t_pre) {
        format!("<={}.{}.{}-{}", s(t_maj), s(t_min), s(t_pat), s(t_pre))
    } else {
        format!("<{}.{}.{}-0", s(t_maj), s(t_min), inc(&s(t_pat)))
    };
    trim(&format!("{from} {to}")).to_owned()
}

/// `replaceCaret` (includePrerelease).
fn caret(comp: &str) -> String {
    RE.caret.replace_first(comp, |m| {
        let gs = groups(m);
        let g = |i: usize| gs[i].as_deref();
        let (maj, min, pat, pre) = (g(1), g(2), g(3), g(4));
        let (big, mid, low) = (
            maj.unwrap_or_default(),
            min.unwrap_or_default(),
            pat.unwrap_or_default(),
        );
        let upper = |lowered: String| -> String {
            if big != "0" {
                format!("<{}.0.0-0", inc(big))
            } else if mid != "0" {
                format!("<{big}.{}.0-0", inc(mid))
            } else {
                lowered
            }
        };
        if is_x(maj) {
            String::new()
        } else if is_x(min) {
            format!(">={big}.0.0-0 <{}.0.0-0", inc(big))
        } else if is_x(pat) {
            let upper = if big == "0" {
                format!("<{big}.{}.0-0", inc(mid))
            } else {
                format!("<{}.0.0-0", inc(big))
            };
            format!(">={big}.{mid}.0-0 {upper}")
        } else if given(pre) {
            let lower = format!(">={big}.{mid}.{low}-{}", pre.unwrap_or_default());
            format!("{lower} {}", upper(format!("<{big}.{mid}.{}-0", inc(low))))
        } else {
            let lower = format!(">={big}.{mid}.{low}");
            format!("{lower} {}", upper(format!("<{big}.{mid}.{}-0", inc(low))))
        }
    })
}

/// `replaceTilde` (includePrerelease).
fn tilde(comp: &str) -> String {
    RE.tilde.replace_first(comp, |m| {
        let gs = groups(m);
        let g = |i: usize| gs[i].as_deref();
        let (maj, min, pat, pre) = (g(1), g(2), g(3), g(4));
        let (big, mid, low) = (
            maj.unwrap_or_default(),
            min.unwrap_or_default(),
            pat.unwrap_or_default(),
        );
        if is_x(maj) {
            String::new()
        } else if is_x(min) {
            format!(">={big}.0.0-0 <{}.0.0-0", inc(big))
        } else if is_x(pat) {
            format!(">={big}.{mid}.0-0 <{big}.{}.0-0", inc(mid))
        } else if given(pre) {
            let pre = pre.unwrap_or_default();
            format!(">={big}.{mid}.{low}-{pre} <{big}.{}.0-0", inc(mid))
        } else {
            format!(">={big}.{mid}.{low} <{big}.{}.0-0", inc(mid))
        }
    })
}

/// `replaceXRange` (includePrerelease).
fn xrange(comp: &str) -> String {
    let comp = trim(comp);
    RE.xrange.replace_first(comp, |m| {
        let gs = groups(m);
        let g = |i: usize| gs[i].as_deref();
        let (op, maj, min, pat) = (g(1).unwrap_or_default(), g(2), g(3), g(4));
        if (is_x(maj) && !is_x(min)) || (is_x(min) && given(pat) && !is_x(pat)) {
            return comp.to_owned();
        }
        let (x_maj, x_min) = (is_x(maj), is_x(maj) || is_x(min));
        let x_pat = x_min || is_x(pat);
        let op = if op == "=" && x_pat { "" } else { op };
        let (big, mid) = (maj.unwrap_or_default(), min.unwrap_or_default());
        if x_maj {
            if op == ">" || op == "<" {
                "<0.0.0-0"
            } else {
                "*"
            }
            .to_owned()
        } else if !op.is_empty() && x_pat {
            let (mut big, mut mid) = (
                big.to_owned(),
                if x_min {
                    "0".to_owned()
                } else {
                    mid.to_owned()
                },
            );
            let op = match op {
                ">" => {
                    if x_min {
                        big = inc(&big);
                        mid = "0".to_owned();
                    } else {
                        mid = inc(&mid);
                    }
                    ">="
                }
                "<=" => {
                    if x_min {
                        big = inc(&big);
                    } else {
                        mid = inc(&mid);
                    }
                    "<"
                }
                op => op,
            };
            format!("{op}{big}.{mid}.0-0")
        } else if x_min {
            format!(">={big}.0.0-0 <{}.0.0-0", inc(big))
        } else if x_pat {
            format!(">={big}.{mid}.0-0 <{big}.{}.0-0", inc(mid))
        } else {
            m.text(0).unwrap_or_default()
        }
    })
}

/// `parseComparator`.
fn desugar(comp: &str) -> String {
    let comp = RE.build.replace_first(comp, |_| String::new());
    let comp: Vec<String> = split_ws(trim(&comp)).iter().map(|c| caret(c)).collect();
    let comp: Vec<String> = split_ws(trim(&comp.join(" ")))
        .iter()
        .map(|c| tilde(c))
        .collect();
    let comp: Vec<String> = split_ws(&comp.join(" "))
        .iter()
        .map(|c| xrange(c))
        .collect();
    RE.star
        .replace_first(trim(&comp.join(" ")), |_| String::new())
}

/// A Comparator: an operator and a version, or none (ANY).
struct Comparator(String, Option<Version>);

impl Comparator {
    /// `new Comparator(comp)`; `None` where it throws.
    fn new(comp: &str) -> Option<Self> {
        let comp = split_ws(trim(comp)).join(" ");
        let units: Vec<u16> = comp.encode_utf16().collect();
        let gs = groups(&RE.comparator.exec(&units)?);
        let op = gs[1].as_deref().unwrap_or_default();
        let op = if op == "=" { "" } else { op };
        let version = match gs[2].as_deref().filter(|v| !v.is_empty()) {
            None => None,
            Some(v) => Some(parse(v)?),
        };
        Some(Comparator(op.to_owned(), version))
    }

    fn test(&self, v: &Version) -> bool {
        let Some(own) = &self.1 else {
            return true;
        };
        let order = compare(v, own);
        match self.0.as_str() {
            ">" => order.is_gt(),
            ">=" => order.is_ge(),
            "<" => order.is_lt(),
            "<=" => order.is_le(),
            _ => order.is_eq(),
        }
    }
}

/// `parseRange`: one `||` part's comparators; `None` where one throws.
fn part(range: &str) -> Option<Vec<Comparator>> {
    // `$n` of a group that took no part is empty.
    let group = |m: &Exec, i: usize| m.text(i).unwrap_or_default();
    let range = RE.build_strip.replace_all(range, |_| String::new());
    let range = RE.hyphen.replace_first(&range, hyphen);
    let range = RE
        .comparator_trim
        .replace_all(&range, |m| group(m, 1) + &group(m, 2) + &group(m, 3));
    let range = RE.tilde_trim.replace_all(&range, |m| group(m, 1) + "~");
    let range = RE.caret_trim.replace_all(&range, |m| group(m, 1) + "^");
    let desugared: Vec<String> = range.split(' ').map(desugar).collect();
    split_ws(&desugared.join(" "))
        .into_iter()
        .map(|c| Comparator::new(&RE.gte0.replace_first(trim(&c), |_| String::new())))
        .collect()
}

/// `satisfies(version, range, { includePrerelease: true })`: false for a version or a range that
/// does not parse.
pub fn satisfies(version: &str, range: &str) -> bool {
    let Some(v) = parse(version) else {
        return false;
    };
    let raw = split_ws(trim(range)).join(" ");
    let Some(sets) = raw
        .split("||")
        .map(|p| part(trim(p)))
        .collect::<Option<Vec<_>>>()
    else {
        return false;
    };
    sets.iter().any(|set| set.iter().all(|c| c.test(&v)))
}

#[cfg(test)]
mod tests {
    use super::satisfies;

    #[test]
    fn ranges_read_as_node_semver_reads_them() {
        assert!(satisfies("0.1.0-beta.4", ">=0.1.0-beta.2 <0.1.0-beta.5"));
        assert!(satisfies("0.1.0-beta.4", "0.1.0-beta.4"));
        assert!(!satisfies("0.1.0-beta.4", "0.1.0-beta.3"));
        assert!(satisfies("0.7.3", "0.7.x"));
        assert!(satisfies("1.2.3-rc.1", "^1.2.0"));
        assert!(satisfies("1.0.0", "0.9 - 1.0"));
        assert!(!satisfies("1.0.0", "not a range"));
        assert!(satisfies("2.0.0", "<1 || >=2"));
    }
}

/// When `SEMVER_CASES` names a file of `[version, range, expected]` lines that node-semver wrote,
/// every one must read the same here (the fuzz twin; see the commit).
#[cfg(test)]
#[test]
fn node_semver_cases() {
    let Some(file) = std::env::var_os("SEMVER_CASES") else {
        return;
    };
    let text = std::fs::read_to_string(file).expect("cases");
    let mut bad = Vec::new();
    for line in text.lines() {
        let case: (String, String, bool) = serde_json::from_str(line).expect("case");
        if satisfies(&case.0, &case.1) != case.2 {
            bad.push(line.to_owned());
        }
    }
    assert!(
        bad.is_empty(),
        "{} differ, first: {:?}",
        bad.len(),
        &bad[..bad.len().min(20)]
    );
}
