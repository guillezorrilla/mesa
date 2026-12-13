//! sessions/input/browser-address.ts: `browserAddress` and `openBrowserExternal`, a complete
//! http(s) address handed to the default browser with argv, never a shell.

use crate::output::Failure;

/// `new URL(input).href` for an address whose href is the text itself with its scheme and host
/// lowercased: plain ASCII, a host of letters, digits, dots and dashes, no credentials, a port
/// that is not the scheme's own, no dot segment or character URL would encode. `None` for any
/// other, which the original reads (and may refuse).
pub fn href(input: &str) -> Option<String> {
    let (scheme, rest) = input.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    let default = match scheme.as_str() {
        "https" => "443",
        "http" => "80",
        _ => return None,
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    let (host, port) = authority.split_once(':').unwrap_or((authority, ""));
    let host_ok = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        && !host.rsplit('.').next()?.bytes().all(|b| b.is_ascii_digit());
    let port_ok = port.is_empty()
        || (port.bytes().all(|b| b.is_ascii_digit())
            && !port.starts_with('0')
            && port.len() <= 5
            && port != default
            && port.parse::<u32>().ok()? <= 65535);
    let path = &tail[..tail.find(['?', '#']).unwrap_or(tail.len())];
    let tail_ok = tail.starts_with('/')
        && tail
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~!$&()*+,;=:@/?%".contains(&b))
        && !path
            .split('/')
            .any(|p| p == "." || p == ".." || p.contains('%'));
    (host_ok && port_ok && tail_ok).then(|| {
        let at = if port.is_empty() {
            String::new()
        } else {
            format!(":{port}")
        };
        format!("{scheme}://{}{at}{tail}", host.to_ascii_lowercase())
    })
}

/// `openBrowserExternal`: `url` opened by /usr/bin/open (5 s); a run that fails is a usage
/// error with its detail.
pub fn open_external(url: &str) -> Option<Result<String, Failure>> {
    let address = href(url)?;
    if address.len() > 2048 {
        return None;
    }
    let ran = crate::process::run("/usr/bin/open", &[&address], 5)?;
    if !ran.ok {
        let command = format!("Command failed: /usr/bin/open {address}");
        let detail = ran.detail().map_or(command, str::to_owned);
        let message = format!("default browser did not open: {detail}");
        return Some(Err(Failure::new("usage", message)));
    }
    Some(Ok(address))
}

#[cfg(test)]
mod tests {
    use super::href;

    #[test]
    fn href_vouches_only_for_plain_addresses() {
        assert_eq!(
            href("HTTPS://Broker.Example.dev/authorize/x?state=01A.5").as_deref(),
            Some("https://broker.example.dev/authorize/x?state=01A.5")
        );
        assert_eq!(
            href("http://localhost:8080/a").as_deref(),
            Some("http://localhost:8080/a")
        );
        for odd in [
            "https://b.dev:443/a",
            "https://u@b.dev/a",
            "https://b.dev/a/../b",
            "https://1.2.3.4/a",
            "ftp://b.dev/a",
            "https://b.dev/a b",
            "https://b.dev",
        ] {
            assert_eq!(href(odd), None, "{odd}");
        }
    }
}
