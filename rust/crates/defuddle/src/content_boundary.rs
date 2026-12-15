//! content-boundary.ts: where the prose body starts, for the steps that only remove what comes
//! before it.

use html_markdown::dom::Dom;

use crate::constants::sel;
use crate::utils::{
    by_tag, class_name, count_words, is_node_before, js_len, normalize_text, re, test, text, trim,
};

fn title_element(d: &Dom, main: usize, title: &str) -> Option<usize> {
    let title = normalize_text(title);
    if title.is_empty() {
        return None;
    }
    sel!("h1, h2")
        .all(d, main)
        .into_iter()
        .find(|&h| normalize_text(&text(d, h)) == title)
}

fn is_prose_block(d: &Dom, el: usize) -> bool {
    let tag = d.tag(el);
    if !matches!(
        tag,
        "p" | "div" | "section" | "article" | "blockquote" | "font"
    ) {
        return false;
    }
    if sel!(r#"aside, nav, header, footer, form, [role="dialog"], [role="alertdialog"]"#)
        .closest(d, el)
        .is_some()
    {
        return false;
    }
    if test(
        re!(r"\b(?:isHidden(?:-[A-Za-z0-9_]+)?|is-hidden)\b"),
        class_name(d, el),
    ) {
        return false;
    }
    if sel!(r#"[role="dialog"], [role="alertdialog"]"#)
        .first(d, el)
        .is_some()
        || sel!("script, style").first(d, el).is_some()
    {
        return false;
    }
    let all = text(d, el);
    let t = trim(&all);
    if t.is_empty() {
        return false;
    }
    let words = count_words(t);
    if words < 7 || !test(re!(r"[.!?]"), t) {
        return false;
    }
    if test(re!(r"^by\s+\S", "i"), t) && words < 15 {
        return false;
    }
    if crate::removals::content_patterns::content_date(t) && words < 20 {
        return false;
    }
    let links: usize = by_tag(d, el, "a")
        .iter()
        .map(|&a| js_len(&text(d, a)))
        .sum();
    if links as f64 > js_len(t) as f64 * 0.7 {
        return false;
    }
    !(tag == "div" && sel!("p").first(d, el).is_none())
}

/// A TreeWalker's `nextNode()` over elements under `root`.
fn next_node(d: &Dom, root: usize, node: usize) -> Option<usize> {
    if let Some(c) = d.element_children(node).first() {
        return Some(*c);
    }
    let mut n = node;
    while n != root {
        if let Some(s) = crate::utils::next_element(d, n) {
            return Some(s);
        }
        n = d.parent(n)?;
    }
    None
}

/// `findContentStart`.
pub fn find_content_start(d: &Dom, main: usize, title: &str) -> Option<usize> {
    let start = title_element(d, main, title);
    let mut node = next_node(d, main, start.unwrap_or(main));
    let mut container = None;
    while let Some(el) = node {
        if is_prose_block(d, el) {
            if matches!(d.tag(el), "p" | "blockquote" | "font") {
                return Some(el);
            }
            container.get_or_insert(el);
        }
        node = next_node(d, main, el);
    }
    if let Some(mut result) = container {
        loop {
            let mut qualifying = d
                .element_children(result)
                .into_iter()
                .filter(|&c| is_prose_block(d, c));
            match (qualifying.next(), qualifying.next()) {
                (Some(only), None) => result = only,
                _ => return Some(result),
            }
        }
    }
    if start.is_some() {
        return find_content_start(d, main, "");
    }
    None
}

/// `isAboveContentStart`.
pub fn is_above(d: &Dom, el: usize, start: Option<usize>) -> bool {
    start.is_some_and(|s| is_node_before(d, el, s))
}
