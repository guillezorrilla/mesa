//! What varies between lines of one kind (logs/normalize.ts): ids, uuids, hex, numbers, dates and
//! quoted values as `#`, so two errors of one failure group together. Its regexes run as JS runs
//! them (js_regex.rs).

use std::sync::LazyLock;

use crate::js_regex::JsRegex;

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

static DATE: LazyLock<JsRegex> = LazyLock::new(|| {
    JsRegex::new(
        r"\d{4}-\d\d-\d\d(?:[T ]\d\d:\d\d(?::\d\d(?:[.,]\d+)?)?(?:Z|[+-]\d\d:?\d\d)?)?",
        "g",
    )
});
static UUID: LazyLock<JsRegex> = LazyLock::new(|| {
    JsRegex::new(
        r"\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b",
        "gi",
    )
});
static QUOTED: LazyLock<JsRegex> =
    LazyLock::new(|| JsRegex::new(r#""[^"\n]{0,200}"|(^|[\s=:([{,])'[^'\n]{0,200}'"#, "g"));
static TOKEN: LazyLock<JsRegex> = LazyLock::new(|| JsRegex::new(r"[\w.+-]+", "g"));
static DIGIT: LazyLock<JsRegex> = LazyLock::new(|| JsRegex::new(r"\d", ""));
static HEX: LazyLock<JsRegex> = LazyLock::new(|| JsRegex::new(r"^[0-9a-f]{4,}$", "i"));
static DIGITS: LazyLock<JsRegex> = LazyLock::new(|| JsRegex::new(r"\d+", "g"));
static SPACES: LazyLock<JsRegex> = LazyLock::new(|| JsRegex::new(r"\s+", ""));

/// `word`: one token, an id (long, or hex, with a digit) as `#`; else its numbers as `#`.
fn token(token: &str) -> String {
    if !DIGIT.test(token) {
        return token.to_owned();
    }
    if token.encode_utf16().count() >= 8 || HEX.test(token) {
        return "#".to_owned();
    }
    DIGITS.replace_all(token, |_| "#".into())
}

/// `normalizedMessage`.
pub fn normalized(message: &str) -> String {
    let s = DATE.replace_all(message, |_| "#".into());
    let s = UUID.replace_all(&s, |_| "#".into());
    let s = QUOTED.replace_all(&s, |e| format!("{}#", e.text(1).unwrap_or_default()));
    TOKEN.replace_all(&s, |e| token(&e.text(0).unwrap_or_default()))
}

/// `strictNormalized`: every word that holds a digit as one `#` first.
pub fn strict(message: &str) -> String {
    let words: Vec<String> = SPACES
        .split(message)
        .into_iter()
        .map(|w| if DIGIT.test(&w) { "#".to_owned() } else { w })
        .collect();
    normalized(&words.join(" "))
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
    format!("{}...", cut.trim_end_matches(crate::schema::is_js_space))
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
        assert_eq!(clip("abcdef", 5), "ab...");
    }
}
