//! elements/footnotes.ts: \`standardizeFootnotes\` (FootnoteHandler) and Defuddle's
//! \`adoptExternalFootnotes\`. Every footnote, sidenote and citation markup Defuddle 0.19.4 knows
//! becomes \`<sup id="fnref:N"><a href="#fn:N">N</a></sup>\` references and one
//! \`<div id="footnotes"><ol><li class="footnote" id="fn:N">\` list at the end of the content.

use std::collections::BTreeMap;

use html_markdown::dom::Dom;
use html_markdown::js;

use crate::constants::{FOOTNOTE_INLINE_REFERENCES, FOOTNOTE_LIST_SELECTORS, sel};

type R<T> = Result<T, &'static str>;

/// FOOTNOTE_SECTION_RE: \`/^(foot\s*notes?|end\s*notes?|notes?|references?)$/i\`.
pub fn footnote_section(text: &str) -> bool {
    let l = text.to_lowercase();
    let notes = |s: &str| matches!(s, "note" | "notes");
    let spaced = |p: &str| {
        l.strip_prefix(p)
            .is_some_and(|r| notes(r.trim_start_matches(js::is_space)))
    };
    notes(&l) || matches!(l.as_str(), "reference" | "references") || spaced("foot") || spaced("end")
}

/// FOOTNOTE_MARKER_RE \`/^\[?\(?(\d{1,4})\)?\]?$/\`: the digits.
fn marker(t: &str) -> Option<&str> {
    let t = t.strip_prefix('[').unwrap_or(t);
    let t = t.strip_prefix('(').unwrap_or(t);
    let t = t.strip_suffix(']').unwrap_or(t);
    let t = t.strip_suffix(')').unwrap_or(t);
    ((1..=4).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit())).then_some(t)
}

/// BACKREF_SYMBOLS_RE.
fn backref_symbols(t: &str) -> bool {
    !t.is_empty()
        && t.chars()
            .all(|c| "^\u{21A9}\u{21A5}\u{2191}\u{21B5}\u{2934}\u{2935}\u{23CE}".contains(c))
}

fn id(d: &Dom, el: usize) -> String {
    d.attr(el, "id").unwrap_or_default().to_owned()
}

fn trimmed_text(d: &Dom, el: usize) -> String {
    js::trim(&d.text_content(el)).to_owned()
}

fn first_element_child(d: &Dom, el: usize) -> Option<usize> {
    d.element_children(el).first().copied()
}

fn next_element(d: &Dom, el: usize) -> Option<usize> {
    let mut n = d.next_sibling(el);
    while let Some(x) = n {
        if d.is_element(x) {
            return Some(x);
        }
        n = d.next_sibling(x);
    }
    None
}

fn prev_element(d: &Dom, el: usize) -> Option<usize> {
    let mut n = d.prev_sibling(el);
    while let Some(x) = n {
        if d.is_element(x) {
            return Some(x);
        }
        n = d.prev_sibling(x);
    }
    None
}

/// getHrefFragment: the lowercased part after the last '#'.
fn href_fragment(d: &Dom, a: Option<usize>) -> String {
    let href = a.and_then(|a| d.attr(a, "href")).unwrap_or_default();
    href.rsplit('#').next().unwrap_or_default().to_lowercase()
}

/// \`parseInt\` of a whole decimal string, as \`String(n) === text\` requires; \`Err\` past what a
/// double holds exactly.
fn canonical_number(t: &str) -> R<Option<u64>> {
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) || t.starts_with('0') {
        return Ok(None);
    }
    if t.len() > 15 {
        return Err("a footnote number past what this port reads");
    }
    Ok(t.parse().ok())
}

fn heading(d: &Dom, el: usize) -> bool {
    matches!(d.tag(el), "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

/// transferContent: \`target\` emptied, then \`source\`'s children moved into it.
fn transfer(d: &mut Dom, source: usize, target: usize) {
    for c in d.children(target) {
        d.remove(c);
    }
    for c in d.children(source) {
        d.append(target, c);
    }
}

/// trimLeadingWhitespace.
fn trim_leading(d: &mut Dom, parent: usize) {
    if let Some(f) = d.first_child(parent).filter(|&f| d.is_text(f)) {
        let t = d.data(f).trim_start_matches(js::is_space).to_owned();
        d.set_data(f, t);
    }
}

#[derive(Clone)]
struct Note {
    content: usize,
    original_id: String,
    refs: Vec<String>,
}

type Notes = BTreeMap<u64, Note>;

struct State {
    footnotes: Notes,
    processed: Vec<String>,
    count: u64,
}

impl State {
    /// addFootnote.
    fn add(&mut self, id: &str, content: usize, explicit: Option<u64>) {
        if id.is_empty() || self.processed.iter().any(|p| p == id) {
            return;
        }
        let key = explicit.unwrap_or(self.count);
        self.footnotes.insert(
            key,
            Note {
                content,
                original_id: id.to_owned(),
                refs: Vec::new(),
            },
        );
        self.processed.push(id.to_owned());
        match explicit {
            None => self.count += 1,
            Some(n) if n >= self.count => self.count = n + 1,
            _ => {}
        }
    }

    fn has(&self, id: &str) -> bool {
        self.processed.iter().any(|p| p == id)
    }
}

/// mergeFootnotes: \`source\`'s numbers \`target\` lacks.
fn merge(target: &mut Notes, source: Notes) {
    for (n, data) in source {
        target.entry(n).or_insert(data);
    }
}

fn make_ref_id(number: u64, refs: usize) -> String {
    if refs > 0 {
        format!("fnref:{number}-{}", refs + 1)
    } else {
        format!("fnref:{number}")
    }
}

struct Handler {
    pending: Vec<usize>,
}

/// Defuddle's \`adoptExternalFootnotes\`: labeled footnote sections outside the main content move
/// into it.
pub fn adopt_external_footnotes(d: &mut Dom, main: usize) {
    let body = html_markdown::dom::BODY;
    if main == body {
        return;
    }
    for el in sel!("div, section, aside").all(d, body) {
        let class = d.attr(el, "class").unwrap_or_default().to_lowercase();
        if !class.contains("footnote") && !id(d, el).to_lowercase().contains("footnote") {
            continue;
        }
        if d.contains(main, el) || d.contains(el, main) {
            continue;
        }
        let Some(h) = sel!("h1, h2, h3, h4, h5, h6").first(d, el) else {
            continue;
        };
        if !footnote_section(&trimmed_text(d, h)) {
            continue;
        }
        d.append(main, el);
    }
}

/// \`standardizeFootnotes(element)\`.
pub fn standardize_footnotes(d: &mut Dom, element: usize) -> R<()> {
    Handler {
        pending: Vec::new(),
    }
    .standardize(d, element)
}

impl Handler {
    fn create_reference(d: &mut Dom, number: u64, ref_id: &str) -> usize {
        let sup = d.element("sup");
        d.set_attr(sup, "id", ref_id);
        let a = d.element("a");
        d.set_attr(a, "href", &format!("#fn:{number}"));
        d.set_text_content(a, &number.to_string());
        d.append(sup, a);
        sup
    }

    fn is_backref_link(d: &Dom, el: usize) -> bool {
        if d.tag(el) != "a" {
            return false;
        }
        let t: String = trimmed_text(d, el)
            .chars()
            .filter(|&c| c != '\u{FE0E}' && c != '\u{FE0F}')
            .collect();
        backref_symbols(&t)
            || d.has_class(el, "footnote-backref")
            || d.attr(el, "href")
                .unwrap_or_default()
                .starts_with("#cite_ref-")
    }

    fn remove_backrefs(d: &mut Dom, el: usize) {
        for a in d.select(el, &["a"]) {
            if Self::is_backref_link(d, a) {
                let parent = d
                    .parent(a)
                    .filter(|&p| d.tag(p) == "sup" && d.element_children(p).len() == 1);
                match parent {
                    Some(p) => d.remove(p),
                    None => d.remove(a),
                }
            }
        }
        while let Some(f) = d.first_child(el).filter(|&f| d.is_text(f)) {
            let t = d.data(f);
            if !t.is_empty()
                && t.chars().all(|c| js::is_space(c) || "^,.;".contains(c))
                && t.contains('^')
            {
                d.remove(f);
            } else {
                break;
            }
        }
        while let Some(l) = d.last_child(el).filter(|&l| d.is_text(l)) {
            if d.data(l).chars().all(js::is_space) {
                d.remove(l);
            } else {
                break;
            }
        }
    }

    /// createFootnoteItem.
    fn create_item(d: &mut Dom, number: u64, content: usize, refs: &[String]) -> usize {
        let item = d.element("li");
        d.set_attr(item, "class", "footnote");
        d.set_attr(item, "id", &format!("fn:{number}"));
        let children = d.element_children(content);
        let has_p = children.iter().any(|&c| d.tag(c) == "p");
        let has_block = children
            .iter()
            .any(|&c| html_markdown::standardize::BLOCK_LEVEL.contains(&d.tag(c)));
        if !has_p && !has_block {
            let p = d.element("p");
            transfer(d, content, p);
            Self::remove_backrefs(d, p);
            d.append(item, p);
        } else if !has_p {
            for c in children {
                if Self::is_backref_link(d, c) {
                    continue;
                }
                let copy = d.clone_node(c);
                Self::remove_backrefs(d, copy);
                d.append(item, copy);
            }
        } else {
            for c in children {
                if Self::is_backref_link(d, c) {
                    continue;
                }
                if d.tag(c) == "p" {
                    if trimmed_text(d, c).is_empty() && sel!("img, br").first(d, c).is_none() {
                        continue;
                    }
                    let p = d.element("p");
                    transfer(d, c, p);
                    Self::remove_backrefs(d, p);
                    d.append(item, p);
                } else {
                    let copy = d.clone_node(c);
                    Self::remove_backrefs(d, copy);
                    d.append(item, copy);
                }
            }
        }
        let last = sel!("p:last-of-type").first(d, item).unwrap_or(item);
        for (i, r) in refs.iter().enumerate() {
            let a = d.element("a");
            d.set_attr(a, "href", &format!("#{r}"));
            d.set_attr(a, "title", "return to article");
            d.set_attr(a, "class", "footnote-backref");
            let text = if i < refs.len() - 1 {
                "\u{21A9} "
            } else {
                "\u{21A9}"
            };
            d.set_text_content(a, text);
            d.append(last, a);
        }
        item
    }

    fn collect_footnotes(&mut self, d: &mut Dom, element: usize) -> R<Notes> {
        let mut state = State {
            footnotes: Notes::new(),
            processed: Vec::new(),
            count: 1,
        };
        for list in sel!(FOOTNOTE_LIST_SELECTORS).all(d, element) {
            if sel!("div.footnotes-footer").matches(d, list) {
                for div in sel!("div.footnote-footer").all(d, list) {
                    let i = id(d, div);
                    let Some(n) = i
                        .strip_prefix("footnote-")
                        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                    else {
                        continue;
                    };
                    let n = n.to_owned();
                    if state.has(&n) {
                        continue;
                    }
                    let clone = d.clone_node(div);
                    if let Some(a) = sel!("a").first(d, clone) {
                        d.remove(a);
                    }
                    let content = d.element("div");
                    reparsed_inner(d, clone, content)?;
                    state.add(&n, content, None);
                }
                continue;
            }
            if sel!("div.footnote-definition").matches(d, list)
                && !d
                    .parent(list)
                    .is_some_and(|p| sel!("div.footnote-definitions").matches(d, p))
            {
                let i = id(d, list).to_lowercase();
                let clone = d.clone_node(list);
                if let Some(l) = sel!("sup.footnote-definition-label").first(d, clone) {
                    d.remove(l);
                }
                state.add(&i, clone, None);
                continue;
            }
            if sel!("div.footnote-definitions").matches(d, list) {
                for def in sel!("div.footnote-definition").all(d, list) {
                    let sup = sel!("sup[id]").first(d, def);
                    let body = sel!(".footnote-body").first(d, def);
                    let (Some(sup), Some(body)) = (sup, body) else {
                        continue;
                    };
                    let i = id(d, sup).to_lowercase();
                    let copy = d.clone_node(body);
                    state.add(&i, copy, None);
                }
                if let Some(p) = d
                    .parent(list)
                    .filter(|&p| p != element && d.has_class(p, "footnotes"))
                {
                    self.pending.push(p);
                }
                continue;
            }
            if sel!("ol.easy-footnotes-wrapper").matches(d, list) {
                for li in sel!("li.easy-footnote-single").all(d, list) {
                    let Some(span) = sel!(r#"span[id^="easy-footnote-bottom-"]"#).first(d, li)
                    else {
                        continue;
                    };
                    let i = id(d, span).to_lowercase();
                    let clone = d.clone_node(li);
                    if let Some(s) = sel!(r#"span[id^="easy-footnote-bottom-"]"#).first(d, clone) {
                        d.remove(s);
                    }
                    if let Some(a) = sel!("a.easy-footnote-to-top").first(d, clone) {
                        d.remove(a);
                    }
                    state.add(&i, clone, None);
                }
                self.pending
                    .extend(sel!("span.easy-footnote-margin-adjust").all(d, element));
                continue;
            }
            if sel!("div.footnotes-segment").matches(d, list) {
                for h in sel!("h5.footnote-body-heading").all(d, list) {
                    let i = sel!("a[id]")
                        .first(d, h)
                        .map(|a| id(d, a))
                        .unwrap_or_default()
                        .to_lowercase();
                    if i.is_empty() {
                        continue;
                    }
                    let content = d.element("div");
                    let mut s = next_element(d, h);
                    while let Some(x) = s
                        .filter(|&x| !(d.tag(x) == "h5" && d.has_class(x, "footnote-body-heading")))
                    {
                        if !trimmed_text(d, x).is_empty() || sel!("img, br").first(d, x).is_some() {
                            let copy = d.clone_node(x);
                            d.append(content, copy);
                        }
                        s = next_element(d, x);
                    }
                    state.add(&i, content, None);
                }
                self.pending.push(list);
                continue;
            }
            if sel!(r#"div.footnote[data-component-name="FootnoteToDOM"]"#).matches(d, list) {
                let anchor = sel!("a.footnote-number").first(d, list);
                let content = sel!(".footnote-content").first(d, list);
                if let (Some(a), Some(c)) = (anchor, content) {
                    let i = id(d, a).replacen("footnote-", "", 1).to_lowercase();
                    state.add(&i, c, None);
                }
                continue;
            }
            for li in sel!(r#"li, div[role="listitem"]"#).all(d, list) {
                let (i, content) = list_item_id_and_content(d, li);
                state.add(&i, content.unwrap_or(li), None);
            }
        }
        type Fallback = fn(&mut Handler, &mut Dom, usize, &mut State) -> R<()>;
        let fallbacks: [Fallback; 8] = [
            Handler::data_type,
            Handler::generic_id,
            Handler::word_export,
            Handler::google_docs,
            Handler::labeled_section,
            Handler::loose,
            Handler::class_footnote,
            Handler::br_separated,
        ];
        for f in fallbacks {
            if state.count > 1 {
                break;
            }
            f(self, d, element, &mut state)?;
        }
        Ok(state.footnotes)
    }

    /// tryDataTypeFootnotes.
    fn data_type(&mut self, d: &mut Dom, element: usize, state: &mut State) -> R<()> {
        for def in sel!(r#"p[data-type="footnote"][id]"#).all(d, element) {
            let i = id(d, def).to_lowercase();
            if i.is_empty() {
                continue;
            }
            let content = d.element("div");
            let clone = d.clone_node(def);
            if let Some(m) = first_element_child(d, clone)
                && d.tag(m) == "sup"
                && sel!(r##"a[href*="#"]"##).first(d, m).is_some()
            {
                d.remove(m);
                trim_leading(d, clone);
            }
            d.append(content, clone);
            state.add(&i, content, None);
            self.pending.push(def);
        }
        Ok(())
    }

    fn child_anchor_id(d: &Dom, el: usize) -> String {
        sel!("a[id], a[name]")
            .first(d, el)
            .map(|a| {
                let i = id(d, a);
                if i.is_empty() {
                    d.attr(a, "name").unwrap_or_default().to_owned()
                } else {
                    i
                }
            })
            .unwrap_or_default()
            .to_lowercase()
    }

    fn matching_elements(d: &Dom, container: usize, frags: &[String]) -> Vec<(usize, String)> {
        let mut out: Vec<(usize, String)> = Vec::new();
        for el in sel!("li, p, div").all(d, container) {
            let own = id(d, el);
            let mut i = String::new();
            if !own.is_empty() && frags.contains(&own.to_lowercase()) {
                i = own.to_lowercase();
            } else if own.is_empty() {
                let a = Self::child_anchor_id(d, el);
                if !a.is_empty() && frags.contains(&a) {
                    i = a;
                }
            }
            if !i.is_empty() && !out.iter().any(|(_, x)| *x == i) {
                out.push((el, i));
            }
        }
        out
    }

    /// tryGenericIdDetection.
    fn generic_id(&mut self, d: &mut Dom, element: usize, state: &mut State) -> R<()> {
        let mut candidates: Vec<(String, Vec<usize>)> = Vec::new();
        for a in sel!(r##"a[href*="#"]"##).all(d, element) {
            let frag = href_fragment(d, Some(a));
            if frag.is_empty() || marker(&trimmed_text(d, a)).is_none() {
                continue;
            }
            match candidates.iter_mut().find(|(f, _)| *f == frag) {
                Some((_, v)) => v.push(a),
                None => candidates.push((frag, vec![a])),
            }
        }
        if candidates.len() < 2 {
            return Ok(());
        }
        let frags: Vec<String> = candidates.iter().map(|(f, _)| f.clone()).collect();
        let mut best = None;
        let mut best_count = 0;
        for c in sel!("div, section, aside, footer, ol, ul").all(d, element) {
            let n = Self::matching_elements(d, c, &frags).len();
            if n >= 2 && n >= best_count {
                best_count = n;
                best = Some(c);
            }
        }
        let Some(container) = best else {
            return Ok(());
        };
        let ordered = Self::matching_elements(d, container, &frags);
        let (mut total, mut matched) = (0usize, 0usize);
        for (frag, anchors) in &candidates {
            if anchors.iter().any(|&a| d.contains(container, a)) {
                continue;
            }
            total += 1;
            if ordered.iter().any(|(_, i)| i == frag) {
                matched += 1;
            }
        }
        let keep = matched >= 2.max(total.saturating_mul(3).div_ceil(4));
        for (el, i) in ordered {
            if state.has(&i) {
                continue;
            }
            let content = d.element("div");
            let clone = d.clone_node(el);
            if let Some(a) = d
                .descendants(clone)
                .into_iter()
                .find(|&x| d.tag(x) == "a" && d.attr(x, "id") == Some(i.as_str()))
            {
                let t = trimmed_text(d, a);
                // `/^\d+[.)]*\s*$/` on the trimmed text.
                let rest = t.trim_start_matches(|c: char| c.is_ascii_digit());
                let numeric = rest.len() < t.len() && rest.chars().all(|c| c == '.' || c == ')');
                if t.is_empty() || numeric {
                    d.remove(a);
                }
            }
            if let Some(a) = sel!("a[name]").first(d, clone)
                && d.attr(a, "name").unwrap_or_default().to_lowercase() == i
            {
                d.remove(a);
            }
            if let Some(f) = d.first_child(clone).filter(|&f| d.is_text(f)) {
                let t = d.data(f);
                let digits = t.bytes().take_while(u8::is_ascii_digit).count();
                let t = if digits > 0 && t[digits..].starts_with('.') {
                    t[digits + 1..].trim_start_matches(js::is_space)
                } else {
                    t
                };
                let t = t.trim_start_matches(js::is_space).to_owned();
                d.set_data(f, t);
            }
            if d.tag(clone) == "li" {
                transfer(d, clone, content);
            } else {
                d.append(content, clone);
            }
            let mut s = next_element(d, el);
            while let Some(x) = s.filter(|&x| id(d, x).is_empty()) {
                let a = Self::child_anchor_id(d, x);
                if !a.is_empty() && frags.contains(&a) {
                    break;
                }
                let copy = d.clone_node(x);
                d.append(content, copy);
                s = next_element(d, x);
            }
            state.add(&i, content, None);
        }
        if keep {
            self.pending.push(container);
        }
        Ok(())
    }

    /// tryWordExport.
    fn word_export(&mut self, d: &mut Dom, element: usize, state: &mut State) -> R<()> {
        let backrefs = sel!(r##"a[href*="#_ftnref"]"##).all(d, element);
        if backrefs.len() < 2 {
            return Ok(());
        }
        let mut pairs = Vec::new();
        for a in backrefs {
            let f = href_fragment(d, Some(a));
            if let Some(n) = f
                .strip_prefix("_ftnref")
                .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            {
                if n.len() > 15 {
                    return Err("a footnote number past what this port reads");
                }
                pairs.push((n.parse::<u64>().unwrap_or(0), a));
            }
        }
        pairs.sort_by_key(|p| p.0);
        for (num, a) in pairs {
            let original = format!("_ftn{num}");
            if state.has(&original) {
                continue;
            }
            let mut c = d.parent(a);
            while let Some(x) = c.filter(|&x| x != element) {
                if matches!(d.tag(x), "p" | "div" | "li") {
                    break;
                }
                c = d.parent(x);
            }
            let Some(container) = c.filter(|&x| x != element) else {
                continue;
            };
            let clone = d.clone_node(container);
            if let Some(b) = sel!(r#"a[href*="_ftnref"]"#).first(d, clone) {
                match sel!("sup").closest(d, b) {
                    Some(s) => d.remove(s),
                    None => d.remove(b),
                }
            }
            let content = d.element("div");
            d.append(content, clone);
            state.add(&original, content, Some(num));
            self.pending.push(container);
        }
        Ok(())
    }

    /// tryGoogleDocs.
    fn google_docs(&mut self, d: &mut Dom, element: usize, state: &mut State) -> R<()> {
        let mut pairs = Vec::new();
        for p in sel!(r#"p[id^="ftnt"]"#).all(d, element) {
            let i = id(d, p);
            if let Some(n) = i
                .strip_prefix("ftnt")
                .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            {
                if n.len() > 15 {
                    return Err("a footnote number past what this port reads");
                }
                pairs.push((n.parse::<u64>().unwrap_or(0), p));
            }
        }
        if pairs.len() < 2 {
            return Ok(());
        }
        pairs.sort_by_key(|p| p.0);
        for &(num, el) in &pairs {
            let original = format!("ftnt{num}");
            if state.has(&original) {
                continue;
            }
            let clone = d.clone_node(el);
            if let Some(a) = sel!(r##"a[href*="#ftnt_ref"]"##).first(d, clone) {
                d.remove(a);
            }
            let content = d.element("div");
            d.append(content, clone);
            state.add(&original, content, Some(num));
            self.pending.push(el);
            if let Some(p) = d
                .parent(el)
                .filter(|&p| p != element && d.tag(p) == "div" && d.element_children(p).len() == 1)
            {
                self.pending.push(p);
            }
        }
        let first = pairs[0].1;
        let scan = d
            .parent(first)
            .filter(|&p| p != element && d.tag(p) == "div")
            .unwrap_or(first);
        if let Some(prev) = prev_element(d, scan)
            .filter(|&p| heading(d, p) && footnote_section(&trimmed_text(d, p)))
        {
            self.pending.push(prev);
        }
        Ok(())
    }

    /// tryLooseFootnotes.
    fn loose(&mut self, d: &mut Dom, element: usize, state: &mut State) -> R<()> {
        let Some((paragraphs, to_remove)) = self.loose_paragraphs(d, element)? else {
            return Ok(());
        };
        for (i, &(num, def)) in paragraphs.iter().enumerate() {
            let next_def = paragraphs.get(i + 1).map(|p| p.1);
            let content = strip_marker_and_wrap(d, def);
            let mut s = next_element(d, def);
            while let Some(x) = s.filter(|&x| Some(x) != next_def && to_remove.contains(&x)) {
                let copy = d.clone_node(x);
                d.append(content, copy);
                s = next_element(d, x);
            }
            state.add(&num.to_string(), content, None);
        }
        self.pending.extend(to_remove);
        Ok(())
    }

    /// tryClassFootnote.
    fn class_footnote(&mut self, d: &mut Dom, element: usize, state: &mut State) -> R<()> {
        let mut found = Vec::new();
        for p in sel!("p.footnote").all(d, element) {
            if let Some(n) = parse_footnote_num(d, p)? {
                found.push((n, p));
            }
        }
        for &(n, p) in &found {
            let content = strip_marker_and_wrap(d, p);
            state.add(&n.to_string(), content, None);
        }
        self.pending.extend(found.iter().map(|p| p.1));
        Ok(())
    }

    /// tryLabeledSection.
    fn labeled_section(&mut self, d: &mut Dom, element: usize, state: &mut State) -> R<()> {
        for c in sel!("div, section, aside").all(d, element) {
            let class = d.attr(c, "class").unwrap_or_default().to_lowercase();
            if !class.contains("footnote") && !id(d, c).to_lowercase().contains("footnote") {
                continue;
            }
            let Some(h) = sel!("h1, h2, h3, h4, h5, h6").first(d, c) else {
                continue;
            };
            if !footnote_section(&trimmed_text(d, h)) {
                continue;
            }
            if !self.section_paragraphs(d, c, state)? && !section_list(d, c, state) {
                continue;
            }
            self.pending.push(c);
            break;
        }
        Ok(())
    }

    /// collectSectionParagraphs.
    fn section_paragraphs(&mut self, d: &mut Dom, container: usize, state: &mut State) -> R<bool> {
        let mut paragraphs = Vec::new();
        for p in sel!("p").all(d, container) {
            if let Some(n) = parse_footnote_num(d, p)? {
                paragraphs.push((n, p));
            }
        }
        if paragraphs.is_empty() {
            return Ok(false);
        }
        let set: Vec<usize> = paragraphs.iter().map(|p| p.1).collect();
        for &(num, def) in &paragraphs {
            let content = strip_marker_and_wrap(d, def);
            let mut s = next_element(d, def);
            while let Some(x) = s.filter(|x| !set.contains(x)) {
                if !trimmed_text(d, x).is_empty() {
                    let copy = d.clone_node(x);
                    d.append(content, copy);
                }
                self.pending.push(x);
                s = next_element(d, x);
            }
            state.add(&num.to_string(), content, None);
            self.pending.push(def);
        }
        Ok(true)
    }

    /// tryBrSeparatedFootnotes.
    fn br_separated(&mut self, d: &mut Dom, element: usize, state: &mut State) -> R<()> {
        let mut linked: Vec<String> = Vec::new();
        for a in sel!(r##"a[href^="#"]"##).all(d, element) {
            if marker(&trimmed_text(d, a)).is_some() {
                let f = href_fragment(d, Some(a));
                if !f.is_empty() && !linked.contains(&f) {
                    linked.push(f);
                }
            }
        }
        if linked.len() < 2 {
            return Ok(());
        }
        for block in sel!("p, div").all(d, element) {
            if sel!("br").first(d, block).is_none() {
                continue;
            }
            let mut defs = Vec::new();
            for nodes in split_on_breaks(d, block) {
                let Some(anchor) = leading_anchor(d, &nodes) else {
                    continue;
                };
                let name = d
                    .attr(anchor, "name")
                    .filter(|n| !n.is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| id(d, anchor))
                    .to_lowercase();
                if name.is_empty() || !linked.contains(&name) {
                    continue;
                }
                defs.push((
                    name,
                    nodes
                        .into_iter()
                        .filter(|&n| n != anchor)
                        .collect::<Vec<_>>(),
                ));
            }
            if defs.len() < 2 {
                continue;
            }
            for (i, nodes) in defs {
                let content = d.element("div");
                for n in nodes {
                    let copy = d.clone_node(n);
                    d.append(content, copy);
                }
                Self::remove_backrefs(d, content);
                trim_leading(d, content);
                state.add(&i, content, None);
            }
            self.pending.push(block);
            if let Some(prev) = prev_element(d, block).filter(|&p| d.tag(p) == "hr") {
                self.pending.push(prev);
            }
            return Ok(());
        }
        Ok(())
    }

    /// findLooseFootnoteParagraphs.
    #[allow(clippy::type_complexity)]
    fn loose_paragraphs(
        &self,
        d: &Dom,
        element: usize,
    ) -> R<Option<(Vec<(u64, usize)>, Vec<usize>)>> {
        let all_ps = sel!("p").all(d, element);
        let container = all_ps.last().and_then(|&p| d.parent(p)).unwrap_or(element);
        let children = d.element_children(container);
        if let Some(i) = children.iter().rposition(|&c| d.tag(c) == "hr") {
            let mut paragraphs = Vec::new();
            for &c in &children[i + 1..] {
                if let Some(n) = parse_footnote_num(d, c)? {
                    paragraphs.push((n, c));
                }
            }
            if paragraphs.len() >= 2 && cross_validate(d, element, &paragraphs)? {
                return Ok(Some((paragraphs, children[i..].to_vec())));
            }
        }
        let mut trailing = Vec::new();
        let mut first_idx = None;
        for (i, &c) in children.iter().enumerate().rev() {
            match d.tag(c) {
                "p" => match parse_footnote_num(d, c)? {
                    Some(n) => {
                        trailing.insert(0, (n, c));
                        first_idx = Some(i);
                    }
                    None => break,
                },
                "ul" | "ol" | "blockquote" => {}
                _ => break,
            }
        }
        if trailing.len() >= 2 && cross_validate(d, element, &trailing)? {
            let mut to_remove = children[first_idx.unwrap_or(0)..].to_vec();
            if let Some(prev) = prev_element(d, trailing[0].1)
                && heading(d, prev)
                && footnote_section(&trimmed_text(d, prev))
            {
                to_remove.insert(0, prev);
            }
            return Ok(Some((trailing, to_remove)));
        }
        let mut scattered = Vec::new();
        for &p in &all_ps[all_ps.len() / 2..] {
            if let Some(n) = parse_footnote_num(d, p)? {
                scattered.push((n, p));
            }
        }
        if scattered.len() >= 2 && cross_validate(d, element, &scattered)? {
            let els = scattered.iter().map(|p| p.1).collect();
            return Ok(Some((scattered, els)));
        }
        Ok(None)
    }

    /// collectInlineSidenotes.
    fn inline_sidenotes(d: &mut Dom, element: usize) -> Notes {
        let mut notes = Notes::new();
        let containers =
            sel!("span.footnote-container, span.sidenote-container, span.inline-footnote")
                .all(d, element);
        if containers.is_empty() {
            let footrefs = sel!("label.footref").all(d, element);
            if !footrefs.is_empty() {
                let mut count = 1u64;
                for label in footrefs {
                    let mut s = next_element(d, label);
                    if let Some(x) =
                        s.filter(|&x| d.tag(x) == "input" && d.has_class(x, "footref-toggle"))
                    {
                        s = next_element(d, x);
                    }
                    let Some(side) =
                        s.filter(|&x| d.tag(x) == "span" && d.has_class(x, "sidenote"))
                    else {
                        continue;
                    };
                    let content = d.clone_node(side);
                    if let Some(sup) = sel!("sup").first(d, content)
                        && d.first_child(content) == Some(sup)
                    {
                        d.remove(sup);
                    }
                    let r = format!("fnref:{count}");
                    notes.insert(
                        count,
                        Note {
                            content,
                            original_id: count.to_string(),
                            refs: vec![r.clone()],
                        },
                    );
                    let reference = Self::create_reference(d, count, &r);
                    if let Some(x) = next_element(d, label)
                        .filter(|&x| d.tag(x) == "input" && d.has_class(x, "footref-toggle"))
                    {
                        d.remove(x);
                    }
                    d.remove(side);
                    d.replace_with(label, &[reference]);
                    count += 1;
                }
                for footer in sel!("footer").all(d, element) {
                    if sel!(".footdef").first(d, footer).is_some() {
                        d.remove(footer);
                    }
                }
                return notes;
            }
            for s in sel!("span.sidenote").all(d, element) {
                d.remove(s);
            }
            return notes;
        }
        let mut count = 1u64;
        for c in containers {
            let Some(content) =
                sel!("span.footnote, span.sidenote, span.footnoteContent").first(d, c)
            else {
                continue;
            };
            let content = d.clone_node(content);
            let r = format!("fnref:{count}");
            notes.insert(
                count,
                Note {
                    content,
                    original_id: count.to_string(),
                    refs: vec![r.clone()],
                },
            );
            let reference = Self::create_reference(d, count, &r);
            d.replace_with(c, &[reference]);
            count += 1;
        }
        notes
    }

    /// collectSidenotesColumn.
    fn sidenotes_column(d: &mut Dom, element: usize) -> R<Notes> {
        let mut notes = Notes::new();
        let mut columns = sel!(".sidenotes-column").all(d, element);
        let mut ancestor = d.parent(element);
        let mut i = 0;
        while columns.is_empty() && i < 3 {
            let Some(a) = ancestor else { break };
            columns = d
                .element_children(a)
                .into_iter()
                .filter(|&c| d.has_class(c, "sidenotes-column"))
                .collect();
            ancestor = d.parent(a);
            i += 1;
        }
        let mut count = 1u64;
        for column in columns {
            for side in sel!(".sidenote[id]").all(d, column) {
                let i = id(d, side);
                if i.is_empty() {
                    continue;
                }
                let num: String = sel!(".sidenote__id")
                    .first(d, side)
                    .map(|s| d.text_content(s))
                    .unwrap_or_default()
                    .chars()
                    .filter(char::is_ascii_digit)
                    .collect();
                let number = if num.is_empty() {
                    count
                } else {
                    if num.len() > 15 {
                        return Err("a footnote number past what this port reads");
                    }
                    num.parse().unwrap_or(0)
                };
                let content = d.element("div");
                for n in d.children(side) {
                    if d.is_element(n)
                        && ["sidenote__id", "sidenote__label", "sn-backref"]
                            .iter()
                            .any(|c| d.has_class(n, c))
                    {
                        continue;
                    }
                    let copy = d.clone_node(n);
                    d.append(content, copy);
                }
                Self::remove_backrefs(d, content);
                notes.insert(
                    number,
                    Note {
                        content,
                        original_id: i.to_lowercase(),
                        refs: Vec::new(),
                    },
                );
                count += 1;
            }
            d.remove(column);
        }
        Ok(notes)
    }

    /// collectAsideFootnotes.
    fn aside_footnotes(d: &mut Dom, element: usize) -> R<Notes> {
        let mut notes = Notes::new();
        for ol in sel!("aside > ol[start]").all(d, element) {
            let Some(aside) = d.parent(ol) else { continue };
            let start = d.attr(ol, "start").unwrap_or_default();
            let Some(number) = parse_int(start)? else {
                continue;
            };
            if number < 1 {
                continue;
            }
            let items = sel!("li").all(d, ol);
            if items.is_empty() {
                continue;
            }
            let content = d.element("div");
            if items.len() == 1 {
                let copy = d.clone_node(items[0]);
                transfer(d, copy, content);
            } else {
                for li in items {
                    let p = d.element("p");
                    let copy = d.clone_node(li);
                    transfer(d, copy, p);
                    d.append(content, p);
                }
            }
            notes.insert(
                number as u64,
                Note {
                    content,
                    original_id: number.to_string(),
                    refs: Vec::new(),
                },
            );
            d.remove(aside);
        }
        Ok(notes)
    }

    /// collectHiddenAsideFootnotes.
    fn hidden_aside_footnotes(d: &mut Dom, element: usize) -> Notes {
        let mut notes = Notes::new();
        let refs = sel!("span[data-definition]").all(d, element);
        if refs.is_empty() {
            return notes;
        }
        let mut asides: Vec<(String, usize)> = Vec::new();
        for a in sel!("aside[id]").all(d, element) {
            let i = id(d, a);
            match asides.iter_mut().find(|(k, _)| *k == i) {
                Some(e) => e.1 = a,
                None => asides.push((i, a)),
            }
        }
        let mut count = 1u64;
        for r in refs {
            let def = d.attr(r, "data-definition").unwrap_or_default().to_owned();
            if def.is_empty() {
                continue;
            }
            let Some(&(_, aside)) = asides.iter().find(|(k, _)| *k == def) else {
                continue;
            };
            let content = d.element("div");
            transfer(d, aside, content);
            d.remove(aside);
            let ref_id = format!("fnref:{count}");
            notes.insert(
                count,
                Note {
                    content,
                    original_id: def.to_lowercase(),
                    refs: vec![ref_id.clone()],
                },
            );
            let reference = Self::create_reference(d, count, &ref_id);
            d.replace_with(r, &[reference]);
            count += 1;
        }
        notes
    }

    /// findOuterFootnoteContainer.
    fn outer_container(d: &Dom, el: usize) -> usize {
        let mut current = el;
        let mut parent = d.parent(el);
        while let Some(p) = parent {
            let tag = d.tag(p);
            if tag != "span" && tag != "sup" {
                break;
            }
            if tag == "span"
                && d.children(p).into_iter().any(|c| {
                    c != current
                        && ((d.is_text(c) && !js::trim(d.data(c)).is_empty())
                            || (d.is_element(c) && d.tag(c) != "sup"))
                })
            {
                break;
            }
            current = p;
            parent = d.parent(p);
        }
        current
    }

    /// replaceContainerPreservingText.
    fn replace_preserving_text(d: &mut Dom, container: usize, reference: usize) {
        let mut direct = String::new();
        let mut has_elements = false;
        for c in d.children(container) {
            if d.is_text(c) {
                direct.push_str(d.data(c));
            } else {
                has_elements = true;
            }
        }
        let direct = js::trim(&direct).to_owned();
        if !direct.is_empty() && has_elements {
            let t = d.text(&direct);
            d.replace_with(container, &[t, reference]);
        } else {
            d.replace_with(container, &[reference]);
        }
    }

    /// The footnote id an inline reference names (INLINE_REF_EXTRACTORS, then the href).
    fn inline_ref_id(d: &Dom, el: usize) -> String {
        let el_id = id(d, el);
        let extracted = if sel!("sup.footnoteref").matches(d, el) {
            Some(
                sel!(r#"a[id^="footnoteref-"]"#)
                    .first(d, el)
                    .map(|a| id(d, a))
                    .and_then(|i| {
                        i.strip_prefix("footnoteref-")
                            .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                            .map(str::to_owned)
                    })
                    .unwrap_or_default(),
            )
        } else if sel!(r#"a[id^="ref-link"]"#).matches(d, el) {
            Some(trimmed_text(d, el))
        } else if sel!(r#"a[role="doc-biblioref"]"#).matches(d, el) {
            let rid = d.attr(el, "data-xml-rid").unwrap_or_default();
            if !rid.is_empty() {
                Some(rid.to_owned())
            } else {
                let href = d.attr(el, "href").unwrap_or_default();
                Some(if href.starts_with("#core-R") {
                    href.replacen("#core-", "", 1)
                } else {
                    String::new()
                })
            }
        } else if sel!("a.footnote-anchor, span.footnote-hovercard-target a").matches(d, el) {
            Some(el_id.replacen("footnote-anchor-", "", 1).to_lowercase())
        } else if sel!("sup.reference").matches(d, el) {
            let mut found = String::new();
            for a in sel!("a").all(d, el) {
                let href = d.attr(a, "href").unwrap_or_default();
                let last = href.rsplit('/').next().unwrap_or_default();
                let at = [last.find("cite_note-"), last.find("cite_ref-")]
                    .into_iter()
                    .flatten()
                    .min();
                if let Some(at) = at {
                    let key = if last[at..].starts_with("cite_note-") {
                        10
                    } else {
                        9
                    };
                    let rest = &last[at + key..];
                    if !rest.is_empty() {
                        found = rest.to_lowercase();
                    }
                }
            }
            Some(found)
        } else if sel!(r#"sup[id^="fnref:"], span[id^="fnref:"]"#).matches(d, el) {
            Some(el_id.replacen("fnref:", "", 1).to_lowercase())
        } else if sel!(r#"sup[id^="fnr"]"#).matches(d, el) {
            Some(el_id.replacen("fnr", "", 1).to_lowercase())
        } else if sel!("sup.footnote-reference").matches(d, el) {
            Some(href_fragment(d, sel!(r##"a[href^="#"]"##).first(d, el)))
        } else if sel!("span.footnote-reference").matches(d, el) {
            let attr = d.attr(el, "data-footnote-id").unwrap_or_default();
            Some(if !attr.is_empty() {
                attr.to_owned()
            } else if el_id.starts_with("fnref") {
                el_id.replacen("fnref", "", 1).to_lowercase()
            } else {
                String::new()
            })
        } else if sel!("span.footnote-link").matches(d, el) {
            Some(
                d.attr(el, "data-footnote-id")
                    .unwrap_or_default()
                    .to_owned(),
            )
        } else if sel!("a.citation").matches(d, el) {
            Some(trimmed_text(d, el))
        } else if sel!(r#"a[id^="fnref"]"#).matches(d, el) {
            Some(el_id.replacen("fnref", "", 1).to_lowercase())
        } else if sel!(r#"a[data-type="noteref"]"#).matches(d, el) {
            Some(href_fragment(d, Some(el)))
        } else {
            None
        };
        match extracted {
            Some(i) if !i.is_empty() => i,
            _ => {
                let href = d.attr(el, "href").unwrap_or_default();
                href.strip_prefix('#').unwrap_or(href).to_lowercase()
            }
        }
    }

    fn standardize(mut self, d: &mut Dom, element: usize) -> R<()> {
        let sidenotes = Self::inline_sidenotes(d, element);
        let mut notes = Self::hidden_aside_footnotes(d, element);
        let collected = self.collect_footnotes(d, element)?;
        merge(&mut notes, collected);
        let column = Self::sidenotes_column(d, element)?;
        merge(&mut notes, column);
        let asides = Self::aside_footnotes(d, element)?;
        merge(&mut notes, asides);
        if notes
            .keys()
            .chain(sidenotes.keys())
            .any(|&n| n >= u32::MAX as u64)
        {
            return Err("a footnote number past an array index");
        }
        let inline = sel!(FOOTNOTE_INLINE_REFERENCES).all(d, element);
        let by_original = |notes: &Notes, key: &str| -> Option<u64> {
            notes
                .iter()
                .filter(|(_, v)| v.original_id.to_lowercase() == key)
                .map(|(&k, _)| k)
                .last()
        };
        let mut sup_groups: Vec<(usize, Vec<(u64, String)>)> = Vec::new();
        for el in inline {
            if d.parent(el).is_none() || trimmed_text(d, el).is_empty() {
                continue;
            }
            if sel!("cite.ltx_cite").matches(d, el) {
                let mut refs = Vec::new();
                for a in sel!("a").all(d, el) {
                    let Some(href) = d.attr(a, "href") else {
                        continue;
                    };
                    let last = href.rsplit('/').next().unwrap_or_default();
                    let Some(at) = last.find("bib.bib") else {
                        continue;
                    };
                    let digits: String = last[at + 7..]
                        .chars()
                        .take_while(char::is_ascii_digit)
                        .collect();
                    if digits.is_empty() {
                        continue;
                    }
                    let Some(n) = by_original(&notes, &digits) else {
                        continue;
                    };
                    let note = notes.get_mut(&n).expect("note");
                    let r = make_ref_id(n, note.refs.len());
                    note.refs.push(r.clone());
                    refs.push(Self::create_reference(d, n, &r));
                }
                if !refs.is_empty() {
                    let container = Self::outer_container(d, el);
                    let mut nodes = Vec::new();
                    for (i, r) in refs.into_iter().enumerate() {
                        if i > 0 {
                            nodes.push(d.text(" "));
                        }
                        nodes.push(r);
                    }
                    d.replace_with(container, &nodes);
                }
                continue;
            }
            let fid = Self::inline_ref_id(d, el);
            if fid.is_empty() {
                continue;
            }
            let Some(n) = by_original(&notes, &fid.to_lowercase()) else {
                continue;
            };
            let container = Self::outer_container(d, el);
            let is_sup = d.tag(container) == "sup";
            if is_sup
                && sup_groups
                    .iter()
                    .any(|(c, rs)| *c == container && rs.iter().any(|r| r.0 == n))
            {
                continue;
            }
            let note = notes.get_mut(&n).expect("note");
            let r = make_ref_id(n, note.refs.len());
            note.refs.push(r.clone());
            if is_sup {
                match sup_groups.iter_mut().find(|(c, _)| *c == container) {
                    Some((_, rs)) => rs.push((n, r)),
                    None => sup_groups.push((container, vec![(n, r)])),
                }
            } else {
                let reference = Self::create_reference(d, n, &r);
                Self::replace_preserving_text(d, container, reference);
            }
        }
        let unmatched: Vec<u64> = notes
            .iter()
            .filter(|(_, v)| v.refs.is_empty())
            .map(|(&k, _)| k)
            .collect();
        if !unmatched.is_empty() {
            let by_id = |notes: &Notes, key: &str| {
                unmatched
                    .iter()
                    .copied()
                    .filter(|k| notes[k].original_id == key)
                    .last()
            };
            let pending = self.pending.clone();
            let inside = |d: &Dom, el: usize| {
                sel!(r#"[id^="fnref:"]"#).closest(d, el).is_some()
                    || sel!("#footnotes").closest(d, el).is_some()
                    || pending.iter().any(|&g| d.contains(g, el))
            };
            for link in sel!(r##"a[href*="#"]"##).all(d, element) {
                if d.parent(link).is_none() || inside(d, link) {
                    continue;
                }
                let frag = href_fragment(d, Some(link));
                if frag.is_empty() {
                    continue;
                }
                let Some(n) = by_id(&notes, &frag) else {
                    continue;
                };
                if marker(&trimmed_text(d, link)).is_none() {
                    continue;
                }
                self.assign(d, &mut notes, link, n);
            }
            if notes.values().any(|v| v.refs.is_empty()) {
                for el in sel!("sup, span.footnote-ref").all(d, element) {
                    if d.parent(el).is_none()
                        || id(d, el).starts_with("fnref:")
                        || sel!("#footnotes").closest(d, el).is_some()
                    {
                        continue;
                    }
                    let t = trimmed_text(d, el);
                    let Some(m) = marker(&t) else { continue };
                    let entry = unmatched
                        .iter()
                        .copied()
                        .find(|k| k.to_string() == m)
                        .or_else(|| by_id(&notes, m));
                    let Some(n) = entry else { continue };
                    if !notes[&n].refs.is_empty() {
                        continue;
                    }
                    self.assign(d, &mut notes, el, n);
                }
            }
        }
        for (container, refs) in sup_groups {
            let nodes: Vec<usize> = refs
                .iter()
                .map(|(n, r)| Self::create_reference(d, *n, r))
                .collect();
            d.replace_with(container, &nodes);
        }
        let list = d.element("div");
        d.set_attr(list, "id", "footnotes");
        let ol = d.element("ol");
        let mut all = sidenotes;
        for (k, v) in notes {
            all.insert(k, v);
        }
        for (n, data) in all {
            let item = Self::create_item(d, n, data.content, &data.refs);
            d.append(ol, item);
        }
        for l in sel!(FOOTNOTE_LIST_SELECTORS).all(d, element) {
            d.remove(l);
        }
        for el in self.pending {
            if d.parent(el).is_some() {
                d.remove(el);
            }
        }
        html_markdown::standardize::remove_orphaned_dividers(d, element);
        if !d.children(ol).is_empty() {
            d.append(list, ol);
            d.append(element, list);
        }
        Ok(())
    }

    /// assignRef.
    fn assign(&self, d: &mut Dom, notes: &mut Notes, el: usize, n: u64) {
        let note = notes.get_mut(&n).expect("note");
        let r = make_ref_id(n, note.refs.len());
        note.refs.push(r.clone());
        let container = Self::outer_container(d, el);
        let reference = Self::create_reference(d, n, &r);
        Self::replace_preserving_text(d, container, reference);
    }
}

/// extractListItemIdAndContent.
fn list_item_id_and_content(d: &Dom, li: usize) -> (String, Option<usize>) {
    if let Some(c) = sel!(".citations").first(d, li)
        && id(d, c).to_lowercase().starts_with('r')
    {
        return (
            id(d, c).to_lowercase(),
            sel!(".citation-content").first(d, c),
        );
    }
    let raw = id(d, li).to_lowercase();
    for prefix in ["bib.bib", "fn:", "fn"] {
        if let Some(rest) = raw.strip_prefix(prefix) {
            return (rest.to_owned(), Some(li));
        }
    }
    if let Some(c) = d.attr(li, "data-counter") {
        return (c.strip_suffix('.').unwrap_or(c).to_lowercase(), Some(li));
    }
    let last = raw.rsplit('/').next().unwrap_or_default();
    let id = match last.find("cite_note-") {
        Some(at) if at + 10 < last.len() => last[at + 10..].to_owned(),
        _ => raw.clone(),
    };
    (id, Some(li))
}

/// collectSectionList.
fn section_list(d: &mut Dom, container: usize, state: &mut State) -> bool {
    let Some(list) = sel!("ol").first(d, container) else {
        return false;
    };
    let items: Vec<usize> = d
        .element_children(list)
        .into_iter()
        .filter(|&c| d.tag(c) == "li")
        .collect();
    if items.is_empty() {
        return false;
    }
    for (i, li) in items.into_iter().enumerate() {
        let own = id(d, li).to_lowercase();
        let key = if own.is_empty() {
            (i + 1).to_string()
        } else {
            own
        };
        let copy = d.clone_node(li);
        state.add(&key, copy, None);
    }
    true
}

fn is_bold_wrapped_sup(d: &Dom, el: usize) -> bool {
    matches!(d.tag(el), "b" | "strong")
        && d.first_child(el).is_some()
        && d.first_child(el) == first_element_child(d, el)
        && first_element_child(d, el).is_some_and(|c| d.tag(c) == "sup")
}

/// stripMarkerAndWrap.
fn strip_marker_and_wrap(d: &mut Dom, el: usize) -> usize {
    let content = d.element("div");
    let clone = d.clone_node(el);
    if let Some(m) = first_element_child(d, clone) {
        if is_bold_wrapped_sup(d, m) {
            if let Some(s) = first_element_child(d, m) {
                d.remove(s);
            }
            trim_leading(d, m);
        } else {
            d.remove(m);
            trim_leading(d, clone);
        }
    }
    d.append(content, clone);
    content
}

/// parseFootnoteNum.
fn parse_footnote_num(d: &Dom, el: usize) -> R<Option<u64>> {
    let Some(first) = first_element_child(d, el) else {
        return Ok(None);
    };
    if d.first_child(el) != Some(first) {
        return Ok(None);
    }
    let (first, tag) = if is_bold_wrapped_sup(d, first) {
        (first_element_child(d, first).expect("sup"), "sup")
    } else {
        (first, d.tag(first))
    };
    if tag != "sup" && tag != "strong" {
        return Ok(None);
    }
    canonical_number(&trimmed_text(d, first))
}

/// crossValidate.
fn cross_validate(d: &Dom, element: usize, paragraphs: &[(u64, usize)]) -> R<bool> {
    let mut matched: Vec<u64> = Vec::new();
    for sup in sel!("sup").all(d, element) {
        if paragraphs.iter().any(|&(_, p)| d.contains(p, sup)) || sel!("a").first(d, sup).is_some()
        {
            continue;
        }
        if let Some(n) = canonical_number(&trimmed_text(d, sup))?
            && paragraphs.iter().any(|p| p.0 == n)
            && !matched.contains(&n)
        {
            matched.push(n);
        }
    }
    Ok(matched.len() >= 2)
}

/// \`parseInt(s, 10)\` for an ol start: \`None\` for NaN.
fn parse_int(s: &str) -> R<Option<i64>> {
    let t = s.trim_start_matches(js::is_space);
    let (neg, rest) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return Ok(None);
    }
    if digits.len() > 15 {
        return Err("a footnote number past what this port reads");
    }
    let v: i64 = digits.parse().unwrap_or(0);
    Ok(Some(if neg { -v } else { v }))
}

/// splitOnBreaks.
fn split_on_breaks(d: &Dom, block: usize) -> Vec<Vec<usize>> {
    let mut segments = Vec::new();
    let mut current = Vec::new();
    for n in d.children(block) {
        if d.tag(n) == "br" {
            if !current.is_empty() {
                segments.push(std::mem::take(&mut current));
            }
        } else {
            current.push(n);
        }
    }
    if !current.is_empty() {
        segments.push(current);
    }
    segments
}

/// leadingAnchor.
fn leading_anchor(d: &Dom, nodes: &[usize]) -> Option<usize> {
    for &n in nodes {
        if d.is_text(n) {
            if !js::trim(d.data(n)).is_empty() {
                return None;
            }
            continue;
        }
        if d.tag(n) != "a" {
            return None;
        }
        return (d.attr(n, "name").is_some() || !id(d, n).is_empty()).then_some(n);
    }
    None
}

/// Wikidot's \`parseHTML(serializeHTML(clone).replace(/^\s*\.\s*/, '').trim())\` into \`target\`:
/// the same edits on the tree, which the reparse then merges.
fn reparsed_inner(d: &mut Dom, clone: usize, target: usize) -> R<()> {
    // JavaScript's \s, less the no-break space the serializer writes as an entity.
    let ws = |c: char| js::is_space(c) && c != '\u{a0}';
    if let Some(f) = d.first_child(clone).filter(|&f| d.is_text(f)) {
        let t = d.data(f).trim_start_matches(ws);
        let t = match t.strip_prefix('.') {
            Some(r) => r.trim_start_matches(ws),
            None => d.data(f).trim_start_matches(ws),
        };
        let t = t.to_owned();
        d.set_data(f, t);
    }
    // A leading element: \`.trim()\` only acts on text, and a leading tag starts with '<'.
    if let Some(l) = d.last_child(clone).filter(|&l| d.is_text(l)) {
        let t = d.data(l).trim_end_matches(ws).to_owned();
        d.set_data(l, t);
    }
    d.normalize(clone);
    if d.children(clone)
        .iter()
        .any(|&c| d.is_element(c) && !html_markdown::parse::vouched_tag(d.tag(c)))
    {
        return Err("footnote markup whose reparse this port does not vouch for");
    }
    for c in d.children(clone) {
        d.append(target, c);
    }
    Ok(())
}
