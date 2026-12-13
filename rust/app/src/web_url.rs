//! The WHATWG URL parser's reading of an http: or https: link, as far as Mesa's link checks need
//! it: its host (`URL.host`) and its path (`URL.pathname`), for the links a source gives.

/// A link's host, lowercased with a port that is not its scheme's default, and its path as
/// written (what URL would percent-encode is left as is: callers match segments to `[\w-]`).
pub struct WebUrl<'a> {
    pub host: String,
    pub path: &'a str,
    /// The text read.
    pub raw: &'a str,
}

/// `new URL(text)` for an http: or https: `text`: `Some(Ok)` its host and path, `Some(Err(()))`
/// when URL refuses it (no host, a forbidden host character, a bad port), `None` when it is no
/// http(s) link or holds what this reading does not vouch for (non-ASCII, controls, backslashes,
/// dot segments, a percent-encoded or IP host, or one ending in a number).
pub fn parse(text: &str) -> Option<Result<WebUrl<'_>, ()>> {
    let b = text.as_bytes();
    let https = b
        .get(..6)
        .is_some_and(|s| s.eq_ignore_ascii_case(b"https:"));
    let http = b.get(..5).is_some_and(|s| s.eq_ignore_ascii_case(b"http:"));
    if !(https || http) || b.iter().any(|c| !(b' '..=b'~').contains(c) || *c == b'\\') {
        return None;
    }
    let rest = text[if https { 6 } else { 5 }..].trim_start_matches('/');
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, after) = rest.split_at(end);
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let (host, port) = host_port.split_once(':').unwrap_or((host_port, ""));
    if host.is_empty() {
        return Some(Err(()));
    }
    let port = if port.is_empty() {
        None
    } else if port.bytes().all(|c| c.is_ascii_digit()) {
        match port.parse::<u32>() {
            Ok(n) if n <= 65535 => Some(n),
            _ => return Some(Err(())),
        }
    } else {
        return Some(Err(()));
    };
    // Forbidden domain code points; a percent-encoded or IPv6 host is the original's.
    if host.bytes().any(|c| b" <>^|".contains(&c)) {
        return Some(Err(()));
    }
    if host.bytes().any(|c| b"%[]".contains(&c)) {
        return None;
    }
    let host = host.to_ascii_lowercase();
    let last = host.strip_suffix('.').unwrap_or(&host).rsplit('.').next()?;
    let hex = last
        .strip_prefix("0x")
        .is_some_and(|h| h.bytes().all(|c| c.is_ascii_hexdigit()));
    if last.is_empty() || hex || last.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let path = &after[..after.find(['?', '#']).unwrap_or(after.len())];
    if path.split('/').any(|p| {
        let p = p.to_ascii_lowercase().replace("%2e", ".");
        p == "." || p == ".."
    }) {
        return None;
    }
    let host = match port {
        Some(n) if n != if https { 443 } else { 80 } => format!("{host}:{n}"),
        _ => host,
    };
    Some(Ok(WebUrl {
        host,
        path: if path.is_empty() { "/" } else { path },
        raw: text,
    }))
}

#[cfg(test)]
mod tests {
    use super::parse;

    fn read(text: &str) -> Option<Result<(String, String), ()>> {
        parse(text).map(|r| r.map(|u| (u.host, u.path.to_owned())))
    }

    #[test]
    fn reads_hosts_and_paths() {
        let ok = |h: &str, p: &str| Some(Ok((h.to_owned(), p.to_owned())));
        assert_eq!(
            read("https://u@APP.ClickUp.com:443/9/v/li/1?x#y"),
            ok("app.clickup.com", "/9/v/li/1")
        );
        assert_eq!(read("https:app.clickup.com"), ok("app.clickup.com", "/"));
        assert_eq!(
            read("http://app.clickup.com:0443/a"),
            ok("app.clickup.com:443", "/a")
        );
        assert_eq!(read("https://"), Some(Err(())));
        assert_eq!(read("https://a.com:x/"), Some(Err(())));
        assert_eq!(read("https://a.com:70000/"), Some(Err(())));
        assert_eq!(read("https://1.2.3.4/"), None);
        assert_eq!(read("https://a b.com/"), Some(Err(())));
        assert_eq!(read("https://a.com/x/../y"), None);
        assert_eq!(read("https://a.com\\x"), None);
        assert_eq!(read("ftp://a.com"), None);
    }
}
