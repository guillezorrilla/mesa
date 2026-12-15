//! JavaScript's string helpers as V8 runs them: `\s`, `trim()`, and the regex classes the
//! converter's ports test with.

/// `/\s/`: WhiteSpace and LineTerminator.
pub fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n'
            | '\u{b}'
            | '\u{c}'
            | '\r'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
            | '\u{feff}'
    ) || ('\u{2000}'..='\u{200a}').contains(&c)
}

/// `String.prototype.trim`.
pub fn trim(s: &str) -> &str {
    s.trim_matches(is_space)
}

pub fn trim_start(s: &str) -> &str {
    s.trim_start_matches(is_space)
}

pub fn trim_end(s: &str) -> &str {
    s.trim_end_matches(is_space)
}

/// `/^\s*$/.test(s)`.
pub fn blank(s: &str) -> bool {
    s.chars().all(is_space)
}

/// `/\w/`.
pub fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// `s.replace(/\s+/g, ' ')`.
pub fn collapse_spaces(s: &str) -> String {
    let mut out = String::new();
    let mut in_space = false;
    for c in s.chars() {
        if is_space(c) {
            if !in_space {
                out.push(' ');
            }
            in_space = true;
        } else {
            out.push(c);
            in_space = false;
        }
    }
    out
}

/// utils.ts `countWords`: CJK characters one each, other text split on whitespace.
pub fn count_words(text: &str) -> usize {
    let mut cjk = 0;
    let mut words = 0;
    let mut in_word = false;
    for unit in text.encode_utf16() {
        let code = unit as u32;
        let is_cjk = (0x3040..=0x309f).contains(&code)
            || (0x30a0..=0x30ff).contains(&code)
            || (0x3400..=0x4dbf).contains(&code)
            || (0x4e00..=0x9fff).contains(&code)
            || (0xf900..=0xfaff).contains(&code)
            || (0xac00..=0xd7af).contains(&code);
        if is_cjk {
            cjk += 1;
            in_word = false;
        } else if code <= 32 {
            in_word = false;
        } else if !in_word {
            words += 1;
            in_word = true;
        }
    }
    cjk + words
}
