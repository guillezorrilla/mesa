//! A link safe to show and open: plain, and on https.

/// `HttpsUrl`: a URL on https, one plain link (no space, control or format character).
/// shortcut: z.url()'s parse is read as a host after `https://`; port WHATWG's parser if a
/// provider ever sends a URL this misjudges.
pub fn https_url(s: &str) -> bool {
    let plain = !s.chars().any(|c| {
        crate::shared::formats::schema::is_js_space(c)
            || c.is_control()
            || matches!(c, '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}' | '\u{6dd}' | '\u{70f}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}')
    });
    let rest = s
        .get(..8)
        .filter(|p| p.eq_ignore_ascii_case("https://"))
        .map(|_| &s[8..]);
    plain && rest.is_some_and(|r| r.chars().next().is_some_and(|c| !"/?#".contains(c)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_plain_https_links() {
        assert!(https_url("https://github.com/a/b/pull/1"));
        assert!(https_url("HTTPS://github.com/x"));
        assert!(!https_url("http://github.com/x"));
        assert!(!https_url("https:///x"));
        assert!(!https_url("https://github.com/a b"));
        assert!(!https_url("https://github.com/\u{200b}"));
    }
}
