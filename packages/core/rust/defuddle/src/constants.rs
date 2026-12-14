//! constants.ts: the lists the steps read.

/// ENTRY_POINT_ELEMENTS: where main content is looked for, the most likely first.
pub const ENTRY_POINT_ELEMENTS: &[&str] = &[
    "#post",
    ".post-content",
    ".post-body",
    ".article-content",
    "#article-content",
    ".js-article-content",
    ".article_post",
    ".article-wrapper",
    ".entry-content",
    ".content-article",
    ".instapaper_body",
    ".post",
    ".markdown-body",
    "article",
    "[role=\"article\"]",
    "main",
    "[role=\"main\"]",
    ".article-body",
    "#content",
    "body",
];

pub const BLOCK_ELEMENTS_SELECTOR: &str =
    "div,section,article,main,aside,header,footer,nav,content";

pub const FOOTNOTE_INLINE_REFERENCES: &str = "sup.reference,cite.ltx_cite,sup[id^=\"fnr\"],span[id^=\"fnr\"],span[class*=\"footnote_ref\"],span[class*=\"footnote-ref\"],span.footnote-link,a.citation,a[id^=\"ref-link\"],a[href^=\"#fn\"],a[href^=\"#cite\"],a[href^=\"#reference\"],a[href^=\"#footnote\"],a[href^=\"#r\"],a[href^=\"#b\"],a[href*=\"cite_note\"],a[href*=\"cite_ref\"],a.footnote-anchor,span.footnote-hovercard-target a,a[role=\"doc-biblioref\"],a[id^=\"fnref\"],a[id^=\"ref-link\"],sup.footnoteref,sup.footnote-reference,sup[data-fn] > a[href^=\"#\"],sup[id^=\"ftnt_ref\"] a[href^=\"#ftnt\"],span.easy-footnote > a[href^=\"#easy-footnote-bottom-\"],a.footnote[href^=\"#\"],a[data-type=\"noteref\"]";

pub const FOOTNOTE_LIST_SELECTORS: &str = "div.footnote ol,div.footnotes ol,div[role=\"doc-endnotes\"],div[role=\"doc-footnotes\"],ol.footnotes-list,ol.footnotes,ol.references,ol[class*=\"article-references\"],section.footnotes ol,section[role=\"doc-endnotes\"],section[role=\"doc-footnotes\"],section[role=\"doc-bibliography\"],ul.footnotes-list,ul.ltx_biblist,div.footnote[data-component-name=\"FootnoteToDOM\"],div.footnotes-footer,div.footnote-definitions,div.footnote-definition,ol.wp-block-footnotes,ol.easy-footnotes-wrapper,div.footnotes-segment,#footnotes";

/// A selector this crate writes, parsed once.
macro_rules! sel {
    ($s:expr) => {{
        static SEL: std::sync::OnceLock<html_markdown::css::Selector> = std::sync::OnceLock::new();
        SEL.get_or_init(|| html_markdown::css::parse($s).expect("a supported selector"))
    }};
}
pub(crate) use sel;
