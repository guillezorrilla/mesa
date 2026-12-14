//! standardize.ts `standardizeContent` and the footnote and callout passes before it
//! (elements/footnotes.ts, elements/callouts.ts), for the shapes this port vouches for. Content
//! no step beyond html-markdown's ported ones would act on runs through them; `vouch` names, as
//! `Err`, every shape that an unported step (footnotes found, callouts, images, math, drop caps,
//! custom elements, data-as and block spans, permalinks, obsolete elements) would change.

use html_markdown::dom::{BODY, Dom};

use crate::constants::sel;
use html_markdown::js;

/// Tags no unported step reads.
const TAGS: &[&str] = &[
    // A first pass's content held as a page: linkedom nests the content's own body.
    "body",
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
    "pre",
    "code",
    "blockquote",
    "strong",
    "em",
    "b",
    "i",
    "u",
    "s",
    "a",
    "br",
    "hr",
    "table",
    "thead",
    "tbody",
    "tr",
    "th",
    "td",
    "div",
    "section",
    "article",
    "main",
    "header",
    "footer",
    "nav",
    "span",
    "small",
    "mark",
    "del",
    "ins",
    "q",
    "abbr",
    "time",
    "kbd",
    "var",
    "samp",
    "dl",
    "dt",
    "dd",
    "sub",
    "img",
    "figure",
    "figcaption",
    "picture",
    "source",
];

/// Class names checked against every selector of standardize, footnotes, callouts, code, math,
/// images and headings: none of them is one those steps act on.
const CLASSES: &[&str] = &[
    "note",
    "tip",
    "warning",
    "callout",
    "byline",
    "eyebrow",
    "content",
    "share",
    "hidden",
    "sm:hidden",
    "md:block",
    "wp-block-group",
    // standardizeCallouts' own markup, which only its preserve and attribute rules read.
    "callout-title",
    "callout-title-inner",
    "callout-content",
    // The figure rule's caption search reads these, as image_rules.rs ports it.
    "caption",
    "img-wrap",
];

const HEADINGS: &[&str] = &["h1", "h2", "h3", "h4", "h5", "h6"];

/// Ids or classes the footnote collectors look for, here or around the main content.
fn footnote_like(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    [
        "foot", "note", "ref", "cite", "fn", "bib", "ftn", "sidenote",
    ]
    .iter()
    .any(|k| l.contains(k))
}

/// FOOTNOTE_SECTION_RE.
fn footnote_heading(text: &str) -> bool {
    let words: Vec<&str> = text.split(js::is_space).filter(|w| !w.is_empty()).collect();
    let t = words.concat().to_lowercase();
    [
        "footnote",
        "footnotes",
        "endnote",
        "endnotes",
        "note",
        "notes",
        "reference",
        "references",
    ]
    .contains(&t.as_str())
}

fn attribute_ok(d: &Dom, el: usize, name: &str, value: &str) -> bool {
    let tag = d.tag(el);
    match name {
        "class" => value
            .split(js::is_space)
            .filter(|c| !c.is_empty())
            .all(|c| {
                CLASSES.contains(&c)
                    || crate::comments::written_class(c)
                    || (tag == "img" && ["lazy", "lazyload"].contains(&c))
                    // WordPress captions: only `p:has([class*="caption"])` and a figure's
                    // caption search read the word, and neither reaches one outside p and figure.
                    || (["wp-caption", "wp-caption-text"].contains(&c)
                        && d.closest(el, |x| matches!(d.tag(x), "p" | "figure") && x != el)
                            .is_none())
                    || (matches!(tag, "pre" | "code")
                        && c.strip_prefix("language-").is_some_and(|l| {
                            !l.is_empty()
                                && l.chars()
                                    .all(|x| x.is_ascii_lowercase() || x.is_ascii_digit())
                        }))
            }),
        "id" => {
            HEADINGS.contains(&tag)
                && !value.is_empty()
                && value
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                && !footnote_like(value)
        }
        "href" => {
            tag == "a"
                && !value.is_empty()
                && !value.contains(['#', '\\'])
                && !value.contains("cite_")
                && !value.contains("_ftn")
                // unwrapSpecialLinks unwraps the ones written `javascript:`, as they are.
                && (value.starts_with("javascript:")
                    || !js::trim(value)
                        .to_ascii_lowercase()
                        .starts_with("javascript:"))
        }
        "datetime" => tag == "time",
        // buildContentHtml's mark: only parseInternal's closest() reads it.
        "data-defuddle" => tag == "article" && value.is_empty(),
        // codeBlockRules' own mark, on a second pass.
        "data-lang" => tag == "code",
        "data-callout" | "data-callout-fold" => tag == "div",
        // convertLatexImages reads a backslash, raw or encoded, in a src or alt.
        "src" => {
            tag == "img" && !value.contains('\\') && !value.to_ascii_lowercase().contains("%5c")
        }
        "alt" => {
            tag == "img"
                && !value.contains('\u{a0}')
                && (!value.contains('\\') || html_markdown::math::frac(value).is_some())
        }
        "width" | "height" => tag == "img" && !value.contains("data:"),
        "srcset" => matches!(tag, "img" | "source") && !value.contains("data:"),
        // The lazy-image rule's, which it reads and drops.
        "data-src" | "data-srcset" | "loading" | "sizes" => tag == "img",
        "type" | "media" => tag == "source",
        "title" | "lang" | "dir" => true,
        // Event handlers: stripUnwantedAttributes drops them, and no step reads one.
        _ if name.to_ascii_lowercase().starts_with("on") => true,
        "start" => {
            tag == "ol"
                && !value.is_empty()
                && value.len() <= 9
                && value.chars().all(|c| c.is_ascii_digit())
        }
        _ => false,
    }
}

/// FOOTNOTE_MARKER_RE: `/^\[?\(?(\d{1,4})\)?\]?$/`.
fn footnote_marker(t: &str) -> bool {
    let t = t.strip_prefix('[').unwrap_or(t);
    let t = t.strip_prefix('(').unwrap_or(t);
    let t = t.strip_suffix(']').unwrap_or(t);
    let t = t.strip_suffix(')').unwrap_or(t);
    (1..=4).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit())
}

/// Before the removals: nothing in or around `main` that standardizeFootnotes collects as a
/// footnote, removes as a footnote list, or standardizeCallouts rewrites.
fn vouch_footnotes(d: &Dom, main: usize) -> Result<(), &'static str> {
    // adoptExternalFootnotes and the sidenote column look outside the main content.
    for el in d.descendants(BODY) {
        if d.is_element(el)
            && (d
                .attr(el, "id")
                .is_some_and(|v| v.to_ascii_lowercase().contains("footnote"))
                || d.attr(el, "class").is_some_and(|v| {
                    let l = v.to_ascii_lowercase();
                    l.contains("footnote") || l.contains("sidenote")
                }))
        {
            return Err("a footnote or sidenote section, which Defuddle's footnote pass reads");
        }
    }
    let mut all = vec![main];
    all.extend(d.descendants(main));
    for el in all {
        if !d.is_element(el) {
            continue;
        }
        let tag = d.tag(el);
        for (n, v) in d.attrs(el) {
            let l = v.to_ascii_lowercase();
            let bad = match n.as_str() {
                "id" => footnote_like(v),
                "class" => ["foot", "reference", "ltx_", "citation", "sidenote"]
                    .iter()
                    .any(|k| l.contains(k)),
                "role" => l.contains("doc-"),
                "data-definition" | "data-type" | "data-fn" | "data-component-name" => true,
                "href" => l.contains("_ftn") || l.contains("cite_"),
                _ => false,
            };
            if bad {
                return Err("an id, class or attribute Defuddle's footnote or callout pass reads");
            }
        }
        // A callout aside becomes a div before anything else reads it; the aside footnote
        // collector reads only one holding an ol[start].
        let callout_aside = tag == "aside"
            && d.attr(el, "class").is_some_and(|c| c.contains("callout"))
            && !d
                .element_children(el)
                .into_iter()
                .any(|c| d.tag(c) == "ol" && d.attr(c, "start").is_some());
        match tag {
            "aside" if callout_aside => {}
            "sup" | "aside" | "label" | "cite" => {
                return Err(
                    "sup, aside, label or cite, which Defuddle's footnote or callout pass reads",
                );
            }
            "a" if d.attr(el, "href").is_some_and(|h| h.contains('#'))
                && footnote_marker(js::trim(&d.text_content(el))) =>
            {
                return Err("a numbered fragment link, which Defuddle may read as a footnote");
            }
            "strong" | "b" => {
                let t = js::trim(&d.text_content(el)).to_owned();
                if !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()) {
                    return Err("a bold number, which Defuddle may read as a footnote marker");
                }
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
                if footnote_heading(js::trim(&d.text_content(el))) =>
            {
                return Err("a heading Defuddle's footnote pass reads as a notes section");
            }
            _ => {}
        }
    }
    Ok(())
}

/// Before standardizeContent: every node of `main` one the ported steps handle as Defuddle does.
fn vouch(d: &Dom, main: usize) -> Result<(), &'static str> {
    let mut all = vec![main];
    all.extend(d.descendants(main));
    for el in all {
        if d.is_text(el) {
            let t = d.data(el);
            if t.contains('$') || t.contains("\\(") || t.contains("\\[") {
                return Err("text a math step may read as LaTeX");
            }
            continue;
        }
        if !d.is_element(el) {
            continue;
        }
        let tag = d.tag(el);
        // A second pass meets the fraction convertLatexImages made; the math rule rebuilds it the
        // same, and in a paragraph no p before it makes inline math block.
        if d.closest(el, |x| x != el && d.tag(x) == "math").is_some() {
            continue;
        }
        if tag == "math" {
            if !html_markdown::math::is_frac_element(d, el) {
                return Err("math other than the vouched fraction");
            }
            if d.attr(el, "display") == Some("inline")
                && d.parent(el).is_none_or(|p| d.tag(p) != "p")
            {
                return Err("inline math outside a paragraph, which the math rule may make block");
            }
            continue;
        }
        if el != main && !TAGS.contains(&tag) {
            return Err(
                "an element outside the vouched set (images, media, sup, aside, figure, svg, math, forms, custom elements)",
            );
        }
        if el != main {
            for (n, v) in d.attrs(el) {
                if !attribute_ok(d, el, n, v) {
                    return Err("an attribute or class outside the vouched set");
                }
            }
        }
        let inside = |t: &[&str]| {
            d.parent(el)
                .and_then(|p| d.closest(p, |x| t.contains(&d.tag(x))))
                .is_some()
        };
        match tag {
            "a" if inside(HEADINGS) || inside(&["a"]) || !d.select(el, HEADINGS).is_empty() => {
                return Err("a link in a heading, a link or around a heading");
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
                if footnote_heading(js::trim(&d.text_content(el))) =>
            {
                return Err("a heading Defuddle's footnote pass reads as a notes section");
            }
            "strong" | "b" => {
                let t = js::trim(&d.text_content(el)).to_owned();
                if !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()) {
                    return Err("a bold number, which Defuddle may read as a footnote marker");
                }
            }
            "pre" => {
                if inside(&["pre", "code"]) {
                    return Err("pre inside pre or code");
                }
                for x in d.descendants(el) {
                    let ok = !d.is_element(x)
                        || match d.tag(x) {
                            "br" => true,
                            "span" => d.attrs(x).iter().all(|(n, _)| n == "class"),
                            // codeBlockRules' own mark, on a second pass.
                            "code" => d
                                .attrs(x)
                                .iter()
                                .all(|(n, _)| n == "class" || n == "data-lang"),
                            _ => false,
                        };
                    if !ok {
                        return Err("markup inside pre other than br, spans and code");
                    }
                }
            }
            "code" if !d.select(el, &["pre"]).is_empty() => return Err("pre in code"),
            "sub" if inside(&["pre"]) => return Err("sub in pre"),
            "img" if inside(&["span"]) => {
                return Err("an image in a span, which imageRules rebuild");
            }
            // The math rule reads a p before the math it makes as block display; in a paragraph
            // no p comes before it.
            "img"
                if d.attr(el, "alt").is_some_and(|a| a.contains('\\'))
                    && d.parent(el).is_none_or(|p| d.tag(p) != "p") =>
            {
                return Err("a LaTeX image outside a paragraph");
            }
            "figure" => vouch_figure(d, el)?,
            "p" if sel!(r#"[class*="caption"]"#).first(d, el).is_some() => vouch_figure(d, el)?,
            "source" if d.parent(el).is_none_or(|p| d.tag(p) != "picture") => {
                return Err("a source outside a picture");
            }
            _ => {}
        }
    }
    Ok(())
}

/// standardizeElements' convertLatexImages for the alts vouch lets through (`\frac` of two
/// letters): the image becomes the math element temml's MathML gives, as the math rule then
/// rewrites it; block when it is its paragraph's only node.
fn convert_latex_images(d: &mut Dom, main: usize) {
    for img in d.select(main, &["img"]) {
        let alt = d.attr(img, "alt").unwrap_or_default().to_owned();
        if !alt.contains('\\') {
            continue;
        }
        let block = d
            .parent(img)
            .is_some_and(|p| d.tag(p) == "p" && d.children(p).len() == 1);
        let math = html_markdown::math::frac_element(d, &alt, block);
        d.replace_with(img, &[math]);
    }
}

/// image_rules.rs runs before standardizeSpaces and the heading steps, which Defuddle runs first:
/// a figure, or a paragraph the figure rule reads, holds no no-break space and no heading for
/// them to change.
fn vouch_figure(d: &Dom, fig: usize) -> Result<(), &'static str> {
    for x in d.descendants(fig) {
        if HEADINGS.contains(&d.tag(x))
            || d.children(x)
                .into_iter()
                .any(|t| d.is_text(t) && d.data(t).contains('\u{a0}'))
        {
            return Err("a heading or a no-break space in a figure");
        }
    }
    if d.children(fig)
        .into_iter()
        .any(|t| d.is_text(t) && d.data(t).contains('\u{a0}'))
    {
        return Err("a heading or a no-break space in a figure");
    }
    Ok(())
}

/// standardizeFootnotes and standardizeCallouts on `main`: `vouch_footnotes` lets through no
/// footnote, so only the footnote pass's removeOrphanedDividers acts; then the callouts.
pub fn footnotes_and_callouts(d: &mut Dom, main: usize) -> Result<(), &'static str> {
    vouch_footnotes(d, main)?;
    html_markdown::standardize::remove_orphaned_dividers(d, main);
    crate::callouts::standardize_callouts(d, main);
    Ok(())
}

/// standardizeContent on `main`.
pub fn standardize_content(d: &mut Dom, main: usize, title: &str) -> Result<(), &'static str> {
    vouch(d, main)?;
    convert_latex_images(d, main);
    crate::image_rules::image_rules(d, main)?;
    html_markdown::standardize::standardize(d, main, title);
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::defuddle::Defuddle;

    fn page(body: &str) -> Result<String, &'static str> {
        let html = format!(
            "<!DOCTYPE html><html><head><title>Copper notes</title></head><body><article><h1>Copper notes</h1>{body}</article></body></html>"
        );
        let mut p = Defuddle::new(&html, "https://example.org/a")?;
        p.parse(true).map(|r| r.content)
    }

    #[test]
    fn standardizes_what_it_vouches_for() {
        let words = "river lantern orbit cedar maple ".repeat(50);
        let got = page(&format!(
            "<hr><div><p>{words}</p></div><h1>Next</h1><pre><code class=\"language-js\">x()</code></pre>"
        ))
        .unwrap();
        assert!(got.starts_with("<article><p>river"), "{got}");
        assert!(got.contains("<h2>Next</h2>"), "{got}");
        assert!(
            got.contains(r#"<code class="language-js" data-lang="js">"#),
            "{got}"
        );
    }

    #[test]
    fn rebuilds_a_figure_with_a_caption() {
        let words = "river lantern orbit cedar maple ".repeat(50);
        let got = page(&format!(
            "<p>{words}</p><figure><img src=\"/a.png\" alt=\"a copper lantern\"><img src=\"/b.png\" alt=\"\"></figure><figure><img src=\"/c.png\" alt=\"short\"></figure>"
        ))
        .unwrap();
        assert!(
            got.contains(r#"<figure><img src="https://example.org/a.png" alt="a copper lantern"> <figcaption>a copper lantern</figcaption></figure>"#),
            "{got}"
        );
        assert!(
            got.contains(r#"<figure><img src="https://example.org/c.png" alt="short"></figure>"#),
            "{got}"
        );
    }

    #[test]
    fn names_what_it_does_not() {
        let words = "river lantern orbit cedar maple ".repeat(50);
        for extra in [
            "<p>See<sup>1</sup></p>",
            "<h2>Notes</h2><p>x</p>",
            "<p><span class=\"katex\">x</span></p>",
            "<p><span><img src=\"/a.png\" alt=\"a\"></span></p>",
            "<p><video src=\"/a.mp4\"></video></p>",
        ] {
            assert!(page(&format!("<p>{words}</p>{extra}")).is_err(), "{extra}");
        }
    }
}
