//! linkedom's `parseHTML`: the tree htmlparser2 10 builds (its tokenizer, implied closes and entity
//! decoding), not the HTML5 algorithm. `parse` reads a fragment, wrapped as
//! `<!doctype html><html><head></head><body>{html}</body></html>`; `parse_document` a saved page.
//! `None` for any markup this port does not vouch for: in a fragment a tag or attribute outside the
//! lists, a comment or declaration; in either a raw `<` that opens no tag, a control character, or
//! an entity whose decoding depends on legacy rules.

use crate::dom::{BODY, Dom};
use crate::entities::{LEGACY, NAMED};

/// The tags the converter vouches for.
const TAGS: &[&str] = &[
    "a",
    "article",
    "b",
    "blockquote",
    "body",
    "br",
    "code",
    "col",
    "colgroup",
    "del",
    "div",
    "em",
    "figcaption",
    "figure",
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
    "main",
    "math",
    "mfrac",
    "mi",
    "ol",
    "p",
    "pre",
    "s",
    "section",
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

/// A tag the converter vouches for.
pub fn vouched_tag(tag: &str) -> bool {
    TAGS.contains(&tag)
}

/// htmlparser2's `voidElements`.
pub const VOID: &[&str] = &[
    "area", "base", "basefont", "br", "col", "command", "embed", "frame", "hr", "image", "img",
    "input", "isindex", "keygen", "link", "meta", "param", "source", "track", "wbr",
];

/// htmlparser2's `openImpliesClose`.
fn implies_close(name: &str) -> &'static [&'static str] {
    const FORM: &[&str] = &[
        "input", "option", "optgroup", "select", "button", "datalist", "textarea",
    ];
    match name {
        "tr" => &["tr", "th", "td"],
        "th" => &["th"],
        "td" => &["thead", "th", "td"],
        "body" => &["head", "link", "script"],
        "li" => &["li"],
        "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "address" | "article" | "aside"
        | "blockquote" | "details" | "div" | "dl" | "fieldset" | "figcaption" | "figure"
        | "footer" | "form" | "header" | "hr" | "main" | "nav" | "ol" | "pre" | "section"
        | "table" | "ul" => &["p"],
        "select" | "input" | "output" | "button" | "datalist" | "textarea" => FORM,
        "option" => &["option"],
        "optgroup" => &["optgroup", "option"],
        "dd" | "dt" => &["dd", "dt"],
        "rt" | "rp" => &["rt", "rp"],
        "tbody" | "tfoot" => &["thead", "tbody"],
        _ => &[],
    }
}

/// htmlparser2's `foreignContextElements` and `htmlIntegrationElements`.
const FOREIGN: &[&str] = &["math", "svg"];
const INTEGRATION: &[&str] = &[
    "mi",
    "mo",
    "mn",
    "ms",
    "mtext",
    "annotation-xml",
    "foreignobject",
    "desc",
    "title",
];

/// The tokenizer's special tags read as raw text; `title` decodes its entities.
const RAW: &[&str] = &["script", "style", "title"];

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
    /// A saved page rather than a fragment.
    document: bool,
    /// htmlparser2's `foreignContext`, the innermost last: in svg or math, `/>` closes.
    foreign: Vec<bool>,
    /// A page's html, head and body opened.
    seen: [bool; 3],
}

pub fn parse(html: &str) -> Option<Dom> {
    run(html, false)
}

/// A saved page: `<html>`, `<head>` and `<body>` written out, which become nodes 0, 1 and 2,
/// with only whitespace around them. Comments and a leading doctype are dropped.
pub fn parse_document(html: &str) -> Option<Dom> {
    run(html, true)
}

fn run(html: &str, document: bool) -> Option<Dom> {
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
        stack: if document {
            Vec::new()
        } else {
            vec![("html".into(), 0), ("body".into(), BODY)]
        },
        document,
        foreign: Vec::new(),
        seen: [false; 3],
    };
    let mut text = String::new();
    while p.i < chars.len() {
        let c = chars[p.i];
        if c == '<' {
            let next = chars.get(p.i + 1).copied().unwrap_or(' ');
            let after = chars.get(p.i + 2).copied().unwrap_or(' ');
            if next.is_ascii_alphabetic() {
                p.flush(&mut text)?;
                p.i += 1;
                p.open_tag()?;
            } else if next == '/' && after.is_ascii_alphabetic() {
                p.flush(&mut text)?;
                p.i += 2;
                p.close_tag()?;
            } else if document && next == '!' {
                p.flush(&mut text)?;
                p.declaration()?;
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
    p.flush(&mut text)?;
    // A page has each of html, head and body written out.
    (!document || p.seen == [true; 3]).then_some(p.dom)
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

    fn current(&self) -> Option<usize> {
        match self.stack.last() {
            Some((_, n)) => Some(*n),
            None if self.document => None,
            None => Some(BODY),
        }
    }

    /// linkedom's `ontext`; adjacent text joined, as Defuddle's `normalize` leaves it. In a page,
    /// text outside head and body is whitespace only, and dropped.
    fn flush(&mut self, text: &mut String) -> Option<()> {
        if text.is_empty() {
            return Some(());
        }
        let parent = match self.current() {
            Some(p) if !(self.document && p == 0) => p,
            _ => {
                if !text.chars().all(ws) {
                    return None;
                }
                text.clear();
                return Some(());
            }
        };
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
        Some(())
    }

    /// `<!doctype ...>` first in a page, or a comment, which is dropped.
    fn declaration(&mut self) -> Option<()> {
        let rest: String = self.chars[self.i..].iter().take(9).collect();
        if rest.eq_ignore_ascii_case("<!doctype") {
            if self.seen[0] {
                return None;
            }
            while self.at(self.i)? != '>' {
                self.i += 1;
            }
            self.i += 1;
            return Some(());
        }
        if !rest.starts_with("<!--") {
            return None;
        }
        // `<!-->` and `<!--->` read apart.
        let body = self.i + 4;
        if matches!(self.at(body), Some('>'))
            || (self.at(body) == Some('-') && self.at(body + 1) == Some('>'))
        {
            return None;
        }
        let mut j = body;
        loop {
            if self.at(j)? == '-' && self.at(j + 1) == Some('-') && self.at(j + 2) == Some('>') {
                self.i = j + 3;
                return Some(());
            }
            j += 1;
        }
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
        let known = if self.document {
            name.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                && !matches!(name.as_str(), "textarea" | "xmp" | "template")
        } else {
            TAGS.contains(&name.as_str())
        };
        if !known {
            return None;
        }
        let mut self_closing = false;
        let mut attrs: Vec<(String, String)> = Vec::new();
        loop {
            let c = self.at(self.i)?;
            if ws(c) {
                self.i += 1;
                continue;
            }
            if c == '/' {
                self.i += 1;
                self_closing = self.at(self.i) == Some('>');
                continue;
            }
            if c == '>' {
                self.i += 1;
                break;
            }
            self_closing = false;
            let attr = self.name(|c| ws(c) || c == '/' || c == '>' || c == '=');
            // linkedom keeps an attribute's case (React's `srcSet`); a fragment's are lower case.
            let char_ok = |c: char| {
                c.is_ascii_lowercase()
                    || c.is_ascii_digit()
                    || c == '-'
                    || c == '_'
                    || (self.document && (c == ':' || c.is_ascii_uppercase()))
            };
            if attr.is_empty()
                || !attr.chars().all(char_ok)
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
        self.open(&name, attrs)?;
        if self_closing && self.foreign.last() == Some(&true) && !VOID.contains(&name.as_str()) {
            // onselfclosingtag in a foreign context: closed at once.
            self.pop();
        } else if self.document && RAW.contains(&name.as_str()) {
            self.raw_text(&name)?;
        }
        Some(())
    }

    /// stateInSpecialTag: text up to `</name` followed by `>` or whitespace, then that end tag.
    fn raw_text(&mut self, name: &str) -> Option<()> {
        let end: Vec<char> = format!("</{name}").chars().collect();
        let mut text = String::new();
        loop {
            let c = self.at(self.i)?;
            if c == '<'
                && self.chars[self.i..]
                    .iter()
                    .zip(&end)
                    .all(|(a, b)| a.to_ascii_lowercase() == *b)
                && self.chars.len() >= self.i + end.len()
                && self
                    .at(self.i + end.len())
                    .is_some_and(|c| c == '>' || ws(c))
            {
                break;
            }
            if c == '&' && name == "title" {
                let (decoded, used) = entity(&self.chars[self.i..])?;
                text.push_str(&decoded);
                self.i += used;
            } else {
                text.push(c);
                self.i += 1;
            }
        }
        self.flush(&mut text)?;
        self.i += 2;
        self.close_tag()
    }

    fn pop(&mut self) {
        if let Some((name, _)) = self.stack.pop()
            && (FOREIGN.contains(&name.as_str()) || INTEGRATION.contains(&name.as_str()))
        {
            self.foreign.pop();
        }
    }

    /// `emitOpenTag` and linkedom's `onopentag`.
    fn open(&mut self, name: &str, attrs: Vec<(String, String)>) -> Option<()> {
        let closes = implies_close(name);
        while self
            .stack
            .last()
            .is_some_and(|(n, _)| closes.contains(&n.as_str()))
        {
            self.pop();
        }
        let parent = self.current();
        // A page's html, head and body are nodes 0, 1 and 2, each opened once where a page has it.
        let fixed = match (self.document, name, parent) {
            (true, "html", None) => Some(0),
            (true, "head", Some(0)) => Some(1),
            (true, "body", Some(0)) => Some(BODY),
            (true, _, None | Some(0)) => return None,
            _ => None,
        };
        let el = match fixed {
            Some(n) if self.seen[n] || (n == BODY && !self.seen[1]) => return None,
            Some(n) => {
                self.seen[n] = true;
                n
            }
            None => {
                let el = self.dom.element(name);
                self.dom.append(parent?, el);
                el
            }
        };
        for (n, v) in attrs {
            self.dom.parsed_attr(el, &n, &v);
        }
        if !VOID.contains(&name) {
            self.stack.push((name.to_owned(), el));
            if FOREIGN.contains(&name) {
                self.foreign.push(true);
            } else if INTEGRATION.contains(&name) {
                self.foreign.push(false);
            }
        }
        Some(())
    }

    fn close_tag(&mut self) -> Option<()> {
        let name = self.name(|c| ws(c) || c == '>').to_ascii_lowercase();
        while self.at(self.i).is_some_and(ws) {
            self.i += 1;
        }
        let known = if self.document {
            name.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        } else {
            TAGS.contains(&name.as_str())
        };
        if self.at(self.i)? != '>' || !known {
            return None;
        }
        self.i += 1;
        if VOID.contains(&name.as_str()) {
            if name == "br" {
                self.open("br", Vec::new())?;
            }
        } else if let Some(pos) = self.stack.iter().rposition(|(n, _)| *n == name) {
            while self.stack.len() > pos {
                self.pop();
            }
        } else if name == "p" {
            // An end tag with no open p: an empty one, opened and closed.
            self.open("p", Vec::new())?;
            self.pop();
        }
        Some(())
    }
}
