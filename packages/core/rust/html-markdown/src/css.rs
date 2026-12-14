//! css-select over linkedom: `querySelectorAll`, `querySelector`, `matches` and `closest` for the
//! selectors Defuddle writes. `parse` is `None` for syntax outside them (pseudo-classes other than
//! :not, :has, :scope and :last-of-type, namespaces, escapes), which callers name as not vouched for.

use crate::dom::Dom;

/// A selector Defuddle writes, parsed once.
macro_rules! sel {
    ($s:expr) => {{
        static SEL: std::sync::OnceLock<crate::css::Selector> = std::sync::OnceLock::new();
        SEL.get_or_init(|| crate::css::parse($s).expect("a supported selector"))
    }};
}
pub(crate) use sel;

/// A selector list.
#[derive(Clone, Debug)]
pub struct Selector(Vec<Complex>);

/// Compounds joined by combinators, the subject last.
#[derive(Clone, Debug)]
struct Complex(Vec<(Comb, Compound)>);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Comb {
    /// The first compound, or one relative to :has's scope.
    None,
    Descendant,
    Child,
    Next,
    Later,
}

#[derive(Clone, Debug, Default)]
struct Compound {
    tag: Option<String>,
    simple: Vec<Simple>,
}

#[derive(Clone, Debug)]
enum Simple {
    Attr {
        name: String,
        op: Op,
        value: String,
        icase: bool,
    },
    Not(Selector),
    /// Relative selectors: the first compound's combinator is to the scope.
    Has(Vec<Complex>),
    Scope,
    LastOfType,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Op {
    Exists,
    Equals,
    Prefix,
    Suffix,
    Contains,
    Word,
    Dash,
}

/// css-select's attributes compared without case in HTML when the selector names no flag.
const CASELESS: &[&str] = &[
    "accept",
    "accept-charset",
    "align",
    "alink",
    "axis",
    "bgcolor",
    "charset",
    "checked",
    "clear",
    "codetype",
    "color",
    "compact",
    "declare",
    "defer",
    "dir",
    "direction",
    "disabled",
    "enctype",
    "face",
    "frame",
    "hreflang",
    "http-equiv",
    "lang",
    "language",
    "link",
    "media",
    "method",
    "multiple",
    "nohref",
    "noresize",
    "noshade",
    "nowrap",
    "readonly",
    "rel",
    "rev",
    "rules",
    "scope",
    "scrolling",
    "selected",
    "shape",
    "target",
    "text",
    "type",
    "valign",
    "valuetype",
    "vlink",
];

struct Reader<'a> {
    s: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn spaces(&mut self) -> bool {
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_whitespace()) {
            self.i += 1;
        }
        self.i > start
    }

    fn ident(&mut self) -> Option<String> {
        let start = self.i;
        while self
            .peek()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_' || c >= 0x80)
        {
            self.i += 1;
        }
        (self.i > start).then(|| String::from_utf8_lossy(&self.s[start..self.i]).into_owned())
    }

    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn list(&mut self, relative: bool) -> Option<Vec<Complex>> {
        let mut out = Vec::new();
        loop {
            self.spaces();
            out.push(self.complex(relative)?);
            self.spaces();
            if !self.eat(b',') {
                return Some(out);
            }
        }
    }

    fn complex(&mut self, relative: bool) -> Option<Complex> {
        let mut parts = Vec::new();
        let mut comb = if relative {
            Comb::Descendant
        } else {
            Comb::None
        };
        if relative {
            self.spaces();
            if let Some(c) = self.combinator() {
                comb = c;
                self.spaces();
            }
        }
        loop {
            let compound = self.compound()?;
            parts.push((comb, compound));
            let spaced = self.spaces();
            match self.peek() {
                None | Some(b',') | Some(b')') => return Some(Complex(parts)),
                _ => {}
            }
            comb = match self.combinator() {
                Some(c) => {
                    self.spaces();
                    c
                }
                None if spaced => Comb::Descendant,
                None => return None,
            };
        }
    }

    fn combinator(&mut self) -> Option<Comb> {
        let c = match self.peek()? {
            b'>' => Comb::Child,
            b'+' => Comb::Next,
            b'~' => Comb::Later,
            _ => return None,
        };
        self.i += 1;
        Some(c)
    }

    fn compound(&mut self) -> Option<Compound> {
        let mut c = Compound::default();
        if self.eat(b'*') {
        } else if let Some(t) = self.ident() {
            c.tag = Some(t.to_ascii_lowercase());
        }
        loop {
            match self.peek() {
                Some(b'#') => {
                    self.i += 1;
                    let value = self.ident()?;
                    c.simple.push(Simple::Attr {
                        name: "id".into(),
                        op: Op::Equals,
                        value,
                        icase: false,
                    });
                }
                Some(b'.') => {
                    self.i += 1;
                    let value = self.ident()?;
                    c.simple.push(Simple::Attr {
                        name: "class".into(),
                        op: Op::Word,
                        value,
                        icase: false,
                    });
                }
                Some(b'[') => {
                    self.i += 1;
                    c.simple.push(self.attribute()?);
                }
                Some(b':') => {
                    self.i += 1;
                    let name = self.ident()?.to_ascii_lowercase();
                    let simple = match name.as_str() {
                        "not" | "has" => {
                            if !self.eat(b'(') {
                                return None;
                            }
                            let list = self.list(name == "has")?;
                            self.spaces();
                            if !self.eat(b')') {
                                return None;
                            }
                            if name == "has" {
                                Simple::Has(list)
                            } else {
                                Simple::Not(Selector(list))
                            }
                        }
                        "scope" => Simple::Scope,
                        "last-of-type" => Simple::LastOfType,
                        _ => return None,
                    };
                    c.simple.push(simple);
                }
                _ => break,
            }
        }
        (c.tag.is_some()
            || !c.simple.is_empty()
            || self.s.get(self.i.wrapping_sub(1)) == Some(&b'*'))
        .then_some(c)
    }

    fn attribute(&mut self) -> Option<Simple> {
        self.spaces();
        let name = self.ident()?.to_ascii_lowercase();
        self.spaces();
        let op = match self.peek()? {
            b']' => {
                self.i += 1;
                return Some(Simple::Attr {
                    name,
                    op: Op::Exists,
                    value: String::new(),
                    icase: false,
                });
            }
            b'=' => Op::Equals,
            b'^' => Op::Prefix,
            b'$' => Op::Suffix,
            b'*' => Op::Contains,
            b'~' => Op::Word,
            b'|' => Op::Dash,
            _ => return None,
        };
        self.i += 1;
        if op != Op::Equals && !self.eat(b'=') {
            return None;
        }
        self.spaces();
        let value = match self.peek()? {
            q @ (b'"' | b'\'') => {
                self.i += 1;
                let start = self.i;
                while self.peek()? != q {
                    if self.peek()? == b'\\' {
                        return None;
                    }
                    self.i += 1;
                }
                let v = String::from_utf8_lossy(&self.s[start..self.i]).into_owned();
                self.i += 1;
                v
            }
            _ => self.ident()?,
        };
        self.spaces();
        let mut icase = CASELESS.contains(&name.as_str());
        if self.eat(b'i') || self.eat(b'I') {
            icase = true;
            self.spaces();
        } else if self.eat(b's') || self.eat(b'S') {
            icase = false;
            self.spaces();
        }
        self.eat(b']').then_some(Simple::Attr {
            name,
            op,
            value,
            icase,
        })
    }
}

pub fn parse(selector: &str) -> Option<Selector> {
    let mut r = Reader {
        s: selector.as_bytes(),
        i: 0,
    };
    let list = r.list(false)?;
    r.spaces();
    (r.i == r.s.len()).then_some(Selector(list))
}

fn attr_matches(d: &Dom, el: usize, name: &str, op: Op, value: &str, icase: bool) -> bool {
    let Some(actual) = d.attr(el, name) else {
        return false;
    };
    let (a, v) = if icase {
        (actual.to_lowercase(), value.to_lowercase())
    } else {
        (actual.to_owned(), value.to_owned())
    };
    match op {
        Op::Exists => true,
        Op::Equals => a == v,
        Op::Prefix => !v.is_empty() && a.starts_with(&v),
        Op::Suffix => !v.is_empty() && a.ends_with(&v),
        Op::Contains => !v.is_empty() && a.contains(&v),
        Op::Word => {
            !v.is_empty()
                && !v.contains([' ', '\t', '\n', '\r', '\u{c}'])
                && a.split([' ', '\t', '\n', '\r', '\u{c}']).any(|w| w == v)
        }
        Op::Dash => a == v || a.starts_with(&format!("{v}-")),
    }
}

fn compound_matches(d: &Dom, el: usize, c: &Compound, scope: Option<usize>) -> bool {
    if !d.is_element(el) {
        return false;
    }
    if c.tag.as_deref().is_some_and(|t| t != d.tag(el)) {
        return false;
    }
    c.simple.iter().all(|s| match s {
        Simple::Attr {
            name,
            op,
            value,
            icase,
        } => attr_matches(d, el, name, *op, value, *icase),
        Simple::Not(sel) => !sel.0.iter().any(|x| complex_matches(d, el, x, scope)),
        Simple::Has(list) => list.iter().any(|x| has(d, el, x)),
        Simple::Scope => scope == Some(el),
        Simple::LastOfType => {
            let tag = d.tag(el);
            let mut n = d.next_sibling(el);
            while let Some(s) = n {
                if d.is_element(s) && d.tag(s) == tag {
                    return false;
                }
                n = d.next_sibling(s);
            }
            true
        }
    })
}

fn prev_element(d: &Dom, el: usize) -> Option<usize> {
    let mut n = d.prev_sibling(el);
    while let Some(s) = n {
        if d.is_element(s) {
            return Some(s);
        }
        n = d.prev_sibling(s);
    }
    None
}

/// Does `el` match parts[..=at], right to left?
fn matches_at(
    d: &Dom,
    el: usize,
    parts: &[(Comb, Compound)],
    at: usize,
    scope: Option<usize>,
) -> bool {
    let (comb, compound) = &parts[at];
    if !compound_matches(d, el, compound, scope) {
        return false;
    }
    if at == 0 {
        return true;
    }
    match comb {
        Comb::None => true,
        Comb::Child => d
            .parent(el)
            .is_some_and(|p| d.is_element(p) && matches_at(d, p, parts, at - 1, scope)),
        Comb::Descendant => {
            let mut p = d.parent(el);
            while let Some(x) = p {
                if d.is_element(x) && matches_at(d, x, parts, at - 1, scope) {
                    return true;
                }
                p = d.parent(x);
            }
            false
        }
        Comb::Next => prev_element(d, el).is_some_and(|s| matches_at(d, s, parts, at - 1, scope)),
        Comb::Later => {
            let mut s = prev_element(d, el);
            while let Some(x) = s {
                if matches_at(d, x, parts, at - 1, scope) {
                    return true;
                }
                s = prev_element(d, x);
            }
            false
        }
    }
}

fn complex_matches(d: &Dom, el: usize, c: &Complex, scope: Option<usize>) -> bool {
    matches_at(d, el, &c.0, c.0.len() - 1, scope)
}

/// `:has(relative)`: some element in reach of `scope` through the first combinator matches.
fn has(d: &Dom, scope: usize, rel: &Complex) -> bool {
    let first = rel.0[0].0;
    let pool: Vec<usize> = match first {
        Comb::Next | Comb::Later => {
            let mut v = Vec::new();
            let mut n = d.next_sibling(scope);
            while let Some(s) = n {
                if d.is_element(s) {
                    v.push(s);
                }
                n = d.next_sibling(s);
            }
            v
        }
        _ => d
            .descendants(scope)
            .into_iter()
            .filter(|&n| d.is_element(n))
            .collect(),
    };
    pool.into_iter()
        .any(|el| complex_matches(d, el, rel, Some(scope)) && anchored(d, el, rel, scope))
}

/// The leftmost compound of a relative selector stands in its relation to the scope: checked by
/// matching again with a :scope compound in front.
fn anchored(d: &Dom, el: usize, rel: &Complex, scope: usize) -> bool {
    let mut parts = vec![(
        Comb::None,
        Compound {
            tag: None,
            simple: vec![Simple::Scope],
        },
    )];
    parts.extend(rel.0.iter().cloned());
    matches_at(d, el, &parts, parts.len() - 1, Some(scope))
}

impl Selector {
    /// `el.matches(selector)`.
    pub fn matches(&self, d: &Dom, el: usize) -> bool {
        self.0.iter().any(|c| complex_matches(d, el, c, None))
    }

    /// `root.querySelectorAll(selector)`: descendants in document order, `:scope` being `root`.
    pub fn all(&self, d: &Dom, root: usize) -> Vec<usize> {
        d.descendants(root)
            .into_iter()
            .filter(|&n| {
                d.is_element(n) && self.0.iter().any(|c| complex_matches(d, n, c, Some(root)))
            })
            .collect()
    }

    /// `root.querySelector(selector)`.
    pub fn first(&self, d: &Dom, root: usize) -> Option<usize> {
        d.descendants(root).into_iter().find(|&n| {
            d.is_element(n) && self.0.iter().any(|c| complex_matches(d, n, c, Some(root)))
        })
    }

    /// `el.closest(selector)`, `el` itself first.
    pub fn closest(&self, d: &Dom, el: usize) -> Option<usize> {
        let mut n = Some(el);
        while let Some(x) = n {
            if d.is_element(x) && self.matches(d, x) {
                return Some(x);
            }
            n = d.parent(x);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn matches_what_defuddle_writes() {
        let d = crate::parse::parse(
            r#"<div class="Ad-x post"><p>a</p><p>b</p></div><span id="ad-1">x</span><a rel="Author" href="/p">y</a>"#,
        );
        let body = crate::dom::BODY;
        let n = |s: &str| parse(s).unwrap().all(&d, body).len();
        assert_eq!(n("div:has(p + p)"), 1);
        assert_eq!(n("div:not(:has(p + p))"), 0);
        assert_eq!(n(r#"[class^="ad-" i]"#), 1);
        assert_eq!(n(r#"[class^="ad-"]"#), 0);
        assert_eq!(n(r#"[id^="ad-" i], .post > p"#), 3);
        assert_eq!(n(r#"a[rel~="author"]"#), 1);
        assert_eq!(n(":scope > span"), 1);
        assert_eq!(n("p:last-of-type"), 1);
        assert!(parse("p:nth-child(2)").is_none());
    }
}
