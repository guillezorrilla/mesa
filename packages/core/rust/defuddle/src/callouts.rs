//! elements/callouts.ts `standardizeCallouts`: Obsidian's collapsed callouts opened, and GitHub
//! alerts, callout asides, Hugo admonitions and Bootstrap alerts rebuilt as Obsidian's
//! `div.callout[data-callout]`, which the Markdown converter's callout rule reads.

use html_markdown::dom::Dom;

use crate::constants::sel;
use crate::utils::{re, replace_all, trimmed_text};

/// `classList` tokens.
fn classes(d: &Dom, el: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in d
        .attr(el, "class")
        .unwrap_or_default()
        .split_ascii_whitespace()
    {
        if !out.iter().any(|o| o == t) {
            out.push(t.to_owned());
        }
    }
    out
}

/// `type.charAt(0).toUpperCase() + type.slice(1)`: a character outside the BMP is half of one
/// for charAt, which toUpperCase leaves as it is.
pub fn capitalized(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if (c as u32) < 0x10000 => c.to_uppercase().chain(chars).collect(),
        _ => s.to_owned(),
    }
}

/// `transferContent`: every child of `source` moved to the end of `target`.
fn transfer_content(d: &mut Dom, source: usize, target: usize) {
    for c in d.children(source) {
        d.append(target, c);
    }
}

/// `createCallout`.
fn create_callout(d: &mut Dom, kind: &str, title: &str, source: usize) -> usize {
    let callout = d.element("div");
    d.set_attr(callout, "data-callout", kind);
    d.set_attr(callout, "class", "callout");
    let title_div = d.element("div");
    d.set_attr(title_div, "class", "callout-title");
    let inner = d.element("div");
    d.set_attr(inner, "class", "callout-title-inner");
    d.set_text_content(inner, title);
    d.append(title_div, inner);
    d.append(callout, title_div);
    let content = d.element("div");
    d.set_attr(content, "class", "callout-content");
    transfer_content(d, source, content);
    d.append(callout, content);
    callout
}

/// `standardizeCallouts(element)`.
pub fn standardize_callouts(d: &mut Dom, element: usize) {
    // Obsidian's collapsed callouts, opened, their fold kept as data-callout-fold.
    for el in sel!(".callout.is-collapsed, .callout.is-collapsible").all(d, element) {
        let tokens = classes(d, el);
        let collapsed = tokens.iter().any(|t| t == "is-collapsed");
        let kept: Vec<&str> = tokens
            .iter()
            .map(String::as_str)
            .filter(|t| !["is-collapsed", "is-collapsible"].contains(t))
            .collect();
        d.set_attr(el, "class", &kept.join(" "));
        if d.attr(el, "data-callout-fold").is_none() {
            d.set_attr(el, "data-callout-fold", if collapsed { "-" } else { "+" });
        }
        if let Some(fold) = sel!(".callout-fold").first(d, el) {
            d.remove(fold);
        }
        if let Some(content) = sel!(".callout-content").first(d, el) {
            let style = d.attr(content, "style").unwrap_or_default().to_owned();
            if !style.is_empty() {
                let cleaned = replace_all(re!(r"display\s*:\s*none\s*;?", "i"), &style, "");
                let cleaned = crate::utils::trim(&cleaned);
                if cleaned.is_empty() {
                    d.remove_attr(content, "style");
                } else {
                    d.set_attr(content, "style", cleaned);
                }
            }
        }
    }
    // GitHub's markdown alerts.
    for el in sel!(".markdown-alert").all(d, element) {
        let kind = classes(d, el)
            .into_iter()
            .find(|c| c.starts_with("markdown-alert-") && c != "markdown-alert")
            .map_or("note".to_owned(), |c| {
                c["markdown-alert-".len()..].to_owned()
            });
        if let Some(title) = sel!(".markdown-alert-title").first(d, el) {
            d.remove(title);
        }
        let callout = create_callout(d, &kind, &capitalized(&kind), el);
        d.replace_with(el, &[callout]);
    }
    // Callout asides.
    for el in sel!(r#"aside[class*="callout"]"#).all(d, element) {
        let kind = classes(d, el)
            .into_iter()
            .find(|c| c.starts_with("callout-"))
            .map_or("note".to_owned(), |c| c["callout-".len()..].to_owned());
        let source = sel!(".callout-content").first(d, el).unwrap_or(el);
        let callout = create_callout(d, &kind, &capitalized(&kind), source);
        d.replace_with(el, &[callout]);
    }
    // Hugo and Docsy admonitions.
    const TYPES: [&str; 14] = [
        "info",
        "warning",
        "note",
        "tip",
        "danger",
        "caution",
        "important",
        "abstract",
        "success",
        "question",
        "failure",
        "bug",
        "example",
        "quote",
    ];
    for el in sel!(".admonition").all(d, element) {
        if d.attr(el, "data-callout").is_some_and(|v| !v.is_empty()) {
            continue;
        }
        let kind = classes(d, el)
            .into_iter()
            .find(|c| TYPES.contains(&c.as_str()))
            .unwrap_or_else(|| "note".to_owned());
        let title_el = sel!(".admonition-title").first(d, el);
        let mut title = title_el.map(|t| trimmed_text(d, t)).unwrap_or_default();
        if title.is_empty() {
            title = capitalized(&kind);
        }
        if let Some(t) = title_el {
            d.remove(t);
        }
        let source = sel!(".admonition-content")
            .first(d, el)
            .or_else(|| sel!(".details-content").first(d, el))
            .unwrap_or(el);
        let callout = create_callout(d, &kind, &title, source);
        d.replace_with(el, &[callout]);
    }
    // Bootstrap alerts.
    for el in sel!(r#".alert[class*="alert-"]"#).all(d, element) {
        let kind = classes(d, el)
            .into_iter()
            .find(|c| c.starts_with("alert-") && c != "alert-dismissible")
            .map_or("note".to_owned(), |c| c["alert-".len()..].to_owned());
        let title_el = sel!(".alert-heading, .alert-title").first(d, el);
        let mut title = title_el.map(|t| trimmed_text(d, t)).unwrap_or_default();
        if title.is_empty() {
            title = capitalized(&kind);
        }
        if let Some(t) = title_el {
            d.remove(t);
        }
        let callout = create_callout(d, &kind, &title, el);
        d.replace_with(el, &[callout]);
    }
}
