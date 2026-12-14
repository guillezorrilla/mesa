//! web.ts `readablePage`: a whole web page's main content, cleaned by Defuddle, as Markdown.

use crate::defuddle::{Defuddle, Options};

/// `{ title, markdown }` of `html` fetched from `url`: Defuddle's first pass (standardize on), then
/// its content through htmlToMarkdown.
pub fn readable_page(html: &str, url: &str) -> (String, String) {
    let mut page = Defuddle::new(html, url);
    let content = page.parse(true).content;
    let title = html_markdown::js::trim(&page.metadata.title).to_owned();
    (title, html_to_markdown(&content, url))
}

/// html-markdown.ts `htmlToMarkdown` of a first pass's content: the same Defuddle, FAITHFUL, on a
/// page holding it, then its Markdown. keepTaskBoxes has nothing to do: the first pass keeps no
/// task item marks and no inputs.
fn html_to_markdown(content: &str, url: &str) -> String {
    if html_markdown::js::trim(content).is_empty() {
        return String::new();
    }
    let page = format!("<!doctype html><html><head></head><body>{content}</body></html>");
    let html = Defuddle::new(&page, url)
        .parse_with(Options::faithful())
        .content;
    html_markdown::convert::content_markdown(&html)
}

#[cfg(test)]
mod tests {
    use super::readable_page;

    #[test]
    fn a_page_as_markdown() {
        let words = "river lantern orbit cedar maple ".repeat(50);
        let html = format!(
            "<!DOCTYPE html><html><head><title>Copper notes</title></head><body><nav><a href=\"/\">Home</a></nav><article><h1>Copper notes</h1><p>{words}<a href=\"/x\">link</a></p></article></body></html>"
        );
        let (title, md) = readable_page(&html, "https://example.org/a/b");
        assert_eq!(title, "Copper notes");
        assert!(md.starts_with("river lantern"), "{md}");
        assert!(md.ends_with("[link](https://example.org/x)"), "{md}");
        // A page another site extractor would claim reads through the generic extraction.
        assert!(
            readable_page(&html, "https://www.reddit.com/r/b")
                .1
                .starts_with("river lantern")
        );
    }

    #[test]
    fn noscript_images_and_react_srcset() {
        let words = "river lantern orbit cedar maple ".repeat(50);
        let html = format!(
            "<!DOCTYPE html><html><head><title>Copper notes</title></head><body><article><h1>Copper notes</h1><p>{words}</p><p><img src=\"data:image/gif;base64,R0lG\" alt=\"lamp\"><noscript><img src=\"/real.jpg\" alt=\"lamp\"></noscript></p><p><img srcSet=\"https://example.org/b.jpg 2x\" src=\"/b.jpg\" alt=\"bulb\"></p></article></body></html>"
        );
        let (_, md) = readable_page(&html, "https://example.org/a/b");
        assert!(
            md.ends_with(
                "![lamp](https://example.org/real.jpg)\n\n![bulb](https://example.org/b.jpg)"
            ),
            "{md}"
        );
    }

    #[test]
    fn callouts_as_obsidian_callouts() {
        let words = "river lantern orbit cedar maple ".repeat(50);
        let html = format!(
            "<!DOCTYPE html><html><head><title>Copper notes</title></head><body><article><h1>Copper notes</h1><p>{words}</p><div class=\"admonition warning\"><p class=\"admonition-title\">Mind the gap</p><p>Keep left.</p></div><div class=\"markdown-alert markdown-alert-tip\"><p class=\"markdown-alert-title\">Tip</p><p>Go <a href=\"javascript:void(0)\" onclick=\"go()\">slow</a>.</p></div></article></body></html>"
        );
        let (_, md) = readable_page(&html, "https://example.org/a/b");
        assert!(
            md.ends_with("> [!warning] Mind the gap\n> Keep left.\n\n> [!tip] Tip\n> Go slow."),
            "{md}"
        );
    }

    #[test]
    fn footnotes_and_math() {
        let words = "river lantern orbit cedar maple ".repeat(50);
        let html = format!(
            "<!DOCTYPE html><html><head><title>Copper notes</title></head><body><article><h1>Copper notes</h1><p>{words}</p><p>Tide<sup id=\"fnref:1\"><a href=\"#fn:1\" class=\"footnote-ref\">1</a></sup></p><p>Sum <math><mi>x</mi><mo>=</mo><mfrac><mi>a</mi><mi>b</mi></mfrac></math> here</p><svg viewBox=\"0 0 8 8\"><text x=\"1\" y=\"5\">dial</text><path d=\"M0 0h8\"></path></svg><div class=\"footnotes\"><hr><ol><li id=\"fn:1\"><p>Moon pull. <a href=\"#fnref:1\" class=\"reversefootnote\">&#8617;</a></p></li></ol></div></article></body></html>"
        );
        let (_, md) = readable_page(&html, "https://example.org/a/b");
        assert!(md.contains("Tide[^1]"), "{md}");
        assert!(md.contains("[^1]: Moon pull."), "{md}");
        assert!(md.contains("Sum $x = \\frac{a}{b}$ here"), "{md}");
    }
}
