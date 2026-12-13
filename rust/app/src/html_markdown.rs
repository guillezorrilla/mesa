//! html-markdown.ts `htmlToMarkdown`: HTML as Markdown, links resolved against the page's URL, by
//! the html-markdown unit's port of linkedom, Defuddle 0.19.4 (FAITHFUL) and Turndown. `None` for
//! HTML that port does not vouch for (an image in a span with more in it, a fragment-only link,
//! markup outside what Atlassian renders, and the others its vouch.rs names), which the original
//! converts.

pub fn to_markdown(html: &str, url: &str) -> Option<String> {
    html_markdown::convert::html_to_markdown(html, url).ok()
}
