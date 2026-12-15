//! resolveRelativeUrls' `resolve` with `new URL(href, base).href` (WHATWG) for the URLs this port
//! vouches for: http(s) with a plain host and no port, `mailto:` with plain characters, and paths
//! relative to the base or query-only. `None` for any other.

/// A page URL: `scheme://host` and its path.
pub struct Base {
    origin: String,
    path: String,
}

fn hex(out: &mut String, c: char) {
    let mut buf = [0; 4];
    for b in c.encode_utf8(&mut buf).bytes() {
        out.push_str(&format!("%{b:02X}"));
    }
}

/// The path, query and fragment percent-encode sets (beyond C0 controls and non-ASCII).
fn encode(s: &str, set: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if !c.is_ascii() || set.contains(c) {
            hex(&mut out, c);
        } else {
            out.push(c);
        }
    }
    out
}

/// The path with its `.` and `..` segments resolved.
fn segments(path: &str) -> String {
    let parts: Vec<&str> = path.strip_prefix('/').unwrap_or(path).split('/').collect();
    let mut out: Vec<&str> = Vec::new();
    for (i, s) in parts.iter().enumerate() {
        let last = i + 1 == parts.len();
        let l = s.to_ascii_lowercase();
        if matches!(l.as_str(), ".." | ".%2e" | "%2e." | "%2e%2e") {
            out.pop();
            if last {
                out.push("");
            }
        } else if matches!(l.as_str(), "." | "%2e") {
            if last {
                out.push("");
            }
        } else {
            out.push(s);
        }
    }
    format!("/{}", out.join("/"))
}

/// Path, query and fragment, serialized.
fn tail(path: &str, rest: &str) -> String {
    let path = encode(&segments(path), " \"<>`{}^");
    let (query, fragment) = match rest.find('#') {
        Some(i) => (&rest[..i], Some(&rest[i + 1..])),
        None => (rest, None),
    };
    let mut out = path;
    if let Some(q) = query.strip_prefix('?') {
        out.push('?');
        out.push_str(&encode(q, " \"<>'"));
    }
    if let Some(f) = fragment {
        out.push('#');
        out.push_str(&encode(f, " \"<>`"));
    }
    out
}

fn split_rest(s: &str) -> (&str, &str) {
    match s.find(['?', '#']) {
        Some(i) => (&s[..i], &s[i..]),
        None => (s, ""),
    }
}

/// `scheme://host/path?query#fragment`: the origin, the raw path and the rest.
fn absolute(url: &str) -> Option<(String, &str, &str)> {
    let colon = url.find(':')?;
    let scheme = url[..colon].to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let rest = url[colon + 1..].strip_prefix("//")?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..end];
    // A port, userinfo, an IP address's shorthand or an IDN is the full parser's to settle.
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        || !host.chars().any(|c| c.is_ascii_alphabetic())
        || host.starts_with('.')
        || host.contains("..")
    {
        return None;
    }
    let (path, more) = split_rest(&rest[end..]);
    Some((
        format!("{scheme}://{}", host.to_ascii_lowercase()),
        path,
        more,
    ))
}

/// Characters the parser drops or reads apart (controls, tabs, newlines, backslashes).
fn plain(s: &str) -> bool {
    !s.chars().any(|c| c.is_ascii_control() || c == '\\')
}

impl Base {
    pub fn parse(url: &str) -> Option<Base> {
        if !plain(url) || url.contains(' ') {
            return None;
        }
        let (origin, path, _) = absolute(url)?;
        Some(Base {
            origin,
            path: segments(&encode(path, " \"<>`{}^")),
        })
    }

    /// `resolve`: `None` for an href this port does not vouch for (a fragment-only one included).
    pub fn resolve(&self, href: &str) -> Option<String> {
        // `url.trim()`, then escaped quotes around it dropped.
        let s = crate::js::trim(href);
        let s = s
            .strip_prefix('\\')
            .filter(|r| r.starts_with(['"', '\'']))
            .unwrap_or(s);
        let s = s.trim_start_matches(['"', '\'']);
        let s = match s.strip_suffix(['"', '\'']) {
            Some(_) => {
                let t = s.trim_end_matches(['"', '\'']);
                t.strip_suffix('\\').unwrap_or(t)
            }
            None => s,
        };
        if s.is_empty() || s.starts_with('#') || !plain(s) || s.starts_with(' ') || s.ends_with(' ')
        {
            return None;
        }
        if let Some(colon) = s.find(':')
            && s.as_bytes()[0].is_ascii_alphabetic()
            && s[..colon]
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        {
            let scheme = s[..colon].to_ascii_lowercase();
            let rest = &s[colon + 1..];
            // An opaque URL (mailto:, javascript:, ...): `href` is the scheme lowercased and the rest as written.
            if !matches!(
                scheme.as_str(),
                "http" | "https" | "ftp" | "file" | "ws" | "wss"
            ) && !rest.starts_with('/')
            {
                let ok = rest
                    .chars()
                    .all(|c| c.is_ascii_graphic() && !"\"<>`#?".contains(c));
                return ok.then(|| format!("{scheme}:{rest}"));
            }
            let (origin, path, more) = absolute(s)?;
            return Some(format!("{origin}{}", tail(path, more)));
        }
        if s.starts_with("//") {
            // Scheme-relative: the base's scheme, then the href read as absolute.
            let scheme = self.origin.split_once("://")?.0;
            let full = format!("{scheme}:{s}");
            let (origin, path, more) = absolute(&full)?;
            return Some(format!("{origin}{}", tail(path, more)));
        }
        if s.starts_with('?') {
            // Query-only: the base's path, the new query and fragment.
            return Some(format!("{}{}", self.origin, tail(&self.path, s)));
        }
        let (path, more) = split_rest(s);
        let full = if path.starts_with('/') {
            path.to_owned()
        } else {
            let dir = &self.path[..self.path.rfind('/').map_or(0, |i| i + 1)];
            format!("{dir}{path}")
        };
        Some(format!("{}{}", self.origin, tail(&full, more)))
    }
}

#[cfg(test)]
mod tests {
    use super::Base;

    #[test]
    fn opaque_and_scheme_relative_hrefs_resolve_as_new_url_does() {
        let b = Base::parse("https://example.com/a/b").unwrap();
        assert_eq!(
            b.resolve("javascript:void(0)").as_deref(),
            Some("javascript:void(0)")
        );
        assert_eq!(b.resolve("JavaScript:;").as_deref(), Some("javascript:;"));
        assert_eq!(
            b.resolve("//cdn.example.com/x/?q#f").as_deref(),
            Some("https://cdn.example.com/x/?q#f")
        );
        assert_eq!(b.resolve("data:/x"), None);
    }

    #[test]
    fn query_only_hrefs_keep_the_base_path() {
        let b = Base::parse("https://example.com/a/b?x=1#h").unwrap();
        assert_eq!(
            b.resolve("?page=2").as_deref(),
            Some("https://example.com/a/b?page=2")
        );
        assert_eq!(b.resolve("?").as_deref(), Some("https://example.com/a/b?"));
        assert_eq!(
            b.resolve("?q=a b#f").as_deref(),
            Some("https://example.com/a/b?q=a%20b#f")
        );
    }
}
