//! A single explicit send. curl gets configuration on stdin and upload bytes on a separate pipe.
mod auth;
mod connection;
mod exchange;
mod oauth;
mod request;
mod sign;
pub(super) mod token;
mod upload;

pub(crate) use connection::Connection;
pub(super) use connection::{certificate_path, path_matches};
pub use exchange::Exchange;
use exchange::{Hop, Timing};
pub(super) use exchange::{recheck, scrub};
pub(super) use request::{Resolved, generated, public_headers};
pub(super) use upload::Selection;

use super::{Pair, Request, Response};
use crate::shared::{net::http, process};
use std::process::Command;
use std::time::Instant;
use url::Url;

const MAX_HEADERS: usize = 128 << 10;
const MAX_RESPONSE: usize = 4 << 20;
const INVALID_URL: &str = "Enter an HTTP or HTTPS URL without embedded credentials.";
pub(super) const TIMEOUT: &str = "Request timed out.";
pub(super) const CANCELLED: &str = "Request cancelled.";
pub(super) const DROPPED: &str = "Connection ended before the response completed.";
pub(super) const OFFLINE: &str = "Could not connect. Check the address, the server and any proxy.";
pub(super) const TLS: &str = "TLS handshake or certificate verification failed.";

pub(super) const CONFIRM_ORIGIN: &str = "Confirm the resolved origin for this send.";

pub(super) fn address(request: &Request, variables: &[Pair]) -> Result<Url, String> {
    Ok(Resolved::new(request, variables, &[])?.url)
}

pub(super) fn origin(request: &Request, variables: &[Pair]) -> Result<url::Origin, String> {
    Ok(address(request, variables)?.origin())
}

/// A captured message as an example may keep it, with private headers and fields masked.
pub(super) fn masked(mut response: Response) -> Response {
    exchange::redact(&mut response, vec![], &[]);
    response
}

/// Loopback mocks and local checks never receive per-send files, credentials or connection material.
pub(super) fn send_until(
    request: &Request,
    variables: &[Pair],
    stopped: &dyn Fn() -> bool,
) -> Result<Response, String> {
    let input = super::SendInput {
        request: request.clone(),
        variables: variables.to_vec(),
        once: vec![],
        connection: Connection::default(),
        authorization: Default::default(),
        files: vec![],
        attempt: None,
        describe: false,
        jar: None,
    };
    send_complete(&input, stopped, &mut |_| {})
}

/// A send whose interrupted response is a failure. `received` sees the response before masking.
pub(super) fn send_complete(
    input: &super::SendInput,
    stopped: &dyn Fn() -> bool,
    received: &mut dyn FnMut(&Response),
) -> Result<Response, String> {
    let response = exchange(input, stopped, received)?;
    if let Some(reason) = response.exchange.as_ref().and_then(|x| x.interrupted) {
        return Err(failure(&input.request, reason.into()));
    }
    Ok(response)
}

pub(super) fn may_write(request: &Request) -> bool {
    !matches!(
        request.method.as_str(),
        "GET" | "HEAD" | "OPTIONS" | "TRACE"
    )
}

pub(super) fn failure(request: &Request, reason: String) -> String {
    if !may_write(request) {
        reason
    } else {
        format!("{reason} Write outcome unknown. Check the server before sending again.")
    }
}

// curl may reconnect after an authentication challenge, so a later failure proves nothing.
fn negotiated(request: &Request) -> bool {
    matches!(
        request.auth,
        Some(super::Auth::Curl(
            super::Scheme::Digest | super::Scheme::Ntlm
        ))
    )
}

pub(super) fn send(
    send: &super::SendInput,
    stopped: &dyn Fn() -> bool,
) -> Result<Response, String> {
    exchange(send, stopped, &mut |_| {})
}

/// Whether this can be sent, found out without a connection.
pub(super) fn ready(send: &super::SendInput) -> Result<(), String> {
    let request = &send.request;
    let mut variables = send.variables.clone();
    variables.extend_from_slice(&send.once);
    let mut hop = Resolved::new(request, &variables, &send.files)?;
    let private = !send.once.is_empty() || request.auth.is_some() || !hop.private.is_empty();
    send.connection
        .apply(&mut hop, &request.settings, private)?;
    let credentials = send.connection.credentials.as_ref();
    if credentials.is_some()
        && matches!(
            request.auth,
            Some(super::Auth::Curl(
                super::Scheme::Oauth2 | super::Scheme::Oauth2Pkce
            ))
        )
    {
        // Only the grant itself can tell.
        return Ok(());
    }
    auth::apply(
        request.auth.as_ref(),
        credentials,
        &mut hop,
        request.settings.verify_tls,
    )
}

fn exchange(
    send: &super::SendInput,
    stopped: &dyn Fn() -> bool,
    received: &mut dyn FnMut(&Response),
) -> Result<Response, String> {
    let request = &send.request;
    request.validate()?;
    crate::profile::managed::current().map_err(|_| "Check the managed configuration.")?;
    let mut variables = send.variables.clone();
    variables.extend_from_slice(&send.once);
    if stopped() {
        return Err("Cancelled before sending.".into());
    }
    let mut hop = Resolved::new(request, &variables, &send.files)?;
    let settings = &request.settings;
    let private = hop.upload.is_some()
        || !send.once.is_empty()
        || request.auth.is_some()
        || !hop.private.is_empty();
    send.connection.apply(&mut hop, settings, private)?;
    let mut exchange = Exchange::new(&hop, settings);
    let started = Instant::now();
    let mut grant = oauth::Grant::begin(send, &mut hop, started, stopped)?;
    let mut remaining = settings.max_redirects;
    loop {
        let unknown = |reason| failure(request, reason);
        let first = exchange.hops.is_empty() && !negotiated(request);
        // Redirects can change the method and resource. Never reuse a previous signature.
        let options = hop.options.len();
        if let Some(grant) = &mut grant {
            grant.authorize(&mut hop)
        } else {
            auth::apply(
                request.auth.as_ref(),
                send.connection.credentials.as_ref(),
                &mut hop,
                settings.verify_tls,
            )
        }
        .map_err(|reason| {
            if exchange.hops.is_empty() {
                reason
            } else {
                unknown(reason)
            }
        })?;
        let cookies = if settings.cookies {
            super::kept::jar::carried(&send.connection, &exchange.set_cookies, &hop.url)
        } else {
            vec![]
        };
        // A short kept value, such as `seen=1`, is no secret and would mask unrelated text. One the
        // send supplies is hidden below, whatever its length.
        let values = cookies.iter().map(|(_, value)| value);
        hop.private
            .extend(values.filter(|value| value.len() >= 8).cloned());
        let mut response =
            execute(&hop, started, send, cookies, stopped, &mut exchange).map_err(|reason| {
                if first && (reason == OFFLINE || reason == TLS) {
                    format!("{reason} Nothing was sent.")
                } else {
                    unknown(reason)
                }
            })?;
        hop.options.truncate(options);
        if settings.cookies {
            let set = response.headers.iter().filter(|h| h.key == "set-cookie");
            let set = set.map(|h| (hop.url.clone(), h.value.clone()));
            exchange.set_cookies.extend(set);
        }
        if exchange.incomplete
            || !settings.follow_redirects
            || !redirect(&mut hop, &response, remaining, settings.keep_method).map_err(unknown)?
        {
            hop.private.extend(
                send.variables
                    .iter()
                    .filter(|v| super::sensitive(&v.key))
                    .chain(&send.once)
                    .filter(|v| v.enabled)
                    .map(|v| v.value.clone()),
            );
            hop.private
                .extend(send.connection.cookies.iter().map(|c| c.value.clone()));
            let checks = if exchange.incomplete {
                &[][..]
            } else {
                received(&response);
                request.checks.as_slice()
            };
            response.exchange = Some(exchange);
            exchange::redact(&mut response, hop.private, checks);
            return Ok(response);
        }
        exchange::cookie_values(&response, &mut hop.private);
        request::query_credentials(&hop.url, &mut hop.private);
        if settings.strip_referer {
            hop.remove_headers(&["referer"]);
        }
        remaining -= 1;
    }
}

fn execute(
    hop: &Resolved<'_>,
    started: Instant,
    send: &super::SendInput,
    cookies: Vec<(String, String)>,
    stopped: &dyn Fn() -> bool,
    exchange: &mut Exchange,
) -> Result<Response, String> {
    let elapsed = || started.elapsed().as_millis() as u64;
    let remaining = exchange.settings.timeout_ms.saturating_sub(elapsed());
    if remaining == 0 {
        return Err(TIMEOUT.into());
    }
    let mut input = hop.curl_input(remaining);
    input.push_str("no-buffer\n");
    let negotiation = negotiated(&send.request);
    if negotiation {
        // curl flushes the header dump before the body, even if killed before write-out.
        input.push_str("dump-header = \"/dev/stderr\"\n");
    }
    if !cookies.is_empty() {
        let values: Vec<String> = cookies.iter().map(|(k, v)| format!("{k}={v}")).collect();
        input.push_str(&format!(
            "header = {}\n",
            http::quoted(&format!("Cookie: {}", values.join("; ")))
        ));
    }
    if stopped() {
        return Err(CANCELLED.into());
    }
    let mut command = Command::new(process::program(http::CURL));
    command.env_clear().args(["-q", "-K", "-"]);
    if let Some(upload) = &hop.upload {
        upload.pipe(&mut command, &mut input)?;
    }
    let (out, timing, header_bytes) = match process::capture_until(
        &mut command,
        remaining.div_ceil(1000) + 1,
        Some(&input),
        (MAX_RESPONSE + MAX_HEADERS + 1) as u64,
        stopped,
    ) {
        Some(process::Launched::Done(status, out, err))
            if status.success()
                || (matches!(status.code(), Some(18 | 28 | 56 | 92)) && !out.is_empty()) =>
        {
            exchange.interrupted = match status.code() {
                Some(0) => None,
                Some(28) => Some(TIMEOUT),
                _ => Some(DROPPED),
            };
            // The timing line follows the last header block on stderr.
            let stats = err
                .trim_ascii_end()
                .rsplit(|b| *b == b'\n')
                .next()
                .unwrap_or_default();
            let header_bytes = std::str::from_utf8(stats)
                .ok()
                .and_then(|text| text.split_whitespace().nth(5)?.parse::<usize>().ok());
            (out, Timing::read(stats), header_bytes)
        }
        Some(process::Launched::Done(status, _, err)) => {
            return Err(match status.code() {
                Some(5..=7) => OFFLINE,
                Some(28) if exchange::unconnected(&err) => OFFLINE,
                Some(28) => TIMEOUT,
                Some(4) if send.request.settings.tls.as_deref() == Some("1.3") => {
                    "The installed curl reported an unsupported feature with TLS 1.3 selected. No downgrade was attempted."
                }
                Some(4) if send.request.settings.tls.is_some() => {
                    "The installed curl lacks a requested feature. Check TLS version and authentication support."
                }
                Some(2 | 4 | 26) if send.connection.credentials.is_some() => {
                    "Check that the installed curl supports this authentication method."
                }
                Some(35 | 51 | 58 | 60 | 77) => TLS,
                Some(63) => "Response exceeds the 4 MiB limit.",
                _ => "Request failed. Check the connection and proxy settings.",
            }
            .into());
        }
        Some(process::Launched::TimedOut(out, headers)) => {
            exchange.interrupted = Some(if stopped() { CANCELLED } else { TIMEOUT });
            let boundary = (headers.ends_with(b"\r\n\r\n") && out.starts_with(&headers))
                .then_some(headers.len());
            (out, None, boundary)
        }
        _ => return Err("Could not start curl.".into()),
    };
    exchange.incomplete = exchange.interrupted.is_some();
    let parsed = parse(
        &out,
        elapsed(),
        header_bytes.filter(|_| negotiation),
        exchange.incomplete,
    );
    let (response, protocol, binary) = match exchange.interrupted {
        Some(reason) => parsed.map_err(|_| reason)?,
        None => parsed?,
    };
    exchange.binary = binary;
    exchange.hops.push(Hop {
        method: hop.method.into(),
        status: response.status,
        timing,
        cookies: cookies.into_iter().map(|(key, _)| key).collect(),
        protocol: match protocol {
            b"HTTP/1.0" => "HTTP/1.0",
            b"HTTP/1.1" => "HTTP/1.1",
            b"HTTP/2" => "HTTP/2",
            b"HTTP/3" => "HTTP/3",
            _ => "HTTP",
        }
        .into(),
    });
    Ok(response)
}

fn redirect(
    hop: &mut Resolved<'_>,
    response: &Response,
    remaining: usize,
    keep_method: bool,
) -> Result<bool, String> {
    if !matches!(response.status, 301 | 302 | 303 | 307 | 308) {
        return Ok(false);
    }
    let Some(location) = response.headers.iter().find(|h| h.key == "location") else {
        return Ok(false);
    };
    if remaining == 0 {
        return Err("Redirect limit reached.".into());
    }
    hop.url = endpoint(&location.value, Some(&hop.url))?;
    if !keep_method
        && ((matches!(response.status, 301 | 302) && hop.method == "POST")
            || (response.status == 303 && hop.method != "HEAD"))
    {
        hop.method = "GET";
        hop.body.clear();
        hop.upload = None;
        hop.remove_headers(&[
            "content-type",
            "content-encoding",
            "content-language",
            "content-location",
            "content-md5",
            "digest",
            "expect",
        ]);
    }
    Ok(true)
}

fn local(url: &Url) -> bool {
    matches!(url.host(), Some(url::Host::Ipv4(ip)) if ip.is_loopback())
        || matches!(url.host(), Some(url::Host::Ipv6(ip)) if ip.is_loopback())
}

fn endpoint(raw: &str, from: Option<&Url>) -> Result<Url, String> {
    if raw.chars().any(char::is_control) || raw.contains('\\') {
        return Err(INVALID_URL.into());
    }
    let url = Url::options()
        .base_url(from)
        .parse(raw)
        .map_err(|_| INVALID_URL)?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(INVALID_URL.into());
    }
    if from.is_some_and(|base| base.origin() != url.origin()) {
        return Err("Stopped a redirect to a different origin.".into());
    }
    Ok(url)
}

// Only skip interim responses. A redirect body can itself begin with "HTTP/".
fn parse(
    out: &[u8],
    elapsed_ms: u64,
    negotiated_headers: Option<usize>,
    incomplete: bool,
) -> Result<(Response, &[u8], bool), String> {
    let invalid = "Invalid or oversized HTTP response.";
    let mut rest = out;
    let mut remaining = MAX_HEADERS;
    loop {
        let end = rest[..rest.len().min(remaining)]
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or(invalid)?;
        let head = &rest[..end];
        rest = &rest[end + 4..];
        remaining -= end + 4;
        let (status, headers) = http::head_of(&String::from_utf8_lossy(head)).ok_or(invalid)?;
        // Only curl can distinguish a challenge from a final 401 with an HTTP-looking body.
        if ((100..200).contains(&status) && status != 101)
            || (status == 401
                && negotiated_headers.is_some_and(|size| size > out.len() - rest.len())
                && rest.starts_with(b"HTTP/"))
        {
            continue;
        }
        if rest.len() > MAX_RESPONSE {
            return Err(invalid.into());
        }
        let protocol = head.split(|b| *b == b' ').next().unwrap_or_default();
        let mut media = headers
            .iter()
            .filter(|(name, _)| name == "content-type")
            .filter_map(|(_, value)| value.split(';').next().map(str::trim));
        let first = media.next().unwrap_or_default();
        let body = if incomplete {
            if media.next().is_some() {
                return Err(TIMEOUT.into());
            }
            exchange::complete_records(rest, first).ok_or(TIMEOUT)?
        } else {
            rest
        };
        let octet_stream = std::iter::once(first)
            .chain(media)
            .any(|value| value.eq_ignore_ascii_case("application/octet-stream"));
        let text = std::str::from_utf8(body)
            .ok()
            .filter(|s| !octet_stream && !s.contains('\0'));
        let binary = text.is_none();
        if incomplete && binary {
            return Err(TIMEOUT.into());
        }
        return Ok((
            Response {
                status,
                elapsed_ms,
                headers: headers
                    .into_iter()
                    .map(|(key, value)| Pair {
                        key,
                        value,
                        enabled: true,
                        description: String::new(),
                    })
                    .collect(),
                body: text.unwrap_or(super::MASK).to_owned(),
                bytes: rest.len(),
                outcomes: vec![],
                exchange: None,
            },
            protocol,
            binary,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirect_keeps_the_request_on_307_and_drops_the_body_on_303() {
        let request: Request = serde_json::from_value(serde_json::json!({
            "id":"r","name":"Submit","folder":"","description":"","method":"POST",
            "url":"https://example.test/create","headers":[{"key":"X-Test","value":"ready","enabled":true,"description":""}],"body":"@literal",
            "settings":crate::api::Settings::default()
        }))
        .unwrap();
        let mut hop = Resolved::new(&request, &[], &[]).unwrap();
        assert_eq!(hop.headers, vec![("X-Test".to_owned(), "ready".to_owned())]);
        let (mut response, _, _) =
            parse(b"HTTP/2 307\r\nLocation: /next\r\n\r\n", 0, None, false).unwrap();
        assert!(redirect(&mut hop, &response, 0, false).is_err());
        assert!(redirect(&mut hop, &response, 2, false).unwrap());
        assert_eq!(hop.url.path(), "/next");
        assert!(hop.curl_input(500).contains("data-raw = \"@literal\""));
        response.status = 303;
        assert!(redirect(&mut hop, &response, 1, false).unwrap());
        assert_eq!(hop.method, "GET");
        assert!(!hop.curl_input(500).contains("data-raw"));
    }

    #[test]
    fn negotiated_stream_never_treats_a_final_401_body_as_response_headers() {
        let challenge = "HTTP/1.1 401 Unauthorized\r\nContent-Type: text/event-stream\r\n\r\n";
        let body = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\ndata: hello\n\n";
        let wire = format!("{challenge}{body}");
        let (response, _, _) = parse(wire.as_bytes(), 51, Some(challenge.len()), true).unwrap();
        assert_eq!(response.status, 401);
        assert_eq!(response.body, body);
    }

    #[test]
    fn redirects_cannot_forward_request_data_to_another_origin() {
        let base = Url::parse("https://example.test/a/b").unwrap();
        assert_eq!(endpoint("../ok", Some(&base)).unwrap().path(), "/ok");
        for target in [
            "//other.test",
            "https://example.test:444",
            "http://example.test",
            "file:///tmp/x",
            "https://user@example.test",
        ] {
            assert!(endpoint(target, Some(&base)).is_err());
        }
        let out =
            b"HTTP/1.1 100 Continue\r\n\r\nHTTP/2 302\r\nLocation: /x\r\n\r\nHTTP/2 200\r\n\r\n";
        let (response, _, _) = parse(out, 10, None, false).unwrap();
        assert_eq!(response.status, 302);
        assert_eq!(response.body, "HTTP/2 200\r\n\r\n");
    }
}
