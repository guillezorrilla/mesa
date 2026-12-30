//! lib/http.ts's `Http` for the front door: one fetch-shaped request through /usr/bin/curl (no TLS
//! of its own), redirects followed and the body decoded as fetch does. Options and headers go to
//! curl on stdin, never in argv, as they carry tokens. A request curl cannot send is fetch's
//! `TypeError: fetch failed`.

use serde_json::Value;

pub(crate) const CURL: &str = "/usr/bin/curl";
/// More than the heads of an answer and its redirects take.
const HEADS: u64 = 1 << 20;

pub struct Response {
    pub status: u16,
    /// Names lowercased, as `Headers` reads them.
    pub headers: Vec<(String, String)>,
    pub body: String,
}

/// `headers.get(name)`: several of one name joined with `, `.
fn header(headers: &[(String, String)], name: &str) -> Option<String> {
    let named = headers.iter().filter(|(n, _)| n == name);
    let found: Vec<&str> = named.map(|(_, v)| v.as_str()).collect();
    (!found.is_empty()).then(|| found.join(", "))
}

impl Response {
    /// `response.ok`.
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub fn header(&self, name: &str) -> Option<String> {
        header(&self.headers, name)
    }

    /// `response.json()`: `Some(None)` when the body is not JSON; `None` when serde_json and
    /// JSON.parse could read it apart.
    pub fn json(&self) -> Option<Option<Value>> {
        crate::shared::formats::js_json::parse(&self.body)
    }
}

/// `encodeURIComponent`: all but letters, digits and `-_.!~*'()` percent-encoded as UTF-8.
pub fn encode_uri_component(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// URLSearchParams' serializer: all but letters, digits and `*-._` percent-encoded, a space `+`.
pub fn form_encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b' ' => out.push('+'),
            _ if b.is_ascii_alphanumeric() || b"*-._".contains(&b) => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// `application/x-www-form-urlencoded` percent-decoding, `+` a space, as URLSearchParams reads.
fn form_decode(text: &str) -> String {
    let b = text.as_bytes();
    let hex = |c: u8| (c as char).to_digit(16);
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() && hex(b[i + 1]).is_some() && hex(b[i + 2]).is_some() => {
                out.push((hex(b[i + 1]).unwrap_or(0) * 16 + hex(b[i + 2]).unwrap_or(0)) as u8);
                i += 2;
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `new URLSearchParams(query).get(name)`: the first value of `name`.
pub fn form_param(query: &str, name: &str) -> Option<String> {
    query.split('&').filter(|p| !p.is_empty()).find_map(|pair| {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        (form_decode(k) == name).then(|| form_decode(v))
    })
}

/// fetch's message for a request that never got an answer.
pub const FETCH_FAILED: &str = "fetch failed";
/// A request `request_within` abandoned at its deadline (a TimeoutError).
pub const TIMED_OUT: &str = "TimeoutError";

/// Whether a debug build sends its requests to a local mock server, where nothing takes time.
pub fn mocked() -> bool {
    cfg!(debug_assertions) && std::env::var_os("MESA_TEST_BASE_URL").is_some()
}

/// The URL a request goes to: a debug build given `MESA_TEST_BASE_URL` sends `https://<host>/<path>`
/// to `<base>/<host>/<path>`, a local mock server. Release builds ignore it.
fn target(url: &str) -> String {
    #[cfg(debug_assertions)]
    if let Some(base) = std::env::var_os("MESA_TEST_BASE_URL")
        && let Some(rest) = url.strip_prefix("https://")
    {
        return format!("{}/{rest}", base.to_string_lossy());
    }
    url.to_owned()
}

/// A curl config string: quoted, with its escapes.
pub(crate) fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// One request: `Ok` with any status, `Err` when there was no answer (fetch rejects). `None` when
/// curl does not start (fetch has no such step), or answers a head that is not UTF-8.
pub fn request(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&str>,
) -> Option<Result<Response, String>> {
    request_within(method, url, headers, body, None)
}

/// `request`, abandoned after `seconds` (fetch's `AbortSignal.timeout`) when given: then `Err`
/// with TIMED_OUT.
pub fn request_within(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&str>,
    seconds: Option<u64>,
) -> Option<Result<Response, String>> {
    sent(method, url, headers, body, seconds, "location")
}

/// A GET with `request_within`'s deadline that follows no redirect, whatever the person's
/// ~/.curlrc says: its token goes to `url`'s host alone, and a redirect is its answer.
pub fn get_no_redirect(
    url: &str,
    headers: &[(&str, &str)],
    seconds: u64,
) -> Option<Result<Response, String>> {
    sent("GET", url, headers, None, Some(seconds), "no-location")
}

/// curl's options for any request; `redirects` is its option for them.
fn options(method: &str, url: &str, headers: &[(&str, &str)], redirects: &str) -> Vec<String> {
    let mut config = vec![
        format!("url = {}", quoted(&target(url))),
        format!("request = {}", quoted(method)),
        "include".to_owned(),
        redirects.to_owned(),
        "silent".to_owned(),
    ];
    for (name, value) in headers {
        config.push(format!("header = {}", quoted(&format!("{name}: {value}"))));
    }
    config
}

/// An answer whose body is bytes, not text.
pub struct Binary {
    pub status: u16,
    /// Names lowercased.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Binary {
    pub fn header(&self, name: &str) -> Option<String> {
        header(&self.headers, name)
    }
}

/// A request that sends the bytes of file `upload`, when given, and takes back at most `max` bytes
/// within `seconds`; it follows no redirect. `None` when there was no such answer.
pub fn binary(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    upload: Option<&std::path::Path>,
    max: usize,
    seconds: u64,
) -> Option<Binary> {
    let mut config = options(method, url, headers, "no-location");
    if let Some(file) = upload {
        let from = format!("@{}", file.display());
        config.push(format!("data-binary = {}", quoted(&from)));
    }
    bytes(config, max, seconds, false)
}

/// The file at `url`, of at most `max` bytes and within `seconds`, wherever over https it is redirected.
pub fn download(url: &str, max: usize, seconds: u64) -> Option<Vec<u8>> {
    let mut config = options("GET", url, &[], "location");
    // A debug build's mock server has no TLS.
    if !mocked() {
        config.push(format!("proto = {}", quoted("=https")));
        config.push(format!("proto-redir = {}", quoted("=https")));
    }
    bytes(config, max, seconds, false)
        .filter(|answer| answer.status == 200)
        .map(|answer| answer.body)
}

/// Bounded authenticated status read, without redirects or the user's curl configuration.
pub fn private_get(url: &str, headers: &[(&str, &str)]) -> Option<Binary> {
    bytes(
        options("GET", url, headers, "no-location"),
        1 << 20,
        8,
        true,
    )
}

/// A public download without redirects or credentials from the person's curl configuration.
pub fn public_file(url: &str, max: usize, seconds: u64) -> Option<Vec<u8>> {
    let config = options("GET", url, &[], "no-location");
    bytes(config, max, seconds, true)
        .filter(|answer| answer.status == 200)
        .map(|answer| answer.body)
}

/// The answer to a request of `config`'s options, of at most `max` bytes and within `seconds`.
fn bytes(mut config: Vec<String>, max: usize, seconds: u64, ignore_config: bool) -> Option<Binary> {
    config.push(format!("max-filesize = {max}"));
    config.push(format!("max-time = {seconds}"));
    let input = config.join("\n") + "\n";
    let (true, out) = curl(&input, seconds + 5, max as u64 + HEADS, ignore_config)?.ok()?? else {
        return None;
    };
    let (status, headers, body) = parts(&out)??;
    // A curl older than 8.4 holds a body of no stated length to no limit, but for HEADS above it.
    (body.len() <= max).then(|| Binary {
        status,
        headers,
        body: body.to_vec(),
    })
}

/// Whether curl exited well, and its output; none past its time.
type Exit = Option<(bool, Vec<u8>)>;

/// curl run with `options` on its stdin, for at most `seconds` and `most` bytes of output. While there is a Managed config the
/// person's ~/.curlrc is not read, as it can name a proxy or turn certificate checks off; while that
/// config is broken nothing is sent, and the error says why.
fn curl(
    options: &str,
    seconds: u64,
    most: u64,
    ignore_config: bool,
) -> Option<Result<Exit, String>> {
    let args: &[&str] = match crate::profile::managed::current() {
        Ok(None) if !ignore_config => &["-K", "-"],
        Ok(_) => &["-q", "-K", "-"],
        Err(broken) => return Some(Err(broken.message)),
    };
    crate::shared::process::run_bytes_at_most(CURL, args, seconds, Some(options), most).map(Ok)
}

/// A request to the company's own identity provider: neither ~/.curlrc nor the environment has a say
/// in it, as a proxy with a CA file of its own would answer as the provider. It follows no redirect,
/// speaks https alone, and gives up after 15 seconds. `Err` when there was no answer.
pub fn closed(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&str>,
) -> Result<Response, String> {
    // While the managed config is broken nothing is sent.
    crate::profile::managed::current().map_err(|broken| broken.message)?;
    let mut config = options(method, url, headers, "no-location");
    // A debug build's mock server has no TLS.
    if !mocked() {
        config.push(format!("proto = {}", quoted("=https")));
    }
    if let Some(body) = body {
        config.push(format!("data-binary = {}", quoted(body)));
    }
    config.push("connect-timeout = 5".to_owned());
    config.push("max-time = 15".to_owned());
    config.push("max-filesize = 1048576".to_owned());
    let input = config.join("\n") + "\n";
    let ran = crate::shared::process::run_bytes_bare(CURL, &["-q", "-K", "-"], 20, Some(&input));
    let Some(Some((true, out))) = ran else {
        return Err(FETCH_FAILED.to_owned());
    };
    parse(&out).flatten().ok_or(FETCH_FAILED.to_owned())
}

/// What the text requests share.
fn sent(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&str>,
    seconds: Option<u64>,
    redirects: &str,
) -> Option<Result<Response, String>> {
    let started = std::time::Instant::now();
    let mut config = options(method, url, headers, redirects);
    config.push("compressed".to_owned());
    if let Some(body) = body {
        config.push(format!("data-binary = {}", quoted(body)));
    }
    if let Some(s) = seconds {
        config.push(format!("max-time = {s}"));
    }
    let input = config.join("\n") + "\n";
    // undici gives up on a server silent for 300 s (headersTimeout, bodyTimeout): fetch failed.
    let ran = match curl(&input, 300, u64::MAX, false)? {
        Ok(ran) => ran,
        Err(why) => return Some(Err(why)),
    };
    let Some((true, out)) = ran else {
        let late = seconds.is_some_and(|s| started.elapsed().as_secs() >= s);
        return Some(Err(if late { TIMED_OUT } else { FETCH_FAILED }.to_owned()));
    };
    Some(parse(&out)?.ok_or_else(|| FETCH_FAILED.to_owned()))
}

/// The body as `response.text()` decodes it: UTF-8 with replacements, a leading BOM dropped.
fn decoded(body: &[u8]) -> String {
    let body = body.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(body);
    String::from_utf8_lossy(body).into_owned()
}

/// A response's status, its headers and its body.
type Parts<'a> = (u16, Vec<(String, String)>, &'a [u8]);

/// curl's `--include` output: each response's head (redirects' and interim ones' first), then
/// the last one's body. `Some(None)` for output that is no response; `None` for a head that is
/// not UTF-8.
fn parts(out: &[u8]) -> Option<Option<Parts<'_>>> {
    let mut rest = out;
    loop {
        let Some(at) = rest.windows(4).position(|w| w == b"\r\n\r\n") else {
            return Some(None);
        };
        let (head, body) = (std::str::from_utf8(&rest[..at]).ok()?, &rest[at + 4..]);
        let Some((status, headers)) = head_of(head) else {
            return Some(None);
        };
        let another = body.starts_with(b"HTTP/");
        let location = headers.iter().any(|(n, _)| n == "location");
        if another && ((100..200).contains(&status) || ((300..400).contains(&status) && location)) {
            rest = body;
            continue;
        }
        return Some(Some((status, headers, body)));
    }
}

/// `parts` with the body as text.
fn parse(out: &[u8]) -> Option<Option<Response>> {
    Some(parts(out)?.map(|(status, headers, body)| Response {
        status,
        headers,
        body: decoded(body),
    }))
}

/// A head's status and headers, names lowercased.
pub(crate) fn head_of(head: &str) -> Option<(u16, Vec<(String, String)>)> {
    let mut lines = head.split("\r\n");
    let status: u16 = lines.next()?.split(' ').nth(1)?.parse().ok()?;
    let headers = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(n, v)| (n.trim().to_lowercase(), v.trim().to_owned()))
        .collect();
    Some((status, headers))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_takes_the_last_head_and_its_body() {
        let out = "HTTP/1.1 301 Moved\r\nLocation: /x\r\n\r\nHTTP/2 200\r\nContent-Type: a\r\nX-A: 1\r\nx-a: 2\r\n\r\n{\"a\":1}";
        let r = parse(out.as_bytes()).flatten().unwrap();
        assert_eq!(r.status, 200);
        assert_eq!(r.header("x-a").as_deref(), Some("1, 2"));
        assert_eq!(r.body, "{\"a\":1}");
        assert_eq!(decoded(b"\xEF\xBB\xBFa\xFFb"), "a\u{FFFD}b");
        assert!(parse(b"garbage").is_some_and(|r| r.is_none()));
        assert_eq!(quoted("a\"b\\c\n"), "\"a\\\"b\\\\c\\n\"");
        let q = "state=01A.5&code=a%2Bb+c&code=second&error=&x=%zz%41";
        assert_eq!(form_param(q, "state").as_deref(), Some("01A.5"));
        assert_eq!(form_param(q, "code").as_deref(), Some("a+b c"));
        assert_eq!(form_param(q, "error").as_deref(), Some(""));
        assert_eq!(form_param(q, "x").as_deref(), Some("%zzA"));
        assert_eq!(form_param(q, "none"), None);
        assert_eq!(form_encode("a b~*'"), "a+b%7E*%27");
    }
}
