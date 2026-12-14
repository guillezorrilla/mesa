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

/// html-markdown.ts `htmlToMarkdown`: `html` as Markdown, all of it, its relative links made
/// absolute against `url`: keepTaskBoxes, then Defuddle FAITHFUL on a page holding it.
pub fn html_to_markdown(html: &str, url: &str) -> String {
    if html_markdown::js::trim(html).is_empty() {
        return String::new();
    }
    let page = format!("<!doctype html><html><head></head><body>{html}</body></html>");
    let mut doc = html_markdown::parse::parse_document(&page);
    html_markdown::convert::keep_task_boxes(&mut doc);
    let content = Defuddle::from_doc(doc, url)
        .parse_with(Options::faithful())
        .content;
    html_markdown::convert::content_markdown(&content)
}

#[cfg(test)]
mod tests {
    use super::{html_to_markdown, readable_page};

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
    fn task_boxes_as_node_writes_them() {
        let html = r#"<ul class="contains-task-list"><li class="task-list-item"><input type="checkbox" class="task-list-item-checkbox" disabled> Todo</li><li class="task-list-item"><input type="checkbox" class="task-list-item-checkbox" checked disabled> Done</li></ul><ol><li class="task-list-item"><input type="checkbox" checked=""> one</li></ol><p>Mid <input type="checkbox"> box</p>"#;
        assert_eq!(
            html_to_markdown(html, "https://github.com/o/r/issues/1"),
            "- [ ] Todo\n- [x] Done\n1. \\[x\\] one\n\nMid \\[ \\] box"
        );
        assert_eq!(
            html_to_markdown(
                r##"<p><a href="?page=2">next</a> <a href="#top">top</a> <a href="?">q</a></p>"##,
                "https://acme.atlassian.net/wiki/spaces/S/pages/1?x=1#h"
            ),
            "[next](https://acme.atlassian.net/wiki/spaces/S/pages/1?page=2) [top](#top) [q](https://acme.atlassian.net/wiki/spaces/S/pages/1?)"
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
