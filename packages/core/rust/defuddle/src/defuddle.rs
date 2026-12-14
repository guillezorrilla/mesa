//! defuddle.ts `Defuddle`: the page's metadata, then its main content found and cleaned.

use html_markdown::dom::{BODY, Dom};

use crate::constants::{ENTRY_POINT_ELEMENTS, sel};
use crate::metadata::{MetaTag, Metadata};
use crate::removals::scoring;
use crate::utils::{by_tag, class_name, count_words, id, parse_int, text};

pub struct Defuddle {
    pub doc: Dom,
    pub url: String,
    pub meta_tags: Vec<MetaTag>,
    pub metadata: Metadata,
}

impl Defuddle {
    /// `new Defuddle(parseHTML(html).document, { url })` up to the metadata `parseInternal` reads
    /// first; `Err` names what the port does not vouch for.
    pub fn new(html: &str, url: &str) -> Result<Defuddle, &'static str> {
        let doc = html_markdown::parse::parse_document(html)
            .ok_or("markup linkedom's parse was not ported for")?;
        let domain = crate::url::hostname(url).ok_or("a page URL whose host is not read")?;
        if sel!(r#"script[type="application/ld+json"]"#)
            .first(&doc, 0)
            .is_some()
        {
            return Err("schema.org data, which Defuddle reads for metadata and content");
        }
        crate::extractor_registry::unclaimed(&doc, url, &domain)?;
        let meta_tags = crate::metadata::collect_meta_tags(&doc)?;
        let metadata = crate::metadata::extract(&doc, &meta_tags, url)?;
        Ok(Defuddle {
            doc,
            url: url.to_owned(),
            meta_tags,
            metadata,
        })
    }
}

/// `document.querySelectorAll(selector)`: the html element too.
pub fn select_document(d: &Dom, selector: &html_markdown::css::Selector) -> Vec<usize> {
    let mut out = Vec::new();
    if selector.matches(d, 0) {
        out.push(0);
    }
    out.extend(selector.all(d, 0));
    out
}

/// `findMainContent` over the clone `d`.
pub fn find_main_content(d: &Dom) -> Option<usize> {
    struct Candidate {
        el: usize,
        score: f64,
        index: usize,
    }
    let mut candidates = Vec::new();
    for (index, s) in ENTRY_POINT_ELEMENTS.iter().enumerate() {
        let selector = html_markdown::css::parse(s).expect("an entry point selector");
        for el in select_document(d, &selector) {
            let score =
                ((ENTRY_POINT_ELEMENTS.len() - index) * 40) as f64 + scoring::score_element(d, el);
            candidates.push(Candidate { el, score, index });
        }
    }
    if candidates.is_empty() {
        return find_content_by_scoring(d);
    }
    // Array.prototype.sort is stable.
    candidates.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    if candidates.len() == 1
        && d.tag(candidates[0].el) == "body"
        && let Some(t) = find_table_based_content(d)
    {
        return Some(t);
    }
    let top = &candidates[0];
    let mut best = top;
    for child in &candidates[1..] {
        let words = count_words(&text(d, child.el));
        if child.index < best.index && d.contains(best.el, child.el) && words > 50 {
            let siblings = candidates
                .iter()
                .filter(|c| c.index == child.index && d.contains(top.el, c.el))
                .take(2)
                .count();
            if siblings > 1 {
                continue;
            }
            best = child;
        }
    }
    Some(best.el)
}

/// `findTableBasedContent`.
fn find_table_based_content(d: &Dom) -> Option<usize> {
    let tables = by_tag(d, 0, "table");
    let layout = tables.iter().any(|&t| {
        let class = class_name(d, t).to_lowercase();
        parse_int(d.attr(t, "width").unwrap_or("0")).is_some_and(|w| w > 400.0)
            || d.attr(t, "align") == Some("center")
            || class.contains("content")
            || class.contains("article")
            || by_tag(d, t, "tr").iter().any(|&row| {
                let cells: Vec<usize> = d
                    .element_children(row)
                    .into_iter()
                    .filter(|&c| d.tag(c) == "td")
                    .collect();
                cells.len() >= 2 && cells.iter().any(|&c| d.attr(c, "width").is_some())
            })
    });
    if !layout {
        return None;
    }
    let cells = by_tag(d, 0, "td");
    let best = scoring::find_best_element(d, &cells, 50.0)?;
    if count_words(&text(d, best)) * 2 < count_words(&text(d, BODY)) {
        return None;
    }
    Some(best)
}

/// `findContentByScoring`.
fn find_content_by_scoring(d: &Dom) -> Option<usize> {
    let mut best: Option<(f64, usize)> = None;
    for el in select_document(d, sel!(crate::constants::BLOCK_ELEMENTS_SELECTOR)) {
        let s = scoring::score_element(d, el);
        if s > 0.0 && best.is_none_or(|(b, _)| s > b) {
            best = Some((s, el));
        }
    }
    best.map(|(_, el)| el)
}

/// `getElementSelector`.
pub fn element_selector(d: &Dom, el: usize) -> String {
    let mut parts = Vec::new();
    let mut current = Some(el);
    while let Some(c) = current.filter(|&c| c != 0) {
        let mut s = d.tag(c).to_owned();
        if !id(d, c).is_empty() {
            s.push('#');
            s.push_str(id(d, c));
        } else if !html_markdown::js::trim(class_name(d, c)).is_empty() {
            let safe: Vec<&str> = html_markdown::js::trim(class_name(d, c))
                .split(html_markdown::js::is_space)
                .filter(|x| {
                    !x.is_empty() && !x.contains([':', '[', ']', '(', ')', '#', '>', '~', '+', ','])
                })
                .collect();
            if !safe.is_empty() {
                s.push('.');
                s.push_str(&safe.join("."));
            }
        }
        parts.insert(0, s);
        current = d.parent(c);
    }
    parts.join(" > ")
}
