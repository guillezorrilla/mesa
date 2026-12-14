//! removals/small-images.ts: images and svgs under 33px by their attributes or inline style, found
//! on the page and removed from the clone, with images that have no source or only a tiny base64
//! placeholder. linkedom lays nothing out, so no computed size is read.

use std::collections::HashSet;

use html_markdown::dom::Dom;

use crate::utils::{by_tag, class_name, id, js_len, parse_int, re, split, test};

/// `getElementIdentifier`.
fn identifier(d: &Dom, el: usize) -> Option<String> {
    if d.tag(el) == "img" {
        let a = |n| d.attr(el, n).unwrap_or_default();
        if !a("data-src").is_empty() {
            return Some(format!("src:{}", a("data-src")));
        }
        if !a("src").is_empty() {
            return Some(format!("src:{}", a("src")));
        }
        if !a("srcset").is_empty() {
            return Some(format!("srcset:{}", a("srcset")));
        }
        if !a("data-srcset").is_empty() {
            return Some(format!("srcset:{}", a("data-srcset")));
        }
    }
    let view_box = if d.tag(el) == "svg" {
        d.attr(el, "viewBox").unwrap_or_default()
    } else {
        ""
    };
    if !id(d, el).is_empty() {
        return Some(format!("id:{}", id(d, el)));
    }
    if !view_box.is_empty() {
        return Some(format!("viewBox:{view_box}"));
    }
    let class = class_name(d, el);
    (!class.is_empty()).then(|| format!("class:{class}"))
}

/// `parseFloat(s) || 0`.
fn parse_float(s: &str) -> f64 {
    re!(r"^\s*[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?")
        .find(s)
        .and_then(|m| html_markdown::js::trim(&s[m.range()]).parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}

/// `findSmallImages` over the page.
pub fn find_small_images(d: &Dom) -> HashSet<String> {
    let mut small = HashSet::new();
    for el in crate::defuddle::select_document(d, crate::constants::sel!("img, svg")) {
        let attr_int = |n| parse_int(d.attr(el, n).unwrap_or("0")).unwrap_or(f64::NAN);
        let (mut vw, mut vh) = (0.0, 0.0);
        if d.tag(el) == "svg"
            && let Some(vb) = d.attr(el, "viewBox").filter(|v| !v.is_empty())
        {
            let parts = split(re!(r"[\s,]+"), vb);
            if parts.len() == 4 {
                vw = parse_float(parts[2]);
                vh = parse_float(parts[3]);
            }
        }
        let style = d.attr(el, "style").unwrap_or_default();
        let style_int = |r: &regress::Regex| {
            r.find(style)
                .and_then(|m| m.group(1))
                .and_then(|g| parse_int(&style[g]))
                .unwrap_or(0.0)
        };
        let sw = style_int(re!(r"width\s*:\s*(\d+)"));
        let sh = style_int(re!(r"height\s*:\s*(\d+)"));
        let mut widths: Vec<f64> = [attr_int("width"), sw, 0.0, vw]
            .into_iter()
            .filter(|&x| x > 0.0)
            .collect();
        let heights: Vec<f64> = [attr_int("height"), sh, 0.0, vh]
            .into_iter()
            .filter(|&x| x > 0.0)
            .collect();
        if widths.is_empty() && heights.is_empty() && d.tag(el) == "img" {
            let srcset = d.attr(el, "srcset").unwrap_or_default();
            if let Some(m) = re!(r"(\S+)\s+1x").find(srcset)
                && let Some(g) = m.group(1)
            {
                let url = &srcset[g];
                let w = re!(r"(?:width[=:/]|[/,?&]w[_:=])(\d+)")
                    .find(url)
                    .and_then(|m| m.group(1))
                    .and_then(|g| parse_int(&url[g]))
                    .unwrap_or(0.0);
                if w > 0.0 {
                    widths.push(w);
                }
            }
        }
        if widths.is_empty() && heights.is_empty() {
            continue;
        }
        let w = widths.iter().copied().fold(f64::INFINITY, f64::min);
        let h = heights.iter().copied().fold(f64::INFINITY, f64::min);
        if w < 33.0 || h < 33.0 {
            if d.tag(el) == "img" {
                let alt = d.attr(el, "alt").unwrap_or_default();
                if test(re!(r"\\[a-zA-Z]{2,}"), alt)
                    || d.has_class(el, "latex")
                    || d.has_class(el, "tex")
                    || d.attr(el, "data-latex").is_some_and(|v| !v.is_empty())
                    || d.attr(el, "data-math").is_some_and(|v| !v.is_empty())
                {
                    continue;
                }
            }
            if let Some(i) = identifier(d, el) {
                small.insert(i);
            }
        }
    }
    small
}

/// images.ts `isBase64Placeholder`.
fn base64_placeholder(src: &str) -> bool {
    let Some(m) = re!(r"^data:image\/([^;]+);base64,").find(src) else {
        return false;
    };
    if m.group(1).is_some_and(|g| &src[g] == "svg+xml") {
        return false;
    }
    js_len(src) - js_len(&src[..m.end()]) < 133
}

/// `removeSmallImages` over the clone.
pub fn remove_small_images(d: &mut Dom, small: &HashSet<String>) {
    for tag in ["img", "svg"] {
        for el in by_tag(d, 0, tag) {
            if tag == "img" {
                let a = |n| d.attr(el, n).is_some_and(|v| !v.is_empty());
                let src = d.attr(el, "src").unwrap_or_default();
                let alt_src = a("srcset")
                    || a("data-src")
                    || a("data-srcset")
                    || a("data-lazy-src")
                    || a("data-original");
                if src.is_empty() && !alt_src {
                    d.remove(el);
                    continue;
                }
                if !alt_src
                    && d.closest(el, |x| d.tag(x) == "picture").is_none()
                    && base64_placeholder(src)
                {
                    d.remove(el);
                    continue;
                }
            }
            if identifier(d, el).is_some_and(|i| small.contains(&i)) {
                d.remove(el);
            }
        }
    }
}
