//! web.ts `readablePage`: a whole web page's main content, cleaned by Defuddle, as Markdown.

use crate::defuddle::Defuddle;

/// `{ title, markdown }` of `html` fetched from `url`: Defuddle's first pass (standardize on), then
/// its content through htmlToMarkdown. `Err` names what is not vouched for.
pub fn readable_page(html: &str, url: &str) -> Result<(String, String), &'static str> {
    let mut page = Defuddle::new(html, url)?;
    let content = page.parse(true)?.content;
    let title = html_markdown::js::trim(&page.metadata.title).to_owned();
    // Defuddle::new settled that no site extractor claims the URL.
    let markdown = html_markdown::convert::unclaimed(&content, url)?;
    Ok((title, markdown))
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
        let (title, md) = readable_page(&html, "https://example.org/a/b").unwrap();
        assert_eq!(title, "Copper notes");
        assert!(md.starts_with("river lantern"), "{md}");
        assert!(md.ends_with("[link](https://example.org/x)"), "{md}");
        assert!(readable_page(&html, "https://www.reddit.com/r/b").is_err());
    }

    #[test]
    fn noscript_images_and_react_srcset() {
        let words = "river lantern orbit cedar maple ".repeat(50);
        let html = format!(
            "<!DOCTYPE html><html><head><title>Copper notes</title></head><body><article><h1>Copper notes</h1><p>{words}</p><p><img src=\"data:image/gif;base64,R0lG\" alt=\"lamp\"><noscript><img src=\"/real.jpg\" alt=\"lamp\"></noscript></p><p><img srcSet=\"https://example.org/b.jpg 2x\" src=\"/b.jpg\" alt=\"bulb\"></p></article></body></html>"
        );
        let (_, md) = readable_page(&html, "https://example.org/a/b").unwrap();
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
        let (_, md) = readable_page(&html, "https://example.org/a/b").unwrap();
        assert!(
            md.ends_with("> [!warning] Mind the gap\n> Keep left.\n\n> [!tip] Tip\n> Go slow."),
            "{md}"
        );
    }
}
