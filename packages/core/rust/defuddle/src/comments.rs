//! utils/comments.ts: the comment markup every site extractor builds, `buildContentHtml` and
//! `buildCommentTree` (with `buildComment`), and `isExtractorClass`, which keeps those classes
//! through the attribute strip.

use crate::utils::re;

/// One comment as an extractor reads it; GitHub's have no depth, url or score.
pub struct Comment {
    pub author: String,
    pub date: String,
    pub content: String,
}

/// utils/dom.ts `escapeHtml`.
pub fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `buildContentHtml(site, postContent, comments)`.
pub fn build_content_html(site: &str, post: &str, comments: &str) -> String {
    let comments = if comments.is_empty() {
        String::new()
    } else {
        format!(
            "\n\t\t\t\t<hr>\n\t\t\t\t<div class=\"{site} comments\">\n\t\t\t\t\t<h2>Comments</h2>\n\t\t\t\t\t{comments}\n\t\t\t\t</div>\n\t\t\t"
        )
    };
    let html = format!(
        "\n\t\t<article data-defuddle>\n\t\t\t<div class=\"{site} post\">\n\t\t\t\t<div class=\"post-content\">\n\t\t\t\t\t{post}\n\t\t\t\t</div>\n\t\t\t</div>\n\t\t\t{comments}\n\t\t</article>\n\t"
    );
    html_markdown::js::trim(&html).to_owned()
}

/// `buildCommentTree` of comments at depth 0: each in a blockquote of its own.
pub fn build_comment_tree(comments: &[Comment]) -> String {
    comments
        .iter()
        .map(|c| format!("<blockquote>{}</blockquote>", build_comment(c)))
        .collect()
}

/// `buildComment` with no url and no score.
fn build_comment(c: &Comment) -> String {
    format!(
        "<div class=\"comment\">\n\t<div class=\"comment-metadata\">\n\t\t<span class=\"comment-author\"><strong>{}</strong></span> \u{b7} <span class=\"comment-date\">{}</span>\n\t</div>\n\t<div class=\"comment-content\">{}</div>\n</div>",
        escape_html(&c.author),
        escape_html(&c.date),
        c.content
    )
}

/// The classes this crate's extractors write, which no standardize, footnote, callout, code, math,
/// image or heading selector names; flattenWrapperElements reads "content" in them as it would
/// anywhere.
pub fn written_class(token: &str) -> bool {
    [
        "github",
        "post",
        "post-content",
        "comments",
        "comment",
        "comment-metadata",
        "comment-author",
        "comment-date",
        "comment-content",
    ]
    .contains(&token)
}

/// `isExtractorClass`: a SITE_TOKENS name or one of the extractors' own class names.
pub fn is_extractor_class(token: &str) -> bool {
    const SITE_TOKENS: &[&str] = &[
        "bluesky",
        "discourse",
        "github",
        "gmail",
        "hackernews",
        "linkedin",
        "lwn",
        "mastodon",
        "reddit",
        "threads",
        "twitter",
    ];
    SITE_TOKENS.contains(&token)
        || re!(r"^(?:comments?|posts?|quoted-post|x-article)(?:-[\w-]+)?$")
            .find(token)
            .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_the_markup_defuddle_does() {
        let tree = build_comment_tree(&[Comment {
            author: "a<b".into(),
            date: "2024-01-02".into(),
            content: "<p>x</p>".into(),
        }]);
        assert!(tree.starts_with("<blockquote><div class=\"comment\">"));
        assert!(tree.contains(
            "<strong>a&lt;b</strong></span> \u{b7} <span class=\"comment-date\">2024-01-02</span>"
        ));
        let html = build_content_html("github", "<p>p</p>", "");
        assert_eq!(
            html,
            "<article data-defuddle>\n\t\t\t<div class=\"github post\">\n\t\t\t\t<div class=\"post-content\">\n\t\t\t\t\t<p>p</p>\n\t\t\t\t</div>\n\t\t\t</div>\n\t\t\t\n\t\t</article>"
        );
        assert!(is_extractor_class("comment-metadata") && is_extractor_class("github"));
        assert!(!is_extractor_class("markdown-body"));
    }
}
