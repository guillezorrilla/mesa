//! Slack's escapes: what its messages write `&`, `<` and `>` as.

/// `text` with nothing Slack would read as a mention, a channel or a link.
pub(crate) fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `text` as its author wrote it, from what Slack sends.
pub(crate) fn unescaped(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}
