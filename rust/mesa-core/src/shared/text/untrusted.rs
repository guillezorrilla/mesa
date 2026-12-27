//! lib/untrusted-text.ts: text that reaches an agent, as Mesa types it.

/// `UNTRUSTED_FENCE`: the code fence GitHub text is quoted in.
pub const FENCE: &str = "untrusted-github-text";

/// The code fence the words of a Slack ask are quoted in.
pub const SLACK_FENCE: &str = "untrusted-slack-text";

/// The code fence another person's shared session is quoted in.
pub const SHARED_FENCE: &str = "untrusted-shared-text";

/// `text` up to its first block of Slack words, which no log keeps (ADR-0040).
pub fn before_slack(text: &str) -> &str {
    text.find(&format!("```{SLACK_FENCE}"))
        .map_or(text, |at| &text[..at])
}

/// What `typeable` drops (\p{Cc}, \p{Cf} and the fillers that show as nothing, but newline and
/// tab), as node 26's ICU lists them.
const DROPPED: [(u32, u32); 30] = [
    (0x0, 0x8),
    (0xb, 0x1f),
    (0x7f, 0x9f),
    (0xad, 0xad),
    (0x34f, 0x34f),
    (0x600, 0x605),
    (0x61c, 0x61c),
    (0x6dd, 0x6dd),
    (0x70f, 0x70f),
    (0x890, 0x891),
    (0x8e2, 0x8e2),
    (0x115f, 0x1160),
    (0x17b4, 0x17b5),
    (0x180b, 0x180f),
    (0x200b, 0x200f),
    (0x202a, 0x202e),
    (0x2060, 0x2064),
    (0x2066, 0x206f),
    (0x3164, 0x3164),
    (0xfeff, 0xfeff),
    (0xffa0, 0xffa0),
    (0xfff0, 0xfffb),
    (0x110bd, 0x110bd),
    (0x110cd, 0x110cd),
    (0x13430, 0x1343f),
    (0x1bca0, 0x1bca3),
    (0x1d173, 0x1d17a),
    (0xe0001, 0xe0001),
    (0xe0020, 0xe007f),
    (0xe0100, 0xe01ef),
];

/// `typeable`: a CRLF, lone CR, VT, FF, NEL or line or paragraph separator one newline, then
/// the format and control characters but newline and tab dropped.
pub fn typeable(text: &str) -> String {
    let lines = text.replace("\r\n", "\n").replace(
        ['\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}'],
        "\n",
    );
    lines
        .chars()
        .filter(|c| {
            let c = *c as u32;
            c == 0xa || c == 0x9 || !DROPPED.iter().any(|(lo, hi)| (*lo..=*hi).contains(&c))
        })
        .collect()
}

/// What else shows as nothing, or as a plain space or line: separators, spaces of other widths,
/// variation selectors, and code points that have no meaning of their own.
const UNSEEN: [(u32, u32); 12] = [
    (0xa0, 0xa0),
    (0x1680, 0x1680),
    (0x2000, 0x200a),
    (0x2028, 0x2029),
    (0x202f, 0x202f),
    (0x205f, 0x205f),
    (0x2065, 0x2065),
    (0x2800, 0x2800),
    (0x3000, 0x3000),
    (0xe000, 0xf8ff),
    (0xfe00, 0xfe0f),
    (0xe0000, 0x10ffff),
];

fn unseen(c: char) -> bool {
    DROPPED
        .iter()
        .chain(&UNSEEN)
        .any(|(lo, hi)| (*lo..=*hi).contains(&(c as u32)))
}

pub(crate) fn has_visible_text(text: &str) -> bool {
    text.chars().any(|c| !c.is_whitespace() && !unseen(c))
}

/// One line of `text` with each character that shows as nothing, or as another, written out, as
/// `<U+200B>`, for a person who has to agree to all of it. A tab stays one.
pub fn seen(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        let n = c as u32;
        if unseen(c) {
            out += &format!("<U+{n:04X}>");
        } else {
            out.push(c);
        }
    }
    out
}

/// \p{Cc} and \p{Cf} as node 26's ICU lists them.
const CONTROL_OR_FORMAT: [(u32, u32); 23] = [
    (0x0, 0x1f),
    (0x7f, 0x9f),
    (0xad, 0xad),
    (0x600, 0x605),
    (0x61c, 0x61c),
    (0x6dd, 0x6dd),
    (0x70f, 0x70f),
    (0x890, 0x891),
    (0x8e2, 0x8e2),
    (0x180e, 0x180e),
    (0x200b, 0x200f),
    (0x202a, 0x202e),
    (0x2060, 0x2064),
    (0x2066, 0x206f),
    (0xfeff, 0xfeff),
    (0xfff9, 0xfffb),
    (0x110bd, 0x110bd),
    (0x110cd, 0x110cd),
    (0x13430, 0x1343f),
    (0x1bca0, 0x1bca3),
    (0x1d173, 0x1d17a),
    (0xe0001, 0xe0001),
    (0xe0020, 0xe007f),
];

/// JavaScript's \s, which `trim` also strips.
fn js_space(c: char) -> bool {
    crate::shared::formats::schema::is_js_space(c)
}

/// `clean`: no control or format character and no backtick, whitespace runs one space, trimmed.
pub fn clean(text: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in text.chars() {
        let n = c as u32;
        let c = if CONTROL_OR_FORMAT
            .iter()
            .any(|(lo, hi)| (*lo..=*hi).contains(&n))
        {
            ' '
        } else if c == '`' {
            '\''
        } else {
            c
        };
        if js_space(c) {
            space = true;
            continue;
        }
        if space && !out.is_empty() {
            out.push(' ');
        }
        space = false;
        out.push(c);
    }
    out
}

/// The first `most` characters of `clean(text)`, with no word that it was cut.
pub fn cut(text: &str, most: usize) -> String {
    clean(text).chars().take(most).collect()
}

/// `cut`, but at the end of a word, for a sentence of another program that a person reads.
pub fn cut_at_word(text: &str, most: usize) -> String {
    let line = clean(text);
    let kept: String = line.chars().take(most).collect();
    if line[kept.len()..].is_empty() || line[kept.len()..].starts_with(' ') {
        return kept;
    }
    let whole = kept.rsplit_once(' ').map(|(whole, _)| whole.to_owned());
    whole.unwrap_or(kept)
}

/// `short(text, max)`: up to `max` UTF-16 units of `clean(text)`, cut with `...`; a cut through a
/// surrogate pair drops its half (JS keeps it).
pub fn short(text: &str, max: usize) -> Option<String> {
    let line = clean(text);
    let units: Vec<u16> = line.encode_utf16().collect();
    if units.len() <= max {
        return Some(line);
    }
    let cut = String::from_utf16(&units[..max - 3])
        .or_else(|_| String::from_utf16(&units[..max - 4]))
        .ok()?;
    Some(format!("{cut}..."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_and_short_make_one_plain_line() {
        assert_eq!(clean("  a\u{1b}[31m\n\tb`c\u{200b}d  "), "a [31m b'c d");
        assert_eq!(short("abcdef", 5).as_deref(), Some("ab..."));
        assert_eq!(short("abc", 3).as_deref(), Some("abc"));
        assert_eq!(short("a\u{1f600}cdef", 5).as_deref(), Some("a..."));
    }

    #[test]
    fn a_sentence_is_cut_between_two_words() {
        for (most, kept) in [
            (3, "run"),
            (5, "run"),
            (8, "run twg"),
            (9, "run twg"),
            (40, "run twg setup"),
        ] {
            assert_eq!(cut_at_word("run  twg setup", most), kept, "{most}");
        }
        assert_eq!(cut_at_word("abcdef", 3), "abc");
    }

    #[test]
    fn typeable_keeps_what_an_agent_reads() {
        assert_eq!(
            typeable("a\r\nb\rc\u{2028}d\te\u{1b}[31m\u{200b}f\u{e0100}"),
            "a\nb\nc\nd\te[31mf"
        );
    }
}
