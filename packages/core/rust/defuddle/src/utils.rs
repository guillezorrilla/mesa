//! utils.ts and utils/dom.ts: the text and DOM helpers every step shares, and `re!`, a regular
//! expression with JavaScript's semantics (regress) compiled once where it is written.

use html_markdown::dom::Dom;

/// `/pattern/flags` as JavaScript reads it, compiled on first use.
macro_rules! re {
    ($pattern:expr) => {
        re!($pattern, "")
    };
    ($pattern:expr, $flags:expr) => {{
        static RE: std::sync::OnceLock<regress::Regex> = std::sync::OnceLock::new();
        RE.get_or_init(|| regress::Regex::with_flags($pattern, $flags).expect("a valid pattern"))
    }};
}
pub(crate) use re;

/// `regex.test(text)`.
pub fn test(re: &regress::Regex, text: &str) -> bool {
    re.find(text).is_some()
}

/// utils.ts `countWords`.
pub fn count_words(text: &str) -> usize {
    html_markdown::js::count_words(text)
}

/// JavaScript's `.length`: UTF-16 code units.
pub fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `trim()`.
pub fn trim(s: &str) -> &str {
    html_markdown::js::trim(s)
}

/// `el.textContent`.
pub fn text(d: &Dom, el: usize) -> String {
    d.text_content(el)
}

/// `el.textContent?.trim() || ''`.
pub fn trimmed_text(d: &Dom, el: usize) -> String {
    trim(&d.text_content(el)).to_owned()
}

/// utils/dom.ts `getClassName`.
pub fn class_name(d: &Dom, el: usize) -> &str {
    d.attr(el, "class").unwrap_or_default()
}

/// `el.id`.
pub fn id(d: &Dom, el: usize) -> &str {
    d.attr(el, "id").unwrap_or_default()
}

/// `parseInt(s)`: leading whitespace, a sign and decimal digits; `None` for NaN.
pub fn parse_int(s: &str) -> Option<f64> {
    let t = html_markdown::js::trim_start(s);
    let (neg, rest) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    let v: f64 = digits.parse().ok()?;
    Some(if neg { -v } else { v })
}

/// `el.nextElementSibling`.
pub fn next_element(d: &Dom, el: usize) -> Option<usize> {
    let mut n = d.next_sibling(el);
    while let Some(x) = n {
        if d.is_element(x) {
            return Some(x);
        }
        n = d.next_sibling(x);
    }
    None
}

/// `el.previousElementSibling`.
pub fn prev_element(d: &Dom, el: usize) -> Option<usize> {
    let mut n = d.prev_sibling(el);
    while let Some(x) = n {
        if d.is_element(x) {
            return Some(x);
        }
        n = d.prev_sibling(x);
    }
    None
}

/// `el.getElementsByTagName(tag)`: descendants only.
pub fn by_tag(d: &Dom, el: usize, tag: &str) -> Vec<usize> {
    d.descendants(el)
        .into_iter()
        .filter(|&n| d.is_element(n) && d.tag(n) == tag)
        .collect()
}

/// utils/dom.ts `hasResponsiveShowClass`.
pub fn has_responsive_show_class(class: &str) -> bool {
    class.split(html_markdown::js::is_space).any(|t| {
        test(
            re!(r"^(sm|md|lg|xl|2xl|min-\[|max-\[):(?:block|flex|grid|inline|table|contents)"),
            t,
        )
    })
}

/// `s.split(re)` for a pattern with no capture groups.
pub fn split<'a>(re: &regress::Regex, s: &'a str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut at = 0;
    for m in re.find_iter(s) {
        if m.end() == m.start() {
            continue;
        }
        out.push(&s[at..m.start()]);
        at = m.end();
    }
    out.push(&s[at..]);
    out
}
