//! web.ts `readablePage`: a whole web page's main content, cleaned by Defuddle, as Markdown.

/// `{ title, markdown }` of `html` fetched from `url`; `Err` names what is not vouched for.
pub fn readable_page(html: &str, url: &str) -> Result<(String, String), &'static str> {
    let _ = (html, url);
    Err("not ported yet")
}
