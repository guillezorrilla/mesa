//! What varies between lines of one kind (logs/normalize.ts): ids, uuids, hex, numbers, dates and
//! quoted values as `#`, so two errors of one failure group together. Its regexes by hand, as JS
//! reads them (no `u` flag: `\w` and `\b` are ASCII, `\s` is JS's whitespace).

use crate::schema::is_js_space;

/// A regex `\w` character.
pub fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// A regex `\b` at `i`.
pub fn boundary(s: &[char], i: usize) -> bool {
    let before = i > 0 && word(s[i - 1]);
    let after = s.get(i).is_some_and(|c| word(*c));
    before != after
}

fn digits(s: &[char], at: usize, n: usize) -> bool {
    (at..at + n).all(|i| s.get(i).is_some_and(char::is_ascii_digit))
}

fn is(s: &[char], at: usize, f: impl Fn(char) -> bool) -> bool {
    s.get(at).is_some_and(|c| f(*c))
}

/// Each match of `find` (its end and its replacement) replaced, left to right, as a global replace.
fn replaced(s: &[char], find: impl Fn(&[char], usize) -> Option<(usize, String)>) -> Vec<char> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        match find(s, i) {
            Some((end, with)) => {
                out.extend(with.chars());
                i = end;
            }
            None => {
                out.push(s[i]);
                i += 1;
            }
        }
    }
    out
}

/// `DATE`: `\d{4}-\d\d-\d\d(?:[T ]\d\d:\d\d(?::\d\d(?:[.,]\d+)?)?(?:Z|[+-]\d\d:?\d\d)?)?`.
fn date_at(s: &[char], i: usize) -> Option<usize> {
    let day = digits(s, i, 4)
        && is(s, i + 4, |c| c == '-')
        && digits(s, i + 5, 2)
        && is(s, i + 7, |c| c == '-')
        && digits(s, i + 8, 2);
    if !day {
        return None;
    }
    let mut j = i + 10;
    if is(s, j, |c| c == 'T' || c == ' ')
        && digits(s, j + 1, 2)
        && is(s, j + 3, |c| c == ':')
        && digits(s, j + 4, 2)
    {
        j += 6;
        if is(s, j, |c| c == ':') && digits(s, j + 1, 2) {
            j += 3;
            if is(s, j, |c| c == '.' || c == ',') && digits(s, j + 1, 1) {
                j += 1;
                while is(s, j, |c| c.is_ascii_digit()) {
                    j += 1;
                }
            }
        }
        if is(s, j, |c| c == 'Z') {
            j += 1;
        } else if is(s, j, |c| c == '+' || c == '-') && digits(s, j + 1, 2) {
            if is(s, j + 3, |c| c == ':') && digits(s, j + 4, 2) {
                j += 6;
            } else if digits(s, j + 3, 2) {
                j += 5;
            }
        }
    }
    Some(j)
}

/// `UUID`: `\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b`, any case.
fn uuid_at(s: &[char], i: usize) -> Option<usize> {
    if !boundary(s, i) {
        return None;
    }
    let mut j = i;
    for (n, last) in [(8, false), (4, false), (4, false), (4, false), (12, true)] {
        if !(j..j + n).all(|k| is(s, k, |c| c.is_ascii_hexdigit())) {
            return None;
        }
        j += n;
        if !last {
            if !is(s, j, |c| c == '-') {
                return None;
            }
            j += 1;
        }
    }
    boundary(s, j).then_some(j)
}

/// The end of a quote that opened before `at` and closes with `quote` within 200 UTF-16 units, on one line.
fn closed(s: &[char], at: usize, quote: char) -> Option<usize> {
    let mut units = 0;
    for (k, c) in s.iter().enumerate().skip(at) {
        if *c == quote {
            return Some(k + 1);
        }
        if *c == '\n' {
            return None;
        }
        units += c.len_utf16();
        if units > 200 {
            return None;
        }
    }
    None
}

/// `QUOTED`: `"[^"\n]{0,200}"|(^|[\s=:([{,])'[^'\n]{0,200}'`, its lead kept.
fn quoted_at(s: &[char], i: usize) -> Option<(usize, String)> {
    if s[i] == '"' {
        return closed(s, i + 1, '"').map(|end| (end, "#".to_owned()));
    }
    if i == 0
        && s[0] == '\''
        && let Some(end) = closed(s, 1, '\'')
    {
        return Some((end, "#".to_owned()));
    }
    let lead = s[i];
    if (is_js_space(lead) || "=:([{,".contains(lead)) && is(s, i + 1, |c| c == '\'') {
        return closed(s, i + 2, '\'').map(|end| (end, format!("{lead}#")));
    }
    None
}

/// One `TOKEN` word: an id (long, or hex, with a digit) as `#`; else its numbers as `#`.
fn token(word: &[char]) -> String {
    if !word.iter().any(char::is_ascii_digit) {
        return word.iter().collect();
    }
    if word.len() >= 8 || (word.len() >= 4 && word.iter().all(char::is_ascii_hexdigit)) {
        return "#".to_owned();
    }
    let mut out = String::new();
    for (i, c) in word.iter().enumerate() {
        if !c.is_ascii_digit() {
            out.push(*c);
        } else if i == 0 || !word[i - 1].is_ascii_digit() {
            out.push('#');
        }
    }
    out
}

/// `normalizedMessage`.
pub fn normalized(message: &str) -> String {
    let s: Vec<char> = message.chars().collect();
    let s = replaced(&s, |s, i| date_at(s, i).map(|end| (end, "#".to_owned())));
    let s = replaced(&s, |s, i| uuid_at(s, i).map(|end| (end, "#".to_owned())));
    let s = replaced(&s, quoted_at);
    let tokened = |c: char| word(c) || matches!(c, '.' | '+' | '-');
    let s = replaced(&s, |s, i| {
        if !tokened(s[i]) {
            return None;
        }
        let end = (i..s.len()).find(|k| !tokened(s[*k])).unwrap_or(s.len());
        Some((end, token(&s[i..end])))
    });
    s.into_iter().collect()
}

/// `strictNormalized`: every word that holds a digit as one `#` first.
pub fn strict(message: &str) -> String {
    let words: Vec<&str> = split_space(message)
        .into_iter()
        .map(|w| {
            if w.chars().any(|c| c.is_ascii_digit()) {
                "#"
            } else {
                w
            }
        })
        .collect();
    normalized(&words.join(" "))
}

/// `text.split(/\s+/)`: empty words at the ends kept.
fn split_space(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_space = false;
    for (i, c) in text.char_indices() {
        let space = is_js_space(c);
        if space && !in_space {
            out.push(&text[start..i]);
        }
        if !space && in_space {
            start = i;
        }
        in_space = space;
    }
    out.push(if in_space { "" } else { &text[start..] });
    out
}

/// lib/clip.ts `clip`: at most `max` code points, else cut, trimmed and ended `...`.
pub fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    // `slice(0, max - 3)`: below 3, its end counts back from the last character.
    let n = text.chars().count();
    let keep = if max >= 3 {
        max - 3
    } else {
        n.saturating_sub(3 - max)
    };
    let cut: String = text.chars().take(keep).collect();
    format!("{}...", cut.trim_end_matches(is_js_space))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varying_parts_are_hashed() {
        assert_eq!(
            normalized("at 2026-01-02T03:04:05.123+02:00 id 1a2b3c4d"),
            "at # id #"
        );
        assert_eq!(
            normalized("user 550e8400-e29b-41d4-a716-446655440000 x"),
            "user # x"
        );
        assert_eq!(
            normalized("say \"hi there\" and x='y z' it's"),
            "say # and x=# it's"
        );
        assert_eq!(normalized("port 8080 v1.2 abcd ab12"), "port # v#.# abcd #");
        assert_eq!(strict(" LC-04 down  2 "), " # down # ");
        assert_eq!(split_space(" a  b "), ["", "a", "b", ""]);
        assert_eq!(clip("abcdef", 5), "ab...");
    }
}
