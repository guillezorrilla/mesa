//! Defuddle 0.19.4's standardizeContent (standardize.ts) with the FAITHFUL options, step by step.
//! imageRules belong to the Defuddle port, which passes them in. shortcut: resolveSvgColors and
//! the Verso code-block merge are left out; SVG keeps its CSS-variable colors.

use crate::css::sel;
use crate::dom::Dom;
use crate::js;
use crate::serialize::in_svg;

pub const ALLOWED_ATTRIBUTES: &[&str] = &[
    "alt",
    "allow",
    "allowfullscreen",
    "aria-label",
    "checked",
    "colspan",
    "controls",
    "data-latex",
    "data-src",
    "data-srcset",
    "data-callout",
    "data-callout-fold",
    "data-callout-title",
    "data-lang",
    "dir",
    "display",
    "frameborder",
    "headers",
    "height",
    "href",
    "kind",
    "label",
    "lang",
    "role",
    "rowspan",
    "sandbox",
    "src",
    "srclang",
    "srcset",
    "start",
    "title",
    "type",
    "width",
    "accent",
    "accentunder",
    "align",
    "columnalign",
    "columnlines",
    "columnspacing",
    "columnspan",
    "data-mjx-texclass",
    "depth",
    "displaystyle",
    "fence",
    "frame",
    "framespacing",
    "linethickness",
    "lspace",
    "mathsize",
    "mathvariant",
    "maxsize",
    "minsize",
    "movablelimits",
    "notation",
    "rowalign",
    "rowlines",
    "rowspacing",
    "rspace",
    "scriptlevel",
    "separator",
    "stretchy",
    "symmetric",
    "voffset",
    "xmlns",
];

pub const BLOCK_LEVEL: &[&str] = &[
    "div",
    "section",
    "article",
    "main",
    "aside",
    "header",
    "footer",
    "nav",
    "content",
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "ul",
    "ol",
    "li",
    "dl",
    "dt",
    "dd",
    "pre",
    "blockquote",
    "figure",
    "figcaption",
    "table",
    "thead",
    "tbody",
    "tfoot",
    "tr",
    "td",
    "th",
    "details",
    "summary",
    "address",
    "hr",
    "form",
    "fieldset",
];

pub const INLINE: &[&str] = &[
    "a",
    "span",
    "strong",
    "em",
    "i",
    "b",
    "u",
    "code",
    "br",
    "small",
    "sub",
    "sup",
    "mark",
    "date",
    "del",
    "ins",
    "q",
    "abbr",
    "cite",
    "relative-time",
    "time",
    "font",
];

const PRESERVE: &[&str] = &[
    "pre",
    "code",
    "table",
    "thead",
    "tbody",
    "tr",
    "td",
    "th",
    "ul",
    "ol",
    "li",
    "dl",
    "dt",
    "dd",
    "figure",
    "figcaption",
    "picture",
    "details",
    "summary",
    "blockquote",
    "form",
    "fieldset",
];

const ALLOWED_EMPTY: &[&str] = &[
    "area", "audio", "base", "br", "circle", "col", "defs", "ellipse", "embed", "figure", "g",
    "hr", "iframe", "img", "input", "line", "link", "mask", "meta", "object", "param", "path",
    "pattern", "picture", "polygon", "polyline", "rect", "source", "stop", "svg", "td", "th",
    "track", "use", "video", "wbr",
];

/// BLOCK_ELEMENTS.
const BLOCKS: &[&str] = &[
    "div", "section", "article", "main", "aside", "header", "footer", "nav", "content",
];

const HEADINGS: &[&str] = &["h1", "h2", "h3", "h4", "h5", "h6"];

/// standardizeContent, its non-debug steps, on `el`. `math_library`: the page loads MathJax or
/// KaTeX (wrapRawLatexDelimiters' gate); `image_rules` runs imageRules in their place.
pub fn standardize(
    d: &mut Dom,
    el: usize,
    title: &str,
    math_library: bool,
    image_rules: &mut dyn FnMut(&mut Dom, usize),
) {
    standardize_drop_caps(d, el);
    standardize_spaces(d, el);
    standardize_headings(d, el, title);
    wrap_preformatted_code(d, el);
    standardize_elements(d, el, math_library, image_rules);
    replace_custom_elements(d, el);
    convert_data_as_spans(d, el);
    convert_block_spans(d, el);
    unwrap_layout_tables(d, el);
    flatten_wrapper_elements(d, el);
    remove_permalink_anchors(d, el);
    strip_unwanted_attributes(d, el);
    unwrap_bare_spans(d, el);
    unwrap_special_links(d, el);
    for x in sel!("object, embed, applet").all(d, el) {
        d.remove(x);
    }
    remove_empty_elements(d, el);
    remove_trailing_headings(d, el);
    remove_orphaned_dividers(d, el);
    flatten_wrapper_elements(d, el);
    remove_orphaned_dividers(d, el);
    strip_extra_br_elements(d, el);
    remove_empty_lines(d, el);
}

/// standardizeDropCaps: `<span data-caps="initial">T</span><small>HE</small>` reads `THE`.
fn standardize_drop_caps(d: &mut Dom, el: usize) {
    let caps = sel!(r#"span[data-caps="initial"]"#).all(d, el);
    for span in &caps {
        let span = *span;
        if d.parent(span).is_none() {
            continue;
        }
        match d.next_element(span).filter(|&n| d.tag(n) == "small") {
            Some(next) => {
                let merged = format!("{}{}", d.text_content(span), d.text_content(next));
                let t = d.text(&merged);
                d.remove(next);
                d.replace_with(span, &[t]);
            }
            None => d.unwrap(span),
        }
    }
    if !caps.is_empty() {
        d.normalize(el);
    }
}

/// wrapPreformattedCode: code styled `white-space: pre` outside pre gets a pre.
fn wrap_preformatted_code(d: &mut Dom, el: usize) {
    for code in d.select(el, &["code"]) {
        if d.closest(code, |x| d.tag(x) == "pre").is_some() {
            continue;
        }
        let style = d.attr(code, "style").unwrap_or_default();
        let pre_style = style.match_indices("white-space").any(|(i, m)| {
            let rest = style[i + m.len()..].trim_start_matches(js::is_space);
            rest.strip_prefix(':')
                .is_some_and(|r| r.trim_start_matches(js::is_space).starts_with("pre"))
        });
        if !pre_style {
            continue;
        }
        let pre = d.element("pre");
        d.replace_with(code, &[pre]);
        d.append(pre, code);
    }
}

/// replaceCustomElements: hyphenated elements other than inline ones and SVG become divs.
fn replace_custom_elements(d: &mut Dom, el: usize) {
    let custom: Vec<usize> = d
        .descendants(el)
        .into_iter()
        .filter(|&x| d.tag(x).contains('-') && !INLINE.contains(&d.tag(x)) && !in_svg(d, x))
        .collect();
    for x in custom.into_iter().rev() {
        if d.parent(x).is_none() {
            continue;
        }
        let div = d.element("div");
        for c in d.children(x) {
            d.append(div, c);
        }
        d.replace_with(x, &[div]);
    }
}

/// convertDataAsSpans.
fn convert_data_as_spans(d: &mut Dom, el: usize) {
    const ALLOWED: &[&str] = &["p", "h1", "h2", "h3", "h4", "h5", "h6", "li", "blockquote"];
    for span in sel!("span[data-as]").all(d, el) {
        if d.parent(span).is_none() {
            continue;
        }
        let target = d.attr(span, "data-as").unwrap_or_default().to_lowercase();
        if !ALLOWED.contains(&target.as_str()) {
            continue;
        }
        let new = d.element(&target);
        for c in d.children(span) {
            d.append(new, c);
        }
        d.replace_with(span, &[new]);
    }
}

/// convertBlockSpans: spans styled as blocks become paragraphs.
fn convert_block_spans(d: &mut Dom, el: usize) {
    for span in sel!(r#"span[class*="block"], span[style*="block"]"#).all(d, el) {
        if d.parent(span).is_none() {
            continue;
        }
        let tw = class_name(d, span)
            .split(js::is_space)
            .any(|c| c == "block");
        let style = d.attr(span, "style").unwrap_or_default().to_lowercase();
        let display = style.match_indices("display").any(|(i, m)| {
            let rest = style[i + m.len()..].trim_start_matches(js::is_space);
            rest.strip_prefix(':')
                .is_some_and(|r| r.trim_start_matches(js::is_space).starts_with("block"))
        });
        if !(tw || display) || js::trim(&d.text_content(span)).is_empty() {
            continue;
        }
        let p = d.element("p");
        for c in d.children(span) {
            d.append(p, c);
        }
        d.replace_with(span, &[p]);
    }
}

/// headings.ts `isPermalinkAnchor`.
pub fn is_permalink_anchor(d: &Dom, a: usize) -> bool {
    if d.tag(a) != "a" {
        return false;
    }
    let href = d.attr(a, "href").unwrap_or_default();
    let title = d.attr(a, "title").unwrap_or_default().to_lowercase();
    let class = class_name(d, a).to_lowercase();
    let text = d.text_content(a);
    let text = js::trim(&text);
    href.starts_with('#')
        || title.contains("permalink")
        || ["permalink", "heading-anchor", "anchor-link"]
            .iter()
            .any(|c| class.contains(c))
        || ["#", "\u{b6}", "\u{a7}", "\u{1f517}", "\u{feff}"].contains(&text)
}

/// removePermalinkAnchors.
fn remove_permalink_anchors(d: &mut Dom, el: usize) {
    let links =
        sel!("h1 a, h2 a, h3 a, h4 a, h5 a, h6 a, a.permalink, a.anchor-link, a.heading-anchor")
            .all(d, el);
    for a in links {
        if is_permalink_anchor(d, a) {
            d.remove(a);
        }
    }
}

/// unwrapSpecialLinks.
fn unwrap_special_links(d: &mut Dom, el: usize) {
    // Links inside inline code keep their text only.
    for a in sel!("code a").all(d, el) {
        d.unwrap(a);
    }
    // javascript: links keep their text only.
    for a in sel!(r#"a[href^="javascript:"]"#).all(d, el) {
        d.unwrap(a);
    }
    // A link around a heading moves into it.
    for a in d.select(el, &["a"]) {
        let Some(href) = d
            .attr(a, "href")
            .filter(|h| !h.is_empty() && !h.starts_with('#'))
        else {
            continue;
        };
        let href = href.to_owned();
        let Some(h) = d
            .element_children(a)
            .into_iter()
            .find(|&c| HEADINGS.contains(&d.tag(c)))
        else {
            continue;
        };
        let inner = d.element("a");
        d.set_attr(inner, "href", &href);
        for c in d.children(h) {
            d.append(inner, c);
        }
        d.append(h, inner);
        d.unwrap(a);
    }
    // Anchor links around headings go.
    for a in sel!(r##"a[href^="#"]"##).all(d, el) {
        if !d.select(a, HEADINGS).is_empty() {
            d.unwrap(a);
        }
    }
}

/// standardizeSpaces: no-break spaces outside pre and code become spaces.
fn standardize_spaces(d: &mut Dom, node: usize) {
    if d.is_element(node) && (matches!(d.tag(node), "pre" | "code") || in_svg(d, node)) {
        return;
    }
    if d.is_text(node) {
        let text = d.data(node);
        if text.contains('\u{a0}') {
            let t = text.replace('\u{a0}', " ");
            d.set_data(node, t);
        }
    }
    for c in d.children(node) {
        standardize_spaces(d, c);
    }
}

/// utils.ts `normalizeText`.
pub fn normalize_text(text: &str) -> String {
    let t: String = text
        .chars()
        .map(|c| match c {
            '\u{a0}' => ' ',
            '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}' => '\'',
            '\u{2012}' | '\u{2013}' | '\u{2014}' | '\u{2015}' => '-',
            '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{201f}' => '"',
            c => c,
        })
        .collect();
    let t = t.replace('\u{2026}', "...");
    js::trim(&js::collapse_spaces(&t)).to_lowercase()
}

/// standardizeHeadings: h1 becomes h2, and a first h2 that repeats the title goes.
fn standardize_headings(d: &mut Dom, el: usize, title: &str) {
    for h1 in d.select(el, &["h1"]) {
        let h2 = d.element("h2");
        for c in d.children(h1) {
            d.append(h2, c);
        }
        for (n, v) in d.attrs(h1).to_vec() {
            if ALLOWED_ATTRIBUTES.contains(&n.as_str()) {
                d.set_attr(h2, &n, &v);
            }
        }
        d.replace_with(h1, &[h2]);
    }
    if let Some(&first) = d.select(el, &["h2"]).first() {
        // Permalink anchors' text, not yet stripped, comes out first.
        let permalink: String = d
            .select(first, &["a"])
            .into_iter()
            .filter(|&a| is_permalink_anchor(d, a))
            .map(|a| d.text_content(a))
            .collect();
        let text = d.text_content(first).replacen(&permalink, "", 1);
        let text = normalize_text(&text);
        let wanted = normalize_text(title);
        if !wanted.is_empty() && wanted == text {
            d.remove(first);
        }
    }
}

fn standardize_elements(
    d: &mut Dom,
    el: usize,
    math_library: bool,
    image_rules: &mut dyn FnMut(&mut Dom, usize),
) {
    crate::math::wrap_raw_latex_delimiters(d, el, math_library);
    crate::math::convert_latex_images(d, el);
    crate::math::math_rules(d, el);
    // codeBlockRules, headingRules, imageRules, then the role rules.
    for pre in d.select(el, &["pre"]) {
        if d.contains(el, pre) {
            let new = crate::code::transform(d, pre);
            d.replace_with(pre, &[new]);
        }
    }
    for h in d.select(el, HEADINGS) {
        if d.contains(el, h) {
            let new = heading(d, h);
            d.replace_with(h, &[new]);
        }
    }
    image_rules(d, el);
    for div in sel!(r#"div[data-testid^="paragraph"], div[role="paragraph"]"#).all(d, el) {
        let p = d.element("p");
        for c in d.children(div) {
            d.append(p, c);
        }
        for (n, v) in d.attrs(div).to_vec() {
            if ALLOWED_ATTRIBUTES.contains(&n.as_str()) {
                d.set_attr(p, &n, &v);
            }
        }
        d.replace_with(div, &[p]);
    }
    for list in sel!(r#"div[role="list"]"#).all(d, el) {
        if d.contains(el, list) {
            let new = role_list(d, list);
            d.replace_with(list, &[new]);
        }
    }
    for item in sel!(r#"div[role="listitem"]"#).all(d, el) {
        if let Some(content) = sel!(".content").first(d, item) {
            role_paragraphs(d, content);
            d.replace_with(item, &[content]);
        }
    }
    // An outer code around a pre goes.
    for pre in sel!("code > pre").all(d, el) {
        if let Some(code) = d.parent(pre).filter(|&c| d.tag(c) == "code") {
            d.replace_with(code, &[pre]);
        }
    }
    ltx_equation_tables(d, el);
    for s in sel!("span.ltx_note_outer").all(d, el) {
        d.remove(s);
    }
    for a in sel!("a.ltx_ref").all(d, el) {
        if sel!("span.ltx_ref_tag, span.ltx_text.ltx_ref_tag")
            .first(d, a)
            .is_some()
        {
            let t = d.text_content(a);
            let t = d.text(&t);
            d.replace_with(a, &[t]);
        }
    }
    // Tables with no text and no media in any cell go.
    for table in d.select(el, &["table"]) {
        if d.parent(table).is_none() {
            continue;
        }
        let cells = d.select(table, &["td", "th"]);
        if !cells.is_empty()
            && cells
                .iter()
                .all(|&c| js::trim(&d.text_content(c)).is_empty())
            && d.select(
                table,
                &["img", "picture", "video", "audio", "iframe", "svg", "math"],
            )
            .is_empty()
        {
            d.remove(table);
        }
    }
    // Single-column layout tables are unwrapped.
    for table in d.select(el, &["table"]) {
        if d.parent(table).is_none() {
            continue;
        }
        let cells: Vec<usize> = d
            .select(table, &["td", "th"])
            .into_iter()
            .filter(|&c| direct_table_child(d, c, table))
            .collect();
        if cells.iter().any(|&c| d.tag(c) == "th") {
            continue;
        }
        let rows: Vec<usize> = d
            .select(table, &["tr"])
            .into_iter()
            .filter(|&r| direct_table_child(d, r, table))
            .collect();
        if rows.is_empty() {
            continue;
        }
        let single = rows
            .iter()
            .all(|&r| cells.iter().filter(|&&c| d.parent(c) == Some(r)).count() <= 1);
        if !single {
            continue;
        }
        let mut moved = Vec::new();
        for &c in &cells {
            moved.extend(d.children(c));
        }
        d.replace_with(table, &moved);
    }
    for v in sel!("video:not([controls])").all(d, el) {
        d.set_attr(v, "controls", "");
    }
    for lite in d.select(el, &["lite-youtube"]) {
        let Some(id) = d
            .attr(lite, "videoid")
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
        else {
            continue;
        };
        let title = d
            .attr(lite, "videotitle")
            .filter(|v| !v.is_empty())
            .unwrap_or("YouTube video player")
            .to_owned();
        let iframe = d.element("iframe");
        for (n, v) in [
            ("width", "560"),
            ("height", "315"),
            ("src", &format!("https://www.youtube.com/embed/{id}")),
            ("title", &title),
            ("frameborder", "0"),
            (
                "allow",
                "accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture; web-share",
            ),
            ("allowfullscreen", ""),
        ] {
            d.set_attr(iframe, n, v);
        }
        d.replace_with(lite, &[iframe]);
    }
}

/// The div[role="paragraph"] under `root` as paragraphs.
fn role_paragraphs(d: &mut Dom, root: usize) {
    for div in sel!(r#"div[role="paragraph"]"#).all(d, root) {
        let p = d.element("p");
        for c in d.children(div) {
            d.append(p, c);
        }
        d.replace_with(div, &[p]);
    }
}

/// The div[role="list"] rule: an ol when its first label reads `1)`, else a ul, one li per item.
fn role_list(d: &mut Dom, list: usize) -> usize {
    let label = sel!(r#"div[role="listitem"] .label"#)
        .first(d, list)
        .map(|l| js::trim(&d.text_content(l)).to_owned())
        .unwrap_or_default();
    let digits = label.chars().take_while(char::is_ascii_digit).count();
    let ordered = digits > 0 && label[digits..].starts_with(')');
    let new = d.element(if ordered { "ol" } else { "ul" });
    for item in sel!(r#"div[role="listitem"]"#).all(d, list) {
        if !d.contains(list, item) {
            continue;
        }
        let li = d.element("li");
        if let Some(content) = sel!(".content").first(d, item) {
            role_paragraphs(d, content);
            for nested in sel!(r#"div[role="list"]"#).all(d, content) {
                if d.contains(content, nested) {
                    let n = role_list(d, nested);
                    d.replace_with(nested, &[n]);
                }
            }
            for c in d.children(content) {
                d.append(li, c);
            }
        }
        d.append(new, li);
    }
    new
}

/// arXiv's equation tables as their math elements.
fn ltx_equation_tables(d: &mut Dom, el: usize) {
    for table in sel!("table.ltx_equation, table.ltx_eqn_table, table.ltx_equationgroup").all(d, el)
    {
        if !d.contains(el, table) {
            continue;
        }
        let mut out = Vec::new();
        for m in d.select(table, &["math"]) {
            let latex = d
                .attr(m, "alttext")
                .filter(|a| !a.is_empty())
                .map(str::to_owned)
                .or_else(|| {
                    sel!(r#"annotation[encoding="application/x-tex"]"#)
                        .first(d, m)
                        .map(|a| js::trim(&d.text_content(a)).to_owned())
                })
                .unwrap_or_default();
            if latex.is_empty() {
                continue;
            }
            let block = d.attr(m, "display") == Some("block")
                || d.has_class(table, "ltx_equation")
                || d.has_class(table, "ltx_equationgroup");
            let clean = d.clone_node(m);
            d.set_attr(clean, "xmlns", crate::math::MATHML);
            d.set_attr(clean, "display", if block { "block" } else { "inline" });
            d.set_attr(clean, "data-latex", &latex);
            let presentational = d.children(clean).into_iter().any(|c| presentational(d, c));
            if !presentational {
                d.set_text_content(clean, &latex);
            }
            out.push(clean);
        }
        if !out.is_empty() {
            d.replace_with(table, &out);
        }
    }
}

fn presentational(d: &Dom, n: usize) -> bool {
    if d.is_text(n) {
        return !js::trim(d.data(n)).is_empty();
    }
    match d.tag(n) {
        "annotation" | "annotation-xml" => false,
        "semantics" => d.children(n).into_iter().any(|c| presentational(d, c)),
        _ => true,
    }
}

/// imageRules' `span:has(img)` for html_to_markdown, whose input holds no figure or caption
/// shape: a span around an image becomes a copy of the image.
pub fn span_images(d: &mut Dom, el: usize) {
    for span in d.select(el, &["span"]) {
        if let Some(&img) = d.select(span, &["img"]).first() {
            let copy = d.clone_node(img);
            d.replace_with(span, &[copy]);
        }
    }
}

/// images.ts `hasMeaningfulCaption` for an image's alt text.
pub fn meaningful_caption(alt: &str) -> bool {
    let t = js::trim(alt);
    let lower = t.to_ascii_lowercase();
    let filename = ["jpg", "jpeg", "png", "gif", "webp", "svg"]
        .iter()
        .any(|ext| {
            lower
                .strip_suffix(ext)
                .and_then(|s| s.strip_suffix('.'))
                .is_some_and(|stem| !stem.is_empty())
        })
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-./\\".contains(c));
    let digits = !t.is_empty() && t.chars().all(|c| c.is_ascii_digit());
    let b = t.as_bytes();
    let date = b.len() == 10
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        });
    !(t.encode_utf16().count() < 10
        || t.starts_with("http://")
        || t.starts_with("https://")
        || filename
        || digits
        || date)
}

/// dom.ts `isDirectTableChild`.
pub fn direct_table_child(d: &Dom, el: usize, ancestor: usize) -> bool {
    let mut parent = d.parent(el);
    while let Some(p) = parent {
        if p == ancestor {
            return true;
        }
        if d.tag(p) == "table" {
            return false;
        }
        parent = d.parent(p);
    }
    false
}

/// headingRules' transform: a fresh heading with its allowed attributes and its trimmed text.
fn heading(d: &mut Dom, h: usize) -> usize {
    let tag = d.tag(h).to_owned();
    let new = d.element(&tag);
    for (n, v) in d.attrs(h).to_vec() {
        if ALLOWED_ATTRIBUTES.contains(&n.as_str()) {
            d.set_attr(new, &n, &v);
        }
    }
    if d.element_children(h).is_empty() {
        let text = js::trim(&d.text_content(h)).to_owned();
        d.set_text_content(new, &text);
        return new;
    }
    // Navigation inside the heading (buttons, permalinks, anchors) goes; its text stands in
    // when nothing else is left.
    let clone = d.clone_node(h);
    let mut nav_text: Vec<String> = Vec::new();
    let mut gone = Vec::new();
    for x in d.descendants(clone) {
        if !heading_nav(d, x) {
            continue;
        }
        let t = js::trim(&d.text_content(x)).to_owned();
        nav_text.push(t.clone());
        gone.push(x);
    }
    for x in gone {
        d.remove(x);
    }
    let mut text = js::trim(&d.text_content(clone)).to_owned();
    if text.is_empty()
        && let Some(t) = nav_text.into_iter().next()
    {
        text = t;
    }
    d.set_text_content(new, &text);
    new
}

/// headings.ts `isHeadingNavElement`.
fn heading_nav(d: &Dom, x: usize) -> bool {
    let tag = d.tag(x);
    tag == "button"
        || (tag == "a" && is_permalink_anchor(d, x))
        || d.has_class(x, "anchor")
        || d.has_class(x, "permalink-widget")
        || (matches!(tag, "span" | "div")
            && d.select(x, &["a"])
                .into_iter()
                .any(|a| is_permalink_anchor(d, a)))
}

/// unwrapLayoutTables.
fn unwrap_layout_tables(d: &mut Dom, el: usize) {
    for table in d.select(el, &["table"]) {
        if d.parent(table).is_none() {
            continue;
        }
        if !d
            .select(table, &["thead", "tfoot", "th", "caption"])
            .is_empty()
        {
            continue;
        }
        // `:scope > tbody > tr > td, :scope > tr > td`.
        let mut cells = Vec::new();
        for c in d.descendants(table) {
            if d.tag(c) != "td" {
                continue;
            }
            let Some(tr) = d.parent(c).filter(|&p| d.tag(p) == "tr") else {
                continue;
            };
            let Some(up) = d.parent(tr) else { continue };
            if up == table || (d.tag(up) == "tbody" && d.parent(up) == Some(table)) {
                cells.push(c);
            }
        }
        let full: Vec<usize> = cells
            .into_iter()
            .filter(|&c| !js::trim(&d.text_content(c)).is_empty())
            .collect();
        if full.len() != 1 {
            continue;
        }
        let children: Vec<usize> = d
            .element_children(full[0])
            .into_iter()
            .filter(|&c| !js::trim(&d.text_content(c)).is_empty())
            .collect();
        if children.len() == 1 && BLOCK_LEVEL.contains(&d.tag(children[0])) {
            d.replace_with(table, &[children[0]]);
        }
    }
}

fn class_name(d: &Dom, el: usize) -> String {
    d.attr(el, "class").unwrap_or_default().to_owned()
}

/// `/(?:article|main|content|footnote|reference|bibliography)/` on a lowercased class.
fn preserved_class(class: &str) -> bool {
    let c = class.to_lowercase();
    [
        "article",
        "main",
        "content",
        "footnote",
        "reference",
        "bibliography",
    ]
    .iter()
    .any(|w| c.contains(w))
}

fn has_direct_inline(d: &Dom, el: usize) -> bool {
    d.children(el).into_iter().any(|c| {
        (d.is_text(c) && !js::trim(d.data(c)).is_empty())
            || (d.is_element(c) && INLINE.contains(&d.tag(c)))
    })
}

fn should_preserve(d: &Dom, el: usize) -> bool {
    let tag = d.tag(el);
    if PRESERVE.contains(&tag) {
        return true;
    }
    if d.closest(el, |n| d.attr(n, "data-callout").is_some())
        .is_some()
    {
        return true;
    }
    if d.attr(el, "role")
        .is_some_and(|r| ["article", "main", "navigation", "banner", "contentinfo"].contains(&r))
    {
        return true;
    }
    let class = class_name(d, el);
    if !class.is_empty() && preserved_class(&class) {
        return true;
    }
    d.element_children(el).into_iter().any(|c| {
        PRESERVE.contains(&d.tag(c)) || d.attr(c, "role") == Some("article") || {
            let cc = class_name(d, c);
            !cc.is_empty() && preserved_class(&cc)
        }
    })
}

fn is_wrapper(d: &Dom, el: usize) -> bool {
    if has_direct_inline(d, el) {
        return false;
    }
    if js::trim(&d.text_content(el)).is_empty() {
        return true;
    }
    let children = d.element_children(el);
    if children.is_empty() {
        return true;
    }
    if children.iter().all(|&c| BLOCK_LEVEL.contains(&d.tag(c))) {
        return true;
    }
    let class = class_name(d, el).to_lowercase();
    if [
        "wrapper",
        "container",
        "layout",
        "row",
        "col",
        "grid",
        "flex",
        "outer",
        "inner",
        "content-area",
    ]
    .iter()
    .any(|w| class.contains(w))
    {
        return true;
    }
    let texts = d
        .children(el)
        .into_iter()
        .filter(|&c| d.is_text(c) && !js::trim(d.data(c)).is_empty())
        .count();
    if texts == 0 {
        return true;
    }
    !children.is_empty() && !children.iter().any(|&c| INLINE.contains(&d.tag(c)))
}

fn block_depth(d: &Dom, el: usize) -> usize {
    let mut depth = 0;
    let mut p = d.parent_element(el);
    while let Some(x) = p {
        if BLOCKS.contains(&d.tag(x)) {
            depth += 1;
        }
        p = d.parent_element(x);
    }
    depth
}

fn flatten_one(d: &mut Dom, root: usize, el: usize) -> bool {
    if d.parent(el).is_none() || should_preserve(d, el) {
        return false;
    }
    let tag = d.tag(el).to_owned();
    if !ALLOWED_EMPTY.contains(&tag.as_str())
        && d.element_children(el).is_empty()
        && js::trim(&d.text_content(el)).is_empty()
    {
        d.remove(el);
        return true;
    }
    if d.parent_element(el) == Some(root) {
        let children = d.element_children(el);
        if !children.is_empty() && !children.iter().any(|&c| INLINE.contains(&d.tag(c))) {
            d.unwrap(el);
            return true;
        }
    }
    if is_wrapper(d, el) {
        d.unwrap(el);
        return true;
    }
    let nodes = d.children(el);
    let inline_only = !nodes.is_empty()
        && nodes
            .iter()
            .all(|&c| d.is_text(c) || INLINE.contains(&d.tag(c)));
    if inline_only && !js::trim(&d.text_content(el)).is_empty() {
        let p = d.element("p");
        for c in nodes {
            d.append(p, c);
        }
        d.replace_with(el, &[p]);
        return true;
    }
    let children = d.element_children(el);
    if children.len() == 1 {
        let child = children[0];
        if BLOCKS.contains(&d.tag(child)) && !should_preserve(d, child) {
            d.replace_with(el, &[child]);
            return true;
        }
    }
    if block_depth(d, el) > 0 && !has_direct_inline(d, el) {
        d.unwrap(el);
        return true;
    }
    false
}

/// flattenWrapperElements.
fn flatten_wrapper_elements(d: &mut Dom, el: usize) {
    loop {
        let mut again = false;
        let top: Vec<usize> = d
            .element_children(el)
            .into_iter()
            .filter(|&c| BLOCKS.contains(&d.tag(c)))
            .collect();
        for c in top {
            again |= flatten_one(d, el, c);
        }
        let all = d.select(el, BLOCKS);
        let depths: Vec<usize> = all.iter().map(|&n| block_depth(d, n)).collect();
        let mut order: Vec<usize> = (0..all.len()).collect();
        // Array.prototype.sort is stable: deepest first, document order within a depth.
        order.sort_by(|&a, &b| depths[b].cmp(&depths[a]));
        for i in order {
            again |= flatten_one(d, el, all[i]);
        }
        for c in d.select(el, BLOCKS) {
            let children = d.element_children(c);
            let only_p = !children.is_empty() && children.iter().all(|&x| d.tag(x) == "p");
            if only_p || (!should_preserve(d, c) && is_wrapper(d, c)) {
                d.unwrap(c);
                again = true;
            }
        }
        if !again {
            break;
        }
    }
}

/// stripUnwantedAttributes.
fn strip_unwanted_attributes(d: &mut Dom, el: usize) {
    let mut all = vec![el];
    all.extend(d.descendants(el));
    for n in all {
        // SVG keeps its rendering attributes; only its classes go.
        if in_svg(d, n) {
            d.remove_attr(n, "class");
            continue;
        }
        let tag = d.tag(n).to_owned();
        for (name, value) in d.attrs(n).to_vec() {
            let lower = name.to_lowercase();
            let kept = (lower == "id"
                && (value.starts_with("fnref:")
                    || value.starts_with("fn:")
                    || value == "footnotes"))
                || (lower == "class"
                    && ((tag == "code" && value.starts_with("language-"))
                        || value == "footnote-backref"
                        || value == "callout"
                        || value.starts_with("callout-")));
            if !kept && !ALLOWED_ATTRIBUTES.contains(&lower.as_str()) {
                d.remove_attr(n, &name);
            }
        }
    }
}

/// unwrapBareSpans: spans with no attributes, deepest first.
fn unwrap_bare_spans(d: &mut Dom, el: usize) {
    let mut any = false;
    for span in d.select(el, &["span"]).into_iter().rev() {
        if d.parent(span).is_none() || !d.attrs(span).is_empty() {
            continue;
        }
        d.unwrap(span);
        any = true;
    }
    if any {
        d.normalize(el);
    }
}

/// removeEmptyElements.
pub fn remove_empty_elements(d: &mut Dom, el: usize) {
    let empty = |d: &Dom, n: usize| {
        if ALLOWED_EMPTY.contains(&d.tag(n)) {
            return false;
        }
        if d.tag(n) == "div" {
            let children = d.element_children(n);
            if !children.is_empty()
                && children.iter().all(|&c| {
                    let t = d.text_content(c);
                    let t = js::trim(&t);
                    d.tag(c) == "span" && (t == "," || t.is_empty())
                })
            {
                return true;
            }
        }
        let text = d.text_content(n);
        if !js::trim(&text).is_empty() || text.contains('\u{a0}') {
            return false;
        }
        d.children(n).into_iter().all(|c| {
            (d.is_element(c) && d.tag(c) == "br")
                || (d.is_text(c) && {
                    let t = d.data(c);
                    js::trim(t).is_empty() && !t.contains('\u{a0}')
                })
        })
    };
    for n in d.descendants(el).into_iter().rev() {
        if d.parent(n).is_some() && empty(d, n) {
            d.remove(n);
        }
    }
}

/// removeTrailingHeadings.
fn remove_trailing_headings(d: &mut Dom, el: usize) {
    fn after(d: &Dom, root: usize, n: usize) -> bool {
        let mut text = String::new();
        let mut s = d.next_sibling(n);
        while let Some(x) = s {
            text.push_str(&d.text_content(x));
            s = d.next_sibling(x);
        }
        if !js::trim(&text).is_empty() {
            return true;
        }
        match d.parent_element(n) {
            Some(p) if p != root => after(d, root, p),
            _ => false,
        }
    }
    for h in d.select(el, HEADINGS).into_iter().rev() {
        if after(d, el, h) {
            break;
        }
        d.remove(h);
    }
}

/// removeOrphanedDividers.
pub fn remove_orphaned_dividers(d: &mut Dom, el: usize) {
    let blank_text = |d: &Dom, n: usize| d.is_text(n) && js::trim(d.data(n)).is_empty();
    loop {
        let mut n = d.first_child(el);
        while let Some(x) = n.filter(|&x| blank_text(d, x)) {
            n = d.next_sibling(x);
        }
        match n {
            Some(x) if d.tag(x) == "hr" => d.remove(x),
            _ => break,
        }
    }
    loop {
        let mut n = d.last_child(el);
        while let Some(x) = n.filter(|&x| blank_text(d, x)) {
            n = d.prev_sibling(x);
        }
        match n {
            Some(x) if d.tag(x) == "hr" => d.remove(x),
            _ => break,
        }
    }
    for hr in d.select(el, &["hr"]) {
        if d.parent(hr).is_none() {
            continue;
        }
        let mut n = d.next_sibling(hr);
        while let Some(x) = n {
            if blank_text(d, x) {
                n = d.next_sibling(x);
                continue;
            }
            if d.tag(x) == "hr" {
                let next = d.next_sibling(x);
                d.remove(x);
                n = next;
                continue;
            }
            break;
        }
    }
}

/// skipWhitespace.
fn skip_ws(d: &Dom, n: usize, forward: bool) -> Option<usize> {
    let step = |x: usize| {
        if forward {
            d.next_sibling(x)
        } else {
            d.prev_sibling(x)
        }
    };
    let mut s = step(n);
    while let Some(x) = s {
        if d.is_text(x) && js::trim(d.data(x)).is_empty() {
            s = step(x);
        } else {
            break;
        }
    }
    s
}

/// stripExtraBrElements.
pub fn strip_extra_br_elements(d: &mut Dom, el: usize) {
    let brs = d.select(el, &["br"]);
    let mut run: Vec<usize> = Vec::new();
    let flush = |d: &mut Dom, run: &mut Vec<usize>| {
        if run.len() > 2 {
            for &b in &run[2..] {
                d.remove(b);
            }
        }
        run.clear();
    };
    for br in brs {
        let consecutive = run
            .last()
            .is_some_and(|&last| skip_ws(d, br, false) == Some(last));
        if !consecutive {
            flush(d, &mut run);
        }
        run.push(br);
    }
    flush(d, &mut run);
    for br in d.select(el, &["br"]) {
        let Some(parent) = d.parent_element(br) else {
            continue;
        };
        if d.closest(br, |n| matches!(d.tag(n), "pre" | "code"))
            .is_some()
        {
            continue;
        }
        let ptag = d.tag(parent).to_owned();
        if BLOCK_LEVEL.contains(&ptag.as_str()) || ptag == "body" {
            let mut group = vec![br];
            let mut scan = skip_ws(d, br, true);
            while let Some(s) = scan.filter(|&s| d.tag(s) == "br") {
                group.push(s);
                scan = skip_ws(d, s, true);
            }
            let prev = skip_ws(d, group[0], false);
            let next = skip_ws(d, group[group.len() - 1], true);
            let block = |x: Option<usize>| x.is_some_and(|x| BLOCK_LEVEL.contains(&d.tag(x)));
            let (pb, nb) = (block(prev), block(next));
            if (pb && nb) || (pb && next.is_none()) || prev.is_none() {
                for b in group {
                    d.remove(b);
                }
                continue;
            }
        }
        if BLOCK_LEVEL.contains(&ptag.as_str()) && skip_ws(d, br, true).is_none() {
            d.remove(br);
        }
    }
}

fn zero_width(c: char) -> bool {
    matches!(
        c,
        '\u{200c}' | '\u{200b}' | '\u{200d}' | '\u{200e}' | '\u{200f}' | '\u{feff}'
    )
}

/// removeEmptyLines' replacements on one text node, in its order.
fn clean_text(text: &str) -> String {
    // Runs of newlines, then runs of tabs, each become one space.
    let mut s = String::new();
    let mut prev: Option<char> = None;
    for c in text.chars() {
        let class = match c {
            '\n' | '\r' => Some('n'),
            '\t' => Some('t'),
            _ => None,
        };
        match class {
            Some(k) if prev == Some(k) => {}
            Some(_) => s.push(' '),
            None => s.push(c),
        }
        prev = class;
    }
    // Two or more spaces become one (which also settles a text of spaces alone).
    let mut t = String::new();
    for c in s.chars() {
        if c == ' ' && t.ends_with(' ') {
            continue;
        }
        t.push(c);
    }
    // Whitespace before , . ! ? : ; goes.
    let chars: Vec<char> = t.chars().collect();
    let mut u = String::new();
    let mut i = 0;
    while i < chars.len() {
        if js::is_space(chars[i]) {
            let mut j = i;
            while j < chars.len() && js::is_space(chars[j]) {
                j += 1;
            }
            if j < chars.len() && matches!(chars[j], ',' | '.' | '!' | '?' | ':' | ';') {
                i = j;
                continue;
            }
            u.extend(&chars[i..j]);
            i = j;
            continue;
        }
        u.push(chars[i]);
        i += 1;
    }
    // Zero-width spaces and joiners, marks and BOMs go (not the non-joiner).
    let v: String = u
        .chars()
        .filter(|&c| zero_width(c) && c == '\u{200c}' || !zero_width(c))
        .collect();
    // Runs of no-break spaces become one.
    let mut w = String::new();
    for c in v.chars() {
        if c == '\u{a0}' && w.ends_with('\u{a0}') {
            continue;
        }
        w.push(c);
    }
    w
}

fn remove_empty_text_nodes(d: &mut Dom, n: usize) {
    if d.is_element(n) && matches!(d.tag(n), "pre" | "code") {
        return;
    }
    for c in d.children(n) {
        remove_empty_text_nodes(d, c);
    }
    if d.is_text(n) {
        let text = d.data(n).to_owned();
        if text.chars().all(zero_width) {
            d.remove(n);
        } else {
            let next = clean_text(&text);
            if next != text {
                d.set_data(n, next);
            }
        }
    }
}

fn is_tight_inline(d: &Dom, n: usize) -> bool {
    d.is_element(n)
        && matches!(d.tag(n), "sub" | "sup" | "code")
        && !(d.tag(n) == "sup" && d.attr(n, "id").unwrap_or_default().starts_with("fnref:"))
}

/// moveWhitespaceOutside.
fn move_ws_outside(d: &mut Dom, n: usize, leading: bool) {
    let child = if leading {
        d.first_child(n)
    } else {
        d.last_child(n)
    };
    let Some(child) = child.filter(|&c| d.is_text(c)) else {
        return;
    };
    let text = d.data(child).to_owned();
    let trimmed = if leading {
        js::trim_start(&text)
    } else {
        js::trim_end(&text)
    }
    .to_owned();
    let Some(parent) = d.parent(n) else { return };
    if trimmed == text {
        return;
    }
    d.set_data(child, trimmed);
    let neighbor = if leading {
        d.prev_sibling(n)
    } else {
        d.next_sibling(n)
    };
    let has_space = neighbor.is_some_and(|x| {
        d.is_text(x)
            && if leading {
                d.data(x).ends_with(' ')
            } else {
                d.data(x).starts_with(' ')
            }
    });
    if !has_space {
        let space = d.text(" ");
        let before = if leading { Some(n) } else { d.next_sibling(n) };
        d.insert_before(parent, space, before);
    }
}

fn cleanup_empty_elements(d: &mut Dom, n: usize) {
    if !d.is_element(n) || matches!(d.tag(n), "pre" | "code") {
        return;
    }
    for c in d.element_children(n) {
        cleanup_empty_elements(d, c);
    }
    d.normalize(n);
    // No computed style under linkedom: never a block, so only these characters are trimmed.
    let ws = |t: &str| {
        t.chars()
            .all(|c| matches!(c, '\n' | '\r' | '\t') || (zero_width(c)))
    };
    while let Some(f) = d.first_child(n).filter(|&f| d.is_text(f) && ws(d.data(f))) {
        d.remove(f);
    }
    while let Some(l) = d.last_child(n).filter(|&l| d.is_text(l) && ws(d.data(l))) {
        d.remove(l);
    }
    if INLINE.contains(&d.tag(n)) && d.parent(n).is_some() {
        move_ws_outside(d, n, true);
        move_ws_outside(d, n, false);
    }
    let children = d.children(n);
    for i in 0..children.len().saturating_sub(1) {
        let (cur, next) = (children[i], children[i + 1]);
        if !(d.is_element(cur) || d.is_element(next)) {
            continue;
        }
        if is_tight_inline(d, cur) || is_tight_inline(d, next) {
            continue;
        }
        let next_text = d.text_content(next);
        let cur_text = d.text_content(cur);
        let next_ref =
            d.tag(next) == "sup" && d.attr(next, "id").unwrap_or_default().starts_with("fnref:");
        let starts_punct = next_text
            .chars()
            .next()
            .is_some_and(|c| ",.!?:;)]\u{201d}\u{2019}\u{2014}\u{2013}".contains(c));
        let ends_punct = cur_text
            .trim_end_matches(js::is_space)
            .chars()
            .last()
            .is_some_and(|c| ",.!?:;([\u{201c}\u{2018}\u{2014}\u{2013}".contains(c));
        let has_space = (d.is_text(cur) && d.data(cur).ends_with(' '))
            || (d.is_text(next) && d.data(next).starts_with(' '));
        if !next_ref && !starts_punct && !ends_punct && !has_space {
            let space = d.text(" ");
            d.insert_before(n, space, Some(next));
        }
    }
}

/// removeEmptyLines.
fn remove_empty_lines(d: &mut Dom, el: usize) {
    remove_empty_text_nodes(d, el);
    cleanup_empty_elements(d, el);
}
