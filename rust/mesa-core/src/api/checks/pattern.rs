//! JavaScript patterns in a closed ASCII subset, run by an engine that never backtracks. What the two
//! could read differently is refused: lookaround, back references, hex escapes and flags but i.
use regex::{Regex, RegexBuilder};
use std::iter::Peekable;
use std::str::Chars;

const LONGEST: usize = 256;
const DIGIT: &str = "0-9";
const WORD: &str = "0-9A-Za-z_";
/// What JavaScript calls white space.
const SPACE: &str =
    r"\x09-\x0D\x20\x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}";

enum Atom {
    One(char),
    Set(String),
}

fn escaped(c: char) -> Option<Atom> {
    let set = |inside: &str, not: bool| {
        let not = if not { "^" } else { "" };
        Some(Atom::Set(format!("[{not}{inside}]")))
    };
    match c {
        'd' | 'D' => set(DIGIT, c == 'D'),
        'w' | 'W' => set(WORD, c == 'W'),
        's' | 'S' => set(SPACE, c == 'S'),
        't' => Some(Atom::One('\t')),
        'n' => Some(Atom::One('\n')),
        'r' => Some(Atom::One('\r')),
        'f' => Some(Atom::One('\x0C')),
        'v' => Some(Atom::One('\x0B')),
        _ => c.is_ascii_punctuation().then_some(Atom::One(c)),
    }
}

/// The characters from first to last as the inside of a class, in both cases when case is ignored.
fn range(first: char, last: char, ignore_case: bool) -> String {
    let mut out = format!(r"\x{{{:X}}}-\x{{{:X}}}", first as u32, last as u32);
    if ignore_case {
        for c in (first..=last).filter(char::is_ascii_alphabetic) {
            out.push_str(&format!(r"\x{{{:X}}}", c as u32 ^ 0x20));
        }
    }
    out
}

fn member(chars: &mut Peekable<Chars<'_>>) -> Option<Atom> {
    match chars.next()? {
        '\\' => escaped(chars.next()?),
        c => (c.is_ascii() && !c.is_ascii_control()).then_some(Atom::One(c)),
    }
}

fn class(chars: &mut Peekable<Chars<'_>>, ignore_case: bool) -> Option<String> {
    let mut out = String::from("[");
    if chars.next_if_eq(&'^').is_some() {
        out.push('^');
    }
    let mut empty = true;
    while chars.next_if_eq(&']').is_none() {
        empty = false;
        let first = match member(chars)? {
            // A dash after a set is a dash.
            Atom::Set(set) => {
                out.push_str(&set);
                if chars.next_if_eq(&'-').is_some() {
                    out.push_str(r"\x2D");
                }
                continue;
            }
            Atom::One(c) => c,
        };
        let mut ahead = chars.clone();
        if ahead.next() != Some('-') || matches!(ahead.peek(), None | Some(']')) {
            out.push_str(&range(first, first, ignore_case));
            continue;
        }
        *chars = ahead;
        match member(chars)? {
            Atom::One(last) if first <= last => out.push_str(&range(first, last, ignore_case)),
            Atom::One(_) => return None,
            Atom::Set(set) => {
                out.push_str(&range(first, first, ignore_case));
                out.push_str(r"\x2D");
                out.push_str(&set);
            }
        }
    }
    out.push(']');
    (!empty).then_some(out)
}

/// {2}, {2,} or {2,5} after its first brace.
fn counted(chars: &mut Peekable<Chars<'_>>) -> Option<String> {
    let mut inside = String::new();
    loop {
        match chars.next()? {
            '}' => break,
            c if c.is_ascii_digit() || c == ',' => inside.push(c),
            _ => return None,
        }
    }
    let (least, most) = inside.split_once(',').unwrap_or((&inside, ""));
    let least: u16 = least.parse().ok()?;
    if !most.is_empty() && most.parse::<u16>().ok()? < least {
        return None;
    }
    Some(format!("{{{inside}}}"))
}

fn translated(pattern: &str, ignore_case: bool) -> Option<String> {
    let mut out = String::new();
    let mut chars = pattern.chars().peekable();
    // Whether something stands here that a quantifier can repeat.
    let mut atom = false;
    while let Some(c) = chars.next() {
        let quantifier = match c {
            '*' | '+' | '?' => Some(c.to_string()),
            '{' => Some(counted(&mut chars)?),
            _ => None,
        };
        if let Some(quantifier) = quantifier {
            if !atom {
                return None;
            }
            out.push_str(&quantifier);
            // A lazy quantifier finds the same texts.
            let _ = chars.next_if_eq(&'?');
            atom = false;
            continue;
        }
        atom = !matches!(c, '^' | '$' | '|' | '(');
        match c {
            '^' => out.push_str(r"\A"),
            '$' => out.push_str(r"\z"),
            '|' | ')' => out.push(c),
            '(' => {
                if chars.next_if_eq(&'?').is_some() && chars.next() != Some(':') {
                    return None;
                }
                out.push_str("(?:");
            }
            '.' => out.push_str(r"[^\n\r\x{2028}\x{2029}]"),
            '[' => out.push_str(&class(&mut chars, ignore_case)?),
            '\\' if chars.next_if_eq(&'b').is_some() => {
                out.push_str(r"(?-u:\b)");
                atom = false;
            }
            '\\' => match escaped(chars.next()?)? {
                Atom::One(c) => out.push_str(&format!("[{}]", range(c, c, false))),
                Atom::Set(set) => out.push_str(&set),
            },
            ']' | '}' => return None,
            c if c.is_ascii() && !c.is_ascii_control() => {
                out.push_str(&format!("[{}]", range(c, c, ignore_case)));
            }
            _ => return None,
        }
    }
    Some(out)
}

pub(in crate::api) fn compiled(pattern: &str, ignore_case: bool) -> Result<Regex, String> {
    let refused = || {
        "Use a pattern up to 256 bytes with ASCII text, classes, groups, | and counts. Lookaround and back references are not run."
            .to_owned()
    };
    if pattern.is_empty() || pattern.len() > LONGEST {
        return Err(refused());
    }
    let translated = translated(pattern, ignore_case).ok_or_else(refused)?;
    let mut builder = RegexBuilder::new(&translated);
    builder.size_limit(1 << 20).nest_limit(64);
    builder.build().map_err(|_| refused())
}

/// Whether the pattern finds something in the text, counting characters as JavaScript does.
pub(in crate::api) fn finds(pattern: &Regex, text: &str) -> bool {
    if text.chars().all(|c| c.len_utf16() == 1) {
        return pattern.is_match(text);
    }
    // A character of two units is two for JavaScript, and no pattern here can name either.
    let units = |c: char| {
        let one = if c.len_utf16() == 1 {
            c
        } else {
            char::REPLACEMENT_CHARACTER
        };
        std::iter::repeat_n(one, c.len_utf16())
    };
    pattern.is_match(&text.chars().flat_map(units).collect::<String>())
}

#[test]
fn patterns_find_what_javascript_finds() {
    // Each expectation is what pattern.test(text) gives in JavaScript.
    for (pattern, ignore_case, text, found) in [
        (
            r"^[\w-.]+@[a-z]+\.[a-z]{2,4}$",
            false,
            "sail-or@harbor.test",
            true,
        ),
        (
            r"^[\w-.]+@[a-z]+\.[a-z]{2,4}$",
            false,
            "sail or@harbor.test",
            false,
        ),
        (r"^kelp$", false, "kelp\n", false),
        (r"^KELP|bay$", true, "north Bay", true),
        (r"^[^a-c]$", true, "B", false),
        (r"\d", false, "\u{663}", false),
        (r"^\w+$", false, "caf\u{e9}", false),
        (r"^\s$", false, "\u{feff}", true),
        (r"k", true, "\u{212a}", false),
        (r"^.$", false, "\u{1f6a2}", false),
        (r"^..$", false, "\u{1f6a2}", true),
        (r"^.$", false, "\u{2028}", false),
        (r"\bbay\b", false, "\u{e9}bay", true),
        (r"^(?:ab?){2}$", false, "aab", true),
        (r"^https?:\/\/", false, "http://harbor.test", true),
    ] {
        let pattern = compiled(pattern, ignore_case).unwrap();
        assert_eq!(finds(&pattern, text), found, "{pattern} {text:?}");
    }
    for refused in [
        "",
        "(?=a)",
        "(?<n>a)",
        r"(a)\1",
        r"\x41",
        r"\p{L}",
        "\u{e9}",
        "a**",
        "^*",
        "[]",
        "[z-a]",
        "a{2",
        "a{3,2}",
        "(a",
        "a)",
        "}",
        r"\B",
        "(?:a{1000}){1000}",
    ] {
        assert!(compiled(refused, false).is_err(), "{refused}");
    }
}
