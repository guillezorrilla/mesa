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

/// `classList`: the class attribute's tokens, split on JavaScript's whitespace, each once.
pub fn class_list(d: &Dom, el: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in d
        .attr(el, "class")
        .unwrap_or_default()
        .split(html_markdown::js::is_space)
    {
        if !t.is_empty() && !out.iter().any(|o| o == t) {
            out.push(t.to_owned());
        }
    }
    out
}

/// `classList.remove(...tokens)`: the attribute rewritten from the rest, written (first, as a
/// new attribute) even where there was none.
pub fn remove_classes(d: &mut Dom, el: usize, tokens: &[&str]) {
    let kept: Vec<String> = class_list(d, el)
        .into_iter()
        .filter(|t| !tokens.contains(&t.as_str()))
        .collect();
    d.set_attr(el, "class", &kept.join(" "));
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

/// `text.replace(re, '')` for a global pattern that never matches empty.
pub fn strip_all(re: &regress::Regex, text: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    for m in re.find_iter(text) {
        out.push_str(&text[at..m.start()]);
        at = m.end();
    }
    out.push_str(&text[at..]);
    out
}

/// utils.ts `normalizeText`.
pub fn normalize_text(text: &str) -> String {
    let mapped: String = text
        .chars()
        .map(|c| match c {
            '\u{a0}' => " ".to_owned(),
            '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}' => "'".to_owned(),
            '\u{2012}' | '\u{2013}' | '\u{2014}' | '\u{2015}' => "-".to_owned(),
            '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{201f}' => "\"".to_owned(),
            '\u{2026}' => "...".to_owned(),
            c => c.to_string(),
        })
        .collect();
    trim(&html_markdown::js::collapse_spaces(&mapped)).to_lowercase()
}

/// `haystack.indexOf(needle)` over UTF-16 units, -1 when absent.
pub fn index_of(haystack: &[u16], needle: &str) -> i64 {
    let needle = html_markdown::utf16::units(needle);
    html_markdown::utf16::index_of(haystack, &needle, 0).map_or(-1, |i| i as i64)
}

/// `s.substring(0, n)`; `Err` when the cut would split a surrogate pair.
pub fn js_prefix(s: &str, n: usize) -> Result<&str, &'static str> {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        if units == n {
            return Ok(&s[..i]);
        }
        units += c.len_utf16();
        if units > n {
            return Err("a text cut inside a surrogate pair");
        }
    }
    Ok(s)
}

/// `s.split(/\s+/).filter(Boolean)`.
pub fn words_of(s: &str) -> Vec<&str> {
    s.split(html_markdown::js::is_space)
        .filter(|w| !w.is_empty())
        .collect()
}

/// utils/dom.ts `isNodeBefore`: `node` strictly before `other` in document order.
pub fn is_node_before(d: &Dom, node: usize, other: usize) -> bool {
    if node == other {
        return false;
    }
    let path = |mut n: usize| {
        let mut p = vec![n];
        while let Some(up) = d.parent(n) {
            p.push(up);
            n = up;
        }
        p
    };
    let (mut left, mut right) = (path(node), path(other));
    if left.last() != right.last() {
        return false;
    }
    while !left.is_empty() && !right.is_empty() && left.last() == right.last() {
        left.pop();
        right.pop();
    }
    let (Some(&l), Some(&r)) = (left.last(), right.last()) else {
        return left.is_empty();
    };
    let mut s = d.next_sibling(l);
    while let Some(x) = s {
        if x == r {
            return true;
        }
        s = d.next_sibling(x);
    }
    false
}

/// `text.replace(re, rep)` for a global pattern that never matches empty, `rep` taken literally.
pub fn replace_all(re: &regress::Regex, text: &str, rep: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    for m in re.find_iter(text) {
        out.push_str(&text[at..m.start()]);
        out.push_str(rep);
        at = m.end();
    }
    out.push_str(&text[at..]);
    out
}
