//! linkedom's `parseHTML` of `<!doctype html><html><head></head><body>{html}</body></html>`: the
//! tree htmlparser2 10 builds (its tokenizer, implied closes and entity decoding), not the HTML5
//! algorithm. `None` for any markup this port does not vouch for: a tag or attribute outside the
//! lists, a comment or declaration, a raw `<` that opens no tag, a control character, or an
//! entity whose decoding depends on legacy rules.

use crate::dom::{BODY, Dom};
use crate::entities::{LEGACY, NAMED};

/// The tags the converter vouches for.
const TAGS: &[&str] = &[
    "a",
    "b",
    "blockquote",
    "br",
    "code",
    "col",
    "colgroup",
    "del",
    "div",
    "em",
    "font",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hr",
    "i",
    "img",
    "input",
    "ins",
    "li",
    "ol",
    "p",
    "pre",
    "s",
    "span",
    "strong",
    "sub",
    "sup",
    "table",
    "tbody",
    "td",
    "th",
    "thead",
    "tr",
    "tt",
    "u",
    "ul",
];

/// htmlparser2's `voidElements` among them.
pub const VOID: &[&str] = &["br", "col", "hr", "img", "input"];

/// htmlparser2's `openImpliesClose` for the tags above.
fn implies_close(name: &str) -> &'static [&'static str] {
    match name {
        "tr" => &["tr", "th", "td"],
        "th" => &["th"],
        "td" => &["thead", "th", "td"],
        "li" => &["li"],
        "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" | "div" | "hr" | "ol"
        | "pre" | "table" | "ul" => &["p"],
        "input" => &["input"],
        "tbody" => &["thead", "tbody"],
        _ => &[],
    }
}

/// htmlparser2's `isWhitespace`.
fn ws(c: char) -> bool {
    matches!(c, ' ' | '\n' | '\t' | '\u{c}' | '\r')
}

struct Parser<'a> {
    chars: &'a [char],
    i: usize,
    dom: Dom,
    /// htmlparser2's stack, the innermost last, with each name's element.
    stack: Vec<(String, usize)>,
}

pub fn parse(html: &str) -> Option<Dom> {
    // CR and NUL read otherwise in Turndown's HTML5 parse; other controls are not vouched for.
    if html
        .chars()
        .any(|c| (c < ' ' && c != '\t' && c != '\n') || c == '\u{7f}')
    {
        return None;
    }
    let chars: Vec<char> = html.chars().collect();
    let mut p = Parser {
        chars: &chars,
        i: 0,
        dom: Dom::new(),
        stack: vec![("html".into(), 0), ("body".into(), BODY)],
    };
    let mut text = String::new();
    while p.i < chars.len() {
        let c = chars[p.i];
        if c == '<' {
            let next = chars.get(p.i + 1).copied().unwrap_or(' ');
            let after = chars.get(p.i + 2).copied().unwrap_or(' ');
            if next.is_ascii_alphabetic() {
                p.flush(&mut text);
                p.i += 1;
                p.open_tag()?;
            } else if next == '/' && after.is_ascii_alphabetic() {
                p.flush(&mut text);
                p.i += 2;
                p.close_tag()?;
            } else {
                return None;
            }
        } else if c == '&' {
            let (decoded, used) = entity(&chars[p.i..])?;
            text.push_str(&decoded);
            p.i += used;
        } else {
            text.push(c);
            p.i += 1;
        }
    }
    p.flush(&mut text);
    Some(p.dom)
}

/// One `&...` in text or an attribute: its text and the characters it took.
fn entity(chars: &[char]) -> Option<(String, usize)> {
    let at = |i: usize| chars.get(i).copied().unwrap_or('\0');
    if at(1) == '#' {
        let hex = matches!(at(2), 'x' | 'X');
        let start = if hex { 3 } else { 2 };
        let mut end = start;
        while if hex {
            at(end).is_ascii_hexdigit()
        } else {
            at(end).is_ascii_digit()
        } {
            end += 1;
        }
        // Without digits, or without its semicolon, its reading is the decoder's to settle.
        if end == start || end - start > 7 || at(end) != ';' {
            return None;
        }
        let digits: String = chars[start..end].iter().collect();
        let cp = u32::from_str_radix(&digits, if hex { 16 } else { 10 }).ok()?;
        return Some((code_point(cp)?.to_string(), end + 1));
    }
    let mut end = 1;
    while at(end).is_ascii_alphanumeric() {
        end += 1;
    }
    if end == 1 {
        return Some(("&".into(), 1));
    }
    let name: String = chars[1..end].iter().collect();
    if at(end) == ';'
        && let Ok(found) = NAMED.binary_search_by(|(n, _)| (*n).cmp(name.as_str()))
    {
        return Some((NAMED[found].1.to_owned(), end + 1));
    }
    if (2..=name.len()).any(|n| LEGACY.contains(&&name[..n])) {
        return None;
    }
    Some(("&".into(), 1))
}

/// entities' `replaceCodePoint` and `fromCodePoint`; `None` for a control character.
fn code_point(cp: u32) -> Option<char> {
    const C1: [u32; 32] = [
        0x20ac, 0x81, 0x201a, 0x192, 0x201e, 0x2026, 0x2020, 0x2021, 0x2c6, 0x2030, 0x160, 0x2039,
        0x152, 0x8d, 0x17d, 0x8f, 0x90, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014,
        0x2dc, 0x2122, 0x161, 0x203a, 0x153, 0x9d, 0x17e, 0x178,
    ];
    let cp = match cp {
        0 => 0xfffd,
        0xd800..=0xdfff => 0xfffd,
        0x110000.. => 0xfffd,
        0x80..=0x9f => C1[(cp - 0x80) as usize],
        _ => cp,
    };
    let c = char::from_u32(cp)?;
    if (c < ' ' && c != '\t' && c != '\n') || ('\u{7f}'..='\u{9f}').contains(&c) {
        return None;
    }
    Some(c)
}

impl Parser<'_> {
    fn at(&self, i: usize) -> Option<char> {
        self.chars.get(i).copied()
    }

    fn current(&self) -> usize {
        self.stack.last().map_or(BODY, |(_, n)| *n)
    }

    /// linkedom's `ontext`; adjacent text joined, as Defuddle's `normalize` leaves it.
    fn flush(&mut self, text: &mut String) {
        if text.is_empty() {
            return;
        }
        let parent = self.current();
        match self.dom.last_child(parent) {
            Some(last) if self.dom.is_text(last) => {
                let joined = format!("{}{}", self.dom.data(last), text);
                self.dom.set_data(last, joined);
            }
            _ => {
                let t = self.dom.text(text);
                self.dom.append(parent, t);
            }
        }
        text.clear();
    }

    fn name(&mut self, end: impl Fn(char) -> bool) -> String {
        let mut name = String::new();
        while let Some(c) = self.at(self.i) {
            if end(c) {
                break;
            }
            name.push(c);
            self.i += 1;
        }
        name
    }

    fn open_tag(&mut self) -> Option<()> {
        let name = self
            .name(|c| ws(c) || c == '/' || c == '>')
            .to_ascii_lowercase();
        if !TAGS.contains(&name.as_str()) {
            return None;
        }
        let mut attrs: Vec<(String, String)> = Vec::new();
        loop {
            let c = self.at(self.i)?;
            if ws(c) || c == '/' {
                self.i += 1;
                continue;
            }
            if c == '>' {
                self.i += 1;
                break;
            }
            let attr = self.name(|c| ws(c) || c == '/' || c == '>' || c == '=');
            if attr.is_empty()
                || !attr
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
                || attr.chars().all(|c| c.is_ascii_digit())
            {
                return None;
            }
            while self.at(self.i).is_some_and(ws) {
                self.i += 1;
            }
            let mut value = String::new();
            if self.at(self.i)? == '=' {
                self.i += 1;
                while self.at(self.i).is_some_and(ws) {
                    self.i += 1;
                }
                let quote = self.at(self.i)?;
                let closes = |c: char| {
                    if quote == '"' || quote == '\'' {
                        c == quote
                    } else {
                        ws(c) || c == '>'
                    }
                };
                if quote == '"' || quote == '\'' {
                    self.i += 1;
                }
                loop {
                    let c = self.at(self.i)?;
                    if closes(c) {
                        break;
                    }
                    if c == '&' {
                        let (decoded, used) = entity(&self.chars[self.i..])?;
                        value.push_str(&decoded);
                        self.i += used;
                    } else {
                        value.push(c);
                        self.i += 1;
                    }
                }
                if quote == '"' || quote == '\'' {
                    self.i += 1;
                }
            }
            // htmlparser2's attribs: the first of a repeated name wins.
            if !attrs.iter().any(|(n, _)| *n == attr) {
                attrs.push((attr, value));
            }
        }
        self.open(&name, attrs);
        Some(())
    }

    /// `emitOpenTag` and linkedom's `onopentag`.
    fn open(&mut self, name: &str, attrs: Vec<(String, String)>) {
        let closes = implies_close(name);
        while self
            .stack
            .last()
            .is_some_and(|(n, _)| closes.contains(&n.as_str()))
        {
            self.stack.pop();
        }
        let el = self.dom.element(name);
        for (n, v) in attrs {
            self.dom.set_attr(el, &n, &v);
        }
        let parent = self.current();
        self.dom.append(parent, el);
        if !VOID.contains(&name) {
            self.stack.push((name.to_owned(), el));
        }
    }

    fn close_tag(&mut self) -> Option<()> {
        let name = self.name(|c| ws(c) || c == '>').to_ascii_lowercase();
        while self.at(self.i).is_some_and(ws) {
            self.i += 1;
        }
        if self.at(self.i)? != '>' || !TAGS.contains(&name.as_str()) {
            return None;
        }
        self.i += 1;
        if VOID.contains(&name.as_str()) {
            if name == "br" {
                self.open("br", Vec::new());
            }
        } else if let Some(pos) = self.stack.iter().rposition(|(n, _)| *n == name) {
            self.stack.truncate(pos);
        } else if name == "p" {
            // An end tag with no open p: an empty one, opened and closed.
            self.open("p", Vec::new());
            self.stack.pop();
        }
        Some(())
    }
}
