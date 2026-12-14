//! linkedom's `parseHTML`: the tree htmlparser2 10 builds (its tokenizer, implied closes and entity
//! decoding), not the HTML5 algorithm. `parse` reads a fragment, wrapped as
//! `<!doctype html><html><head></head><body>{html}</body></html>`; `parse_document` a saved page.
//! Markup htmlparser2 reads leniently (an unknown tag, a stray `<`, a broken entity, a page without
//! its html, head or body) is read the same lenient way here, so every input gives a tree.

use crate::dom::{BODY, Dom};
use crate::entities::{LEGACY, NAMED};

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

/// The tokenizer's special tags read as raw text; `title` and `textarea` decode their entities.
const RAW: &[&str] = &["script", "style", "title", "textarea"];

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

pub fn parse(html: &str) -> Dom {
    run(html, false)
}

/// A saved page: its html, head and body become nodes 0, 1 and 2 (made when the page leaves
/// one out), comments and declarations dropped.
pub fn parse_document(html: &str) -> Dom {
    run(html, true)
}

fn run(html: &str, document: bool) -> Dom {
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
            // `None` from a step: the input ended inside a tag.
            let done = if next.is_ascii_alphabetic() {
                p.flush(&mut text);
                p.i += 1;
                p.open_tag().is_none()
            } else if next == '/' && after.is_ascii_alphabetic() {
                p.flush(&mut text);
                p.i += 2;
                p.close_tag().is_none()
            } else if matches!(next, '!' | '?' | '/') {
                p.flush(&mut text);
                p.declaration();
                false
            } else {
                text.push(c);
                p.i += 1;
                false
            };
            if done {
                break;
            }
        } else if c == '&' {
            let (decoded, used) = entity(&chars[p.i..]);
            text.push_str(&decoded);
            p.i += used;
        } else {
            text.push(c);
            p.i += 1;
        }
    }
    p.flush(&mut text);
    p.dom
}

/// One `&...` in text or an attribute: its text and the characters it took.
fn entity(chars: &[char]) -> (String, usize) {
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
        if end == start {
            return ("&".into(), 1);
        }
        let digits: String = chars[start..end].iter().collect();
        let cp = u32::from_str_radix(&digits, if hex { 16 } else { 10 }).unwrap_or(u32::MAX);
        let used = if at(end) == ';' { end + 1 } else { end };
        return (code_point(cp).to_string(), used);
    }
    let mut end = 1;
    while at(end).is_ascii_alphanumeric() {
        end += 1;
    }
    let name: String = chars[1..end].iter().collect();
    let lookup = |n: &str| {
        NAMED
            .binary_search_by(|(k, _)| (*k).cmp(n))
            .ok()
            .map(|f| NAMED[f].1.to_owned())
    };
    if at(end) == ';'
        && let Some(v) = lookup(&name)
    {
        return (v, end + 1);
    }
    // A legacy name without its semicolon: the longest one that starts the name.
    for n in (2..=name.len()).rev() {
        if LEGACY.contains(&&name[..n])
            && let Some(v) = lookup(&name[..n])
        {
            return (v, n + 1);
        }
    }
    ("&".into(), 1)
}

/// entities' `replaceCodePoint` and `fromCodePoint`.
fn code_point(cp: u32) -> char {
    const C1: [u32; 32] = [
        0x20ac, 0x81, 0x201a, 0x192, 0x201e, 0x2026, 0x2020, 0x2021, 0x2c6, 0x2030, 0x160, 0x2039,
        0x152, 0x8d, 0x17d, 0x8f, 0x90, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014,
        0x2dc, 0x2122, 0x161, 0x203a, 0x153, 0x9d, 0x17e, 0x178,
    ];
    let cp = match cp {
        0x80..=0x9f => C1[(cp - 0x80) as usize],
        _ => cp,
    };
    char::from_u32(cp)
        .filter(|&c| c != '\0')
        .unwrap_or('\u{fffd}')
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
    /// text outside head and body goes to the body when it is more than whitespace.
    fn flush(&mut self, text: &mut String) {
        if text.is_empty() {
            return;
        }
        let parent = match self.current() {
            Some(p) if !(self.document && p == 0) => p,
            _ if text.chars().all(ws) => {
                text.clear();
                return;
            }
            _ => BODY,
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
    }

    /// A doctype, a comment, a processing instruction or a bogus end tag: dropped.
    fn declaration(&mut self) {
        let rest: String = self.chars[self.i..].iter().take(4).collect();
        let end = if rest == "<!--" {
            // `<!-->` and `<!--->` close at once.
            let body = self.i + 4;
            if self.at(body) == Some('>') {
                body + 1
            } else if self.at(body) == Some('-') && self.at(body + 1) == Some('>') {
                body + 2
            } else {
                (body..self.chars.len())
                    .find(|&j| self.chars[j..].starts_with(&['-', '-', '>']))
                    .map_or(self.chars.len(), |j| j + 3)
            }
        } else {
            (self.i..self.chars.len())
                .find(|&j| self.chars[j] == '>')
                .map_or(self.chars.len(), |j| j + 1)
        };
        self.i = end;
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
            // linkedom keeps an attribute's case (React's `srcSet`).
            if attr.is_empty() {
                self.i += 1;
                continue;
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
                        let (decoded, used) = entity(&self.chars[self.i..]);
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
        if !self.open(&name, attrs) {
            return Some(());
        }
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
            let Some(c) = self.at(self.i) else {
                self.flush(&mut text);
                return None;
            };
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
            if c == '&' && matches!(name, "title" | "textarea") {
                let (decoded, used) = entity(&self.chars[self.i..]);
                text.push_str(&decoded);
                self.i += used;
            } else {
                text.push(c);
                self.i += 1;
            }
        }
        self.flush(&mut text);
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

    /// `emitOpenTag` and linkedom's `onopentag`; false when a page's html, head or body tag is one
    /// it already has, or sits where it does not belong, and so opens nothing.
    fn open(&mut self, name: &str, attrs: Vec<(String, String)>) -> bool {
        let closes = implies_close(name);
        while self
            .stack
            .last()
            .is_some_and(|(n, _)| closes.contains(&n.as_str()))
        {
            self.pop();
        }
        let mut parent = self.current();
        // A page's html, head and body are nodes 0, 1 and 2, each opened once where a page has it.
        let fixed = match (self.document, name, parent) {
            (true, "html", None) if !self.seen[0] => Some(0),
            (true, "head", None | Some(0)) if !self.seen[1] && !self.seen[2] => Some(1),
            (true, "body", None | Some(0) | Some(1)) if !self.seen[2] => Some(BODY),
            (true, "html" | "head" | "body", _) => {
                for (n, v) in attrs {
                    let at = [0, 1, BODY][["html", "head", "body"]
                        .iter()
                        .position(|t| *t == name)
                        .unwrap_or(2)];
                    if self.dom.attr(at, &n).is_none() {
                        self.dom.parsed_attr(at, &n, &v);
                    }
                }
                return false;
            }
            (true, _, None | Some(0)) => {
                // Outside head and body: metadata before the body goes to the head, the rest to
                // the body.
                const HEAD: &[&str] = &[
                    "meta", "title", "link", "style", "script", "base", "noscript",
                ];
                parent = Some(if !self.seen[2] && HEAD.contains(&name) {
                    1
                } else {
                    BODY
                });
                None
            }
            _ => None,
        };
        let el = match fixed {
            Some(n) => {
                self.seen[n] = true;
                if n == BODY {
                    self.seen[1] = true;
                }
                n
            }
            None => {
                let el = self.dom.element(name);
                self.dom.append(parent.unwrap_or(BODY), el);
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
        true
    }

    fn close_tag(&mut self) -> Option<()> {
        let name = self.name(|c| ws(c) || c == '>').to_ascii_lowercase();
        while self.at(self.i).is_some_and(ws) {
            self.i += 1;
        }
        // htmlparser2 skips whatever else the end tag holds.
        while self.at(self.i)? != '>' {
            self.i += 1;
        }
        self.i += 1;
        if VOID.contains(&name.as_str()) {
            if name == "br" {
                self.open("br", Vec::new());
            }
        } else if let Some(pos) = self.stack.iter().rposition(|(n, _)| *n == name) {
            while self.stack.len() > pos {
                self.pop();
            }
        } else if name == "p" {
            // An end tag with no open p: an empty one, opened and closed.
            self.open("p", Vec::new());
            self.pop();
        }
        Some(())
    }
}
