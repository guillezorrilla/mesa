//! What the converter vouches for, checked before and after Defuddle's steps: the elements,
//! attributes and classes Atlassian renders that no step of Defuddle's beyond those ported acts on,
//! the page URL no site extractor claims, no metadata Defuddle would read from the body (an
//! author or a date near a heading), and a final tree that domino's HTML5 parse of its HTML
//! rebuilds as it is.

use crate::dom::{BODY, Dom};
use crate::js;

/// Class names checked against Defuddle's selectors: none of them is one it acts on.
const CLASSES: &[&str] = &[
    "external-link",
    "confluenceTable",
    "confluenceTh",
    "confluenceTd",
    "user-hover",
    "confluence-userlink",
    "user-mention",
    "checked",
    "image-wrap",
    "emoticon",
    "confluence-embedded-image",
    "confluence-embedded-file-wrapper",
    "panel",
    "panelContent",
    "panelHeader",
    "code",
    "codeContent",
    "codeHeader",
    "preformatted",
    "preformattedContent",
    "pdl",
    "inline-task-list",
    "alternate",
    "wiki-content",
    "table-wrap",
    "relative-table",
    "error",
    "status-macro",
    "aui-lozenge",
    "confluence-information-macro",
    "confluence-information-macro-note",
    "confluence-information-macro-information",
    "confluence-information-macro-tip",
    "confluence-information-macro-warning",
    "confluence-information-macro-body",
    "jira-issue-macro",
    "highlight-grey",
    "conf-macro",
    "output-block",
    "output-inline",
    "syntaxhighlighter-pre",
    "aui-icon",
    "aui-icon-small",
    "aui-iconfont-info",
    "aui-iconfont-approve",
    "aui-iconfont-warning",
    "aui-iconfont-error",
    "confluence-information-macro-icon",
    "aui-lozenge-success",
    "aui-lozenge-current",
    "aui-lozenge-error",
    "aui-lozenge-complete",
    "aui-lozenge-moved",
    "aui-lozenge-subtle",
    "confluence-embedded-manual-size",
    "confluence-content-image-border",
    "issue-link",
    // Defuddle's callouts, which its Markdown callout rule reads.
    "callout",
    "callout-title",
    "callout-title-inner",
    "callout-content",
];

const DATA: &[&str] = &[
    "data-account-id",
    "data-inline-task-id",
    "data-inline-tasks-content-id",
    "data-linked-resource-id",
    "data-linked-resource-version",
    "data-linked-resource-type",
    "data-linked-resource-default-alias",
    "data-linked-resource-content-type",
    "data-linked-resource-container-id",
    "data-linked-resource-container-version",
    "data-base-url",
    "data-image-src",
    "data-image-height",
    "data-image-width",
    "data-unresolved-comment-count",
    "data-media-id",
    "data-media-type",
    "data-username",
    "data-user-key",
    "data-highlight-colour",
    "data-colwidth",
    "data-layout",
    "data-table-width",
    "data-macro-name",
    "data-macro-id",
    "data-panel-type",
    "data-local-id",
    "data-hasbody",
    "data-syntaxhighlighter-params",
    "data-theme",
    "data-location",
    "data-issue-key",
];

fn attribute_ok(d: &Dom, el: usize, name: &str, value: &str) -> bool {
    let tag = d.tag(el);
    match name {
        "class" => value.split_ascii_whitespace().all(|c| {
            CLASSES.contains(&c)
                || ((tag == "pre" || tag == "code")
                    && (c.strip_prefix("code-").or(c.strip_prefix("language-")))
                        .is_some_and(|l| !l.is_empty() && l.chars().all(|x| x.is_ascii_lowercase() || x.is_ascii_digit())))
                // Jira's highlighted code: the pre's text alone is kept.
                || (tag == "span"
                    && c.starts_with("code-")
                    && d.closest(el, |x| d.tag(x) == "pre").is_some())
        }),
        "style" => {
            let v = value.to_ascii_lowercase();
            tag != "code" && !(tag == "span" && v.contains("block"))
        }
        "title" | "dir" | "lang" => true,
        "draggable" | "srcset" => tag == "img",
        "data-latex" | "display" | "xmlns" => tag == "math",
        "data-callout" | "data-callout-fold" => tag == "div",
        // codeBlockRules' own mark on a web page's first pass.
        "data-lang" => tag == "code",
        _ if DATA.contains(&name) => true,
        "href" | "rel" | "target" | "name" => tag == "a" && !(name == "rel" && value.contains("author")),
        "src" | "alt" | "width" | "height" | "border" | "align" | "hspace" | "vspace" => {
            tag == "img" || (matches!(name, "width" | "align" | "border") && matches!(tag, "table" | "td" | "th" | "col"))
        }
        "start" => tag == "ol" && value.len() <= 9 && value.chars().all(|c| c.is_ascii_digit()),
        "type" => matches!(tag, "ol" | "ul") || (tag == "input" && value == "checkbox"),
        "checked" => tag == "input",
        "valign" | "nowrap" | "scope" => matches!(tag, "td" | "th"),
        "cellpadding" | "cellspacing" => tag == "table",
        "color" | "face" | "size" => tag == "font",
        "id" => {
            matches!(tag, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
                && !value.is_empty()
                && value.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
                && !["fn", "footnote", "ref", "cite", "note", "bib"].iter().any(|p| value.to_ascii_lowercase().starts_with(p))
        }
        _ => false,
    }
}

/// The month names parseDateText reads.
const MONTHS: &[&str] = &[
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// The input: `Ok(title)` (getBestTitle's first h1, cleanTitle having nothing to cut) when every
/// node is one this port vouches for.
pub fn input(d: &Dom, base: &crate::url::Base) -> Result<String, &'static str> {
    let all = d.descendants(BODY);
    // _deduplicateImages: images sharing an alt but not a src, or one beside a linked image.
    let mut alts: Vec<(String, String)> = Vec::new();
    for &el in &all {
        let tag = d.tag(el);
        for (n, v) in d.attrs(el) {
            if !attribute_ok(d, el, n, v) {
                return Err("an attribute or class outside the vouched set");
            }
        }
        let inside = |t: &[&str]| {
            d.parent(el)
                .and_then(|p| d.closest(p, |x| t.contains(&d.tag(x))))
                .is_some()
        };
        match tag {
            "a" => {
                let href = d.attr(el, "href").unwrap_or_default();
                if href.contains("/author/") {
                    return Err("an author link, which Defuddle reads as metadata");
                }
                if !href.is_empty() && base.resolve(href).is_none_or(|h| h.contains("#fnref")) {
                    return Err(
                        "an href the URL subset cannot resolve (a fragment-only one, which Defuddle may read as a footnote, included)",
                    );
                }
                // Jira's empty `<a name>` anchor in a heading is no permalink: the heading keeps its text.
                let anchor = href.is_empty() && d.first_child(el).is_none();
                if (inside(&["h1", "h2", "h3", "h4", "h5", "h6"]) && !anchor)
                    || inside(&["a"])
                    || !d
                        .select(el, &["h1", "h2", "h3", "h4", "h5", "h6", "a"])
                        .is_empty()
                {
                    return Err("a link nested in a link or a heading, or around one");
                }
            }
            "img" => {
                let src = d.attr(el, "src").unwrap_or_default();
                let alt = js::trim(d.attr(el, "alt").unwrap_or_default());
                if (!src.is_empty() && base.resolve(src).is_none())
                    || embed(src)
                    || src.to_ascii_lowercase().contains("%5c")
                    || latex_like(d.attr(el, "alt").unwrap_or_default())
                    || !lone_in_span(d, el)
                    || (!alt.is_empty() && alts.iter().any(|(a, s)| a == alt && s != src))
                    || beside_linked_image(d, el)
                {
                    return Err(
                        "an image Defuddle treats apart (a span around it with more in it, a caption, embed, LaTeX, an alt shared with another src, an image beside a linked one, or a src the URL subset cannot resolve)",
                    );
                }
                alts.push((alt.to_owned(), src.to_owned()));
                if d.attr(el, "srcset")
                    .is_some_and(|s| !resolved_srcset(s, base))
                {
                    return Err("a srcset other than absolute entries, each with its descriptor");
                }
            }
            "figure" => figure(d, el)?,
            "math" if !crate::math::is_frac_element(d, el) => {
                return Err("math other than the vouched fraction");
            }
            // The math rule runs again and reads a p before inline math as block display; in a
            // paragraph no p comes before it.
            "math"
                if d.attr(el, "display") == Some("inline")
                    && d.parent(el).is_none_or(|p| d.tag(p) != "p") =>
            {
                return Err("inline math outside a paragraph, which the math rule may make block");
            }
            "input" if d.attr(el, "type") != Some("checkbox") => return Err("input"),
            "pre" => {
                if inside(&["pre", "code"]) {
                    return Err("pre inside pre or code");
                }
                for x in d.descendants(el) {
                    let ok = match d.tag(x) {
                        "br" => true,
                        "span" => d.attrs(x).iter().all(|(n, _)| n == "class"),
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
            "sup" | "sub" if inside(&["pre"]) => return Err("sup in pre"),
            _ => {}
        }
    }
    // Defuddle's metadata: an author or a date read near the first heading would be cut.
    let h1 = all.iter().copied().find(|&n| d.tag(n) == "h1");
    if h1.is_some() {
        for &el in &all {
            let text = d.text_content(el).replace('\u{a0}', " ");
            let text = js::trim(&text);
            let lower = text.to_lowercase();
            if lower.starts_with("by") && lower[2..].starts_with(js::is_space) {
                return Err("a byline Defuddle reads as an author");
            }
            if MONTHS.iter().any(|m| lower.contains(m))
                && lower
                    .as_bytes()
                    .windows(4)
                    .any(|w| w.iter().all(u8::is_ascii_digit))
            {
                return Err("a date Defuddle reads as published");
            }
        }
    }
    let title = h1
        .map(|h| js::trim(&d.text_content(h)).to_owned())
        .unwrap_or_default();
    if placeholder(&title) {
        return Ok(String::new());
    }
    // cleanTitle's separator splits are the original's to make.
    let words: Vec<&str> = title.split(js::is_space).collect();
    if words
        .iter()
        .any(|w| ["|", "/", "\u{b7}", "-", "\u{2013}", "\u{2014}"].contains(w))
    {
        return Err("a title cleanTitle would cut");
    }
    Ok(title)
}

/// _deduplicateImages' last loop reads an image outside links, figures and noscript whose parent
/// holds a linked image directly: it goes when the link's href is its src.
fn beside_linked_image(d: &Dom, img: usize) -> bool {
    d.closest(img, |x| matches!(d.tag(x), "a" | "figure" | "noscript"))
        .is_none()
        && d.parent(img).is_some_and(|p| {
            d.element_children(p).into_iter().any(|a| {
                d.tag(a) == "a" && d.attr(a, "href").is_some() && !d.select(a, &["img"]).is_empty()
            })
        })
}

/// An image outside spans, or alone in one (the only span around it) whose caption search finds
/// nothing: imageRules' `span:has(img)` turns that span into the image.
fn lone_in_span(d: &Dom, img: usize) -> bool {
    let Some(parent) = d.parent(img) else {
        return true;
    };
    let spans = d.closest(img, |x| x != img && d.tag(x) == "span");
    if spans.is_none() {
        return true;
    }
    let above = d
        .parent(parent)
        .and_then(|p| d.closest(p, |x| d.tag(x) == "span"));
    d.tag(parent) == "span"
        && above.is_none()
        && d.element_children(parent) == [img]
        && !crate::standardize::meaningful_caption(d.attr(img, "alt").unwrap_or_default())
}

/// A srcset as Defuddle's resolveRelativeUrls writes it: `url descriptor` entries joined by
/// `, `, each URL one resolving to itself, so a second resolve leaves it as it is.
fn resolved_srcset(srcset: &str, base: &crate::url::Base) -> bool {
    srcset.split(", ").all(|entry| {
        let mut parts = entry.split(' ');
        let (Some(url), Some(descriptor), None) = (parts.next(), parts.next(), parts.next()) else {
            return false;
        };
        let number = descriptor.strip_suffix(['w', 'x']).is_some_and(|n| {
            !n.is_empty()
                && n.split('.').count() <= 2
                && n.split('.')
                    .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        });
        number
            && !url.is_empty()
            && !url.contains([',', '\t', '\n'])
            && base.resolve(url).as_deref() == Some(url)
    })
}

/// A figure imageRules' figure rule leaves as it is and Defuddle's Turndown figure rule reads:
/// one image, then at most a figcaption of plain text, trimmed, whose caption is rebuilt the
/// same; with no figcaption, an alt the rule would not take for one.
fn figure(d: &Dom, fig: usize) -> Result<(), &'static str> {
    // Blank text between them: the rule drops it, and the Turndown rule never reads it.
    let kids: Vec<usize> = d
        .children(fig)
        .into_iter()
        .filter(|&k| !(d.is_text(k) && js::trim(d.data(k)).is_empty()))
        .collect();
    let shape = match kids.as_slice() {
        [img] => {
            d.tag(*img) == "img"
                && !crate::standardize::meaningful_caption(d.attr(*img, "alt").unwrap_or_default())
        }
        [img, cap] => {
            let text = d.children(*cap);
            d.tag(*img) == "img"
                && d.tag(*cap) == "figcaption"
                && d.attrs(*cap).is_empty()
                && match text.as_slice() {
                    [] => true,
                    [t] => {
                        let s = d.data(*t);
                        d.is_text(*t) && js::trim(s) == s && !s.contains(['<', '&'])
                    }
                    _ => false,
                }
        }
        _ => false,
    };
    if !shape {
        return Err("a figure other than one image and a plain-text figcaption");
    }
    Ok(())
}

/// isPlaceholderValue.
fn placeholder(s: &str) -> bool {
    let mut chars = s.chars();
    s.contains(['{', '}'])
        || (chars.next() == Some('#') && chars.next().is_some_and(|c| c.is_ascii_alphabetic()))
        || !s.chars().any(char::is_alphanumeric)
}

/// LOOKS_LIKE_LATEX_RE.
fn latex_like(alt: &str) -> bool {
    let chars: Vec<char> = alt.chars().collect();
    chars
        .windows(3)
        .any(|w| w[0] == '\\' && w[1].is_ascii_alphabetic() && w[2].is_ascii_alphabetic())
}

/// embedToMarkdown's filter: a src from YouTube or X.
fn embed(src: &str) -> bool {
    [
        "youtube.com",
        "youtube-nocookie.com",
        "youtu.be",
        "twitter.com",
        "x.com",
    ]
    .iter()
    .any(|s| src.contains(s))
}

/// No site extractor of the registry claims the page: an Atlassian host, and none of the URL
/// patterns that match on the path.
pub fn extractor_free(url: &str) -> Result<(), &'static str> {
    let host = url
        .split("://")
        .nth(1)
        .and_then(|rest| rest.split(['/', '?', '#']).next())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    // findExtractor: a string pattern matches when the hostname includes it.
    let domains = [
        "x.com",
        "twitter.com",
        "mail.google.com",
        "reddit.com",
        "youtube.com",
        "youtu.be",
        "bilibili.com",
        "news.ycombinator.com",
        "claude.ai",
        "github.com",
        "linkedin.com",
        "threads.net",
        "threads.com",
        "bsky.app",
        "medium.com",
        "wiki.c2.com",
        "substack.com",
        "nytimes.com",
        "wikipedia.org",
        "leetcode.com",
        "lwn.net",
    ];
    if !host.ends_with(".atlassian.net") || domains.iter().any(|d| host.contains(d)) {
        return Err("a page URL that is not an Atlassian site");
    }
    let path_patterns = [
        "x.com/",
        "youtube.com/watch?v=",
        "youtu.be/",
        "www.bilibili.com/video/BV",
        ".medium.com",
    ];
    if path_patterns.iter().any(|p| url.contains(p)) {
        return Err("a page URL a site extractor claims");
    }
    // `/\/@[^/]+\/\d+/` and `/\/t\/[^/]+\/\d+/`.
    for marker in ["/@", "/t/"] {
        let mut rest = url;
        while let Some(i) = rest.find(marker) {
            let after = &rest[i + marker.len()..];
            if let Some(slash) = after.find('/')
                && slash > 0
                && after[slash + 1..].starts_with(|c: char| c.is_ascii_digit())
            {
                return Err("a page URL a site extractor claims");
            }
            rest = &rest[i + 1..];
        }
    }
    Ok(())
}

const HTML5_BLOCKS: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "center",
    "details",
    "dialog",
    "dir",
    "div",
    "dl",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "header",
    "hgroup",
    "hr",
    "main",
    "menu",
    "nav",
    "ol",
    "p",
    "pre",
    "section",
    "summary",
    "table",
    "ul",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "li",
    "dd",
    "dt",
    "form",
    "listing",
    "xmp",
];

/// The tree Turndown receives is the one domino rebuilds from its HTML: no nesting the HTML5
/// algorithm would move, and tables in their plain structure.
pub fn stable(d: &Dom) -> Result<(), &'static str> {
    for el in d.descendants(BODY) {
        let tag = d.tag(el);
        let parent = d.parent(el).map(|p| d.tag(p)).unwrap_or_default();
        let ancestor = |t: &[&str]| {
            d.parent(el)
                .and_then(|p| d.closest(p, |x| t.contains(&d.tag(x))))
                .is_some()
        };
        if HTML5_BLOCKS.contains(&tag) && ancestor(&["p"]) {
            return Err("a block inside p, which HTML5 parsing moves");
        }
        if tag == "a" && ancestor(&["a"]) {
            return Err("a link inside a link, which HTML5 parsing splits");
        }
        let ok = match tag {
            "li" => matches!(parent, "ul" | "ol"),
            "tr" => matches!(parent, "table" | "thead" | "tbody"),
            "td" | "th" => parent == "tr",
            "thead" | "tbody" | "colgroup" => parent == "table",
            "col" => parent == "colgroup",
            "table" => {
                let kids = d.element_children(el);
                let thead = kids.iter().position(|&k| d.tag(k) == "thead");
                thead.is_none_or(|t| kids[..t].iter().all(|&k| d.tag(k) == "colgroup"))
                    && kids.iter().filter(|&&k| d.tag(k) == "thead").count() <= 1
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                !ancestor(&["h1", "h2", "h3", "h4", "h5", "h6"])
            }
            "pre" => d
                .first_child(el)
                .is_none_or(|c| !(d.is_text(c) && d.data(c).starts_with('\n'))),
            _ => true,
        };
        if !ok {
            return Err("table or list structure HTML5 parsing rebuilds");
        }
        // Text in a table's structure, outside its cells, is moved by the HTML5 parse.
        if matches!(tag, "table" | "thead" | "tbody" | "tr" | "colgroup") {
            for c in d.children(el) {
                if d.is_text(c)
                    && !d
                        .data(c)
                        .chars()
                        .all(|ch| matches!(ch, ' ' | '\t' | '\n' | '\u{c}'))
                {
                    return Err("text or elements HTML5 parsing moves out of a table");
                }
                if d.is_element(c)
                    && !matches!(
                        d.tag(c),
                        "thead" | "tbody" | "tr" | "td" | "th" | "colgroup" | "col"
                    )
                {
                    return Err("elements HTML5 parsing moves out of a table");
                }
            }
        }
    }
    Ok(())
}
