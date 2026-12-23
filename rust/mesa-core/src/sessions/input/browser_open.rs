//! sessions/input/browser-address.ts: `browserAddress` and `openBrowserExternal`, a complete
//! http(s) address handed to the default browser with argv, never a shell.

use crate::cli::output::Failure;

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

/// browser-address.ts `browserAddress`: `new URL(input).href` of a complete http(s) address
/// with a host and no credentials, under 2 KiB; else core's usage message.
pub fn address(input: &str) -> Result<String, &'static str> {
    let url = url::Url::parse(input).map_err(|_| "browser URL must be complete")?;
    let fine = ["http", "https"].contains(&url.scheme())
        && url.host_str().is_some_and(|h| !h.is_empty())
        && url.username().is_empty()
        && url.password().is_none()
        && url.as_str().len() <= 2048;
    match fine {
        true => Ok(url.as_str().to_owned()),
        false => Err("browser URL must be http or https without credentials, under 2 KiB"),
    }
}

/// `openBrowserExternal`: `url` opened by /usr/bin/open (5 s); a run that fails is a usage
/// error with its detail.
pub fn open_external(url: &str) -> Option<Result<String, Failure>> {
    let address = match address(url) {
        Ok(address) => address,
        Err(message) => return Some(Err(Failure::new("usage", message))),
    };
    if let Err(refused) = crate::shared::system::needs_mac("opening a browser") {
        return Some(Err(refused));
    }
    let ran = crate::shared::process::run("/usr/bin/open", &[&address], 5)?;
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
    use super::{address, href};

    #[test]
    fn an_address_is_url_s_href_or_core_s_refusal() {
        assert_eq!(
            address("HTTPS://Example.COM").as_deref(),
            Ok("https://example.com/")
        );
        assert_eq!(
            address("http://a.dev/x y?q=\u{e9}").as_deref(),
            Ok("http://a.dev/x%20y?q=%C3%A9")
        );
        assert_eq!(address("example.com"), Err("browser URL must be complete"));
        assert!(address("https://u:p@a.dev/").is_err());
        assert!(address("ftp://a.dev/").is_err());
    }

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
