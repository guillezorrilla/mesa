//! The page URL as `new URL(url)` reads it, for the plain http(s) URLs this port vouches for.

/// `new URL(url).hostname`; `None` for a URL outside plain ASCII http(s).
pub fn hostname(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.contains(['@', '\\', '%', '[']) || !authority.is_ascii() {
        return None;
    }
    let host = authority.split(':').next()?.to_ascii_lowercase();
    (!host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'))
    .then_some(host)
}
