//! The calls of a test file that make a given request.
use super::lex::Kind;
use super::outline::{Source, plain};
use std::ops::Range;

pub(super) struct Request {
    /// The word or text that names its method, or the client function.
    pub at: usize,
    /// The last token of the call.
    pub end: usize,
    /// It is only built here, and sent by a later call.
    pub built: bool,
}

pub(super) fn find(source: &Source, method: &str, same: &dyn Fn(&str) -> bool) -> Vec<Request> {
    let routed = |argument: Option<&Range<usize>>| {
        argument
            .and_then(|range| route(source, range.clone()))
            .is_some_and(|route| same(&route))
    };
    (0..source.tokens.len())
        .take_while(|_| !source.expired())
        .filter_map(|at| {
            named(source, at, method, &routed)
                .or_else(|| listed(source, at, method, &routed))
                .or_else(|| optioned(source, at, method, &routed))
        })
        .collect()
}

type Routed<'a> = dyn Fn(Option<&Range<usize>>) -> bool + 'a;

/// `api.post('/orders')`, and `post '/orders'` in Ruby.
fn named(source: &Source, at: usize, method: &str, routed: &Routed) -> Option<Request> {
    let word = source.word(at)?;
    if !word.eq_ignore_ascii_case(method) || matches!(source.before(at), Some("def" | "function")) {
        return None;
    }
    let mut open = at + 1;
    if source.is(open, "<") {
        // A type argument.
        open += 1 + (open..open + 24).position(|i| source.is(i, ">") && source.is(i + 1, "("))?;
    }
    if source.is(open, "(") {
        return routed(source.arguments(open).first()).then(|| call(source, at, open));
    }
    let text = source.tokens.get(open)?;
    (text.kind == Kind::Text && routed(Some(&(open..open + 1)))).then_some(Request {
        at,
        end: open,
        built: false,
    })
}

/// `client.request('POST', '/orders')` and `httptest.NewRequest(http.MethodPost, "/orders", nil)`.
fn listed(source: &Source, at: usize, method: &str, routed: &Routed) -> Option<Request> {
    if !names(source, at, method) || !source.is(at + 1, ",") {
        return None;
    }
    let open = source.parent(at).filter(|open| source.is(*open, "("))?;
    let arguments = source.arguments(open);
    let next = arguments.iter().find(|range| range.start == at + 2);
    (!checks(source.before(open)?) && routed(next)).then(|| call(source, at, open))
}

/// `fetch('/orders', { method: 'POST' })` and `app.inject({ method: 'POST', url: '/orders' })`.
fn optioned(source: &Source, open: usize, method: &str, routed: &Routed) -> Option<Request> {
    let client = source.before(open).filter(|_| source.is(open, "("))?;
    if checks(client) {
        return None;
    }
    let arguments = source.arguments(open);
    let key = |names: &[&str]| {
        (open + 1..source.close(open)).find(|&at| {
            let near = source.parent(at).is_some_and(|up| {
                up == open || (source.is(up, "{") && source.parent(up) == Some(open))
            });
            near && names.contains(&source.tokens[at].text)
                && (source.is(at + 1, ":") || source.is(at + 1, "="))
        })
    };
    let asks = match key(&["method"]) {
        Some(at) => (at + 2..at + 5).any(|at| names(source, at, method)),
        // Options held in a variable can name any method.
        None => {
            // A constructed Request carries its own method and is matched at the inner call.
            !arguments
                .first()
                .is_some_and(|a| source.word(a.start) == Some("new"))
                && method.eq_ignore_ascii_case("get")
                && matches!(
                    plain(client).as_str(),
                    "fetch" | "request" | "inject" | "axios"
                )
                && arguments.get(1).is_none_or(|a| source.is(a.start, "{"))
        }
    };
    let address = || {
        let at = key(&["url", "uri", "path"])? + 2;
        let end = (at..source.close(open)).find(|&i| {
            (source.is(i, ",") || source.is(i, "}")) && source.parent(i) == source.parent(at)
                || source.parent(at) == Some(i)
        });
        Some(at..end.unwrap_or(source.close(open)))
    };
    (asks && (routed(arguments.first()) || routed(address().as_ref())))
        .then(|| call(source, open - 1, open))
}

fn call(source: &Source, at: usize, open: usize) -> Request {
    let client = source.before(open).unwrap_or_default();
    Request {
        at,
        end: source.close(open),
        built: plain(client).starts_with("newrequest")
            || (client == "Request" && source.before(open - 1) == Some("new")),
    }
}

/// An assertion on a mock repeats a request that something else made.
fn checks(client: &str) -> bool {
    let client = plain(client);
    ["assert", "expect", "tohave", "tobe", "calledwith"]
        .iter()
        .any(|word| client.contains(word))
}

/// Whether the token names the method: `'POST'`, `http.MethodPost` or `HttpMethod.POST`.
fn names(source: &Source, at: usize, method: &str) -> bool {
    let Some(token) = source.tokens.get(at) else {
        return false;
    };
    let text = token.text;
    match token.kind {
        Kind::Text => text.eq_ignore_ascii_case(method),
        Kind::Word => {
            text.strip_prefix("Method")
                .is_some_and(|rest| rest.eq_ignore_ascii_case(method))
                || (text.eq_ignore_ascii_case(method)
                    && source.follows(at, &[".", "::"])
                    && at > 1
                    && source.before(at - 1).is_some_and(|w| w.ends_with("Method")))
        }
        Kind::Mark => false,
    }
}

/// The path an argument names, with `{x}` for each part the source computes.
fn route(source: &Source, argument: Range<usize>) -> Option<String> {
    if argument.is_empty() || argument.end > source.tokens.len() {
        return None;
    }
    let level = source.parent(argument.start);
    let joined = argument
        .clone()
        .any(|at| source.is(at, "+") && source.parent(at) == level);
    let mut raw = String::new();
    if joined {
        let mut computed = false;
        for at in argument.filter(|at| source.parent(*at) == level) {
            let token = &source.tokens[at];
            if token.kind == Kind::Text {
                raw.push_str(token.text);
                computed = false;
            } else if !token.is("+") && !computed {
                raw.push_str("{x}");
                computed = true;
            }
        }
    } else {
        let text = argument
            .map(|at| &source.tokens[at])
            .find(|t| t.kind == Kind::Text)?;
        raw.push_str(text.text);
    }
    path(&raw)
}

fn path(raw: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(at) = rest.find(['{', '%']) {
        out.push_str(rest[..at].trim_end_matches(['$', '#']));
        let tail = &rest[at..];
        let end = if let Some(verb) = tail.strip_prefix('%') {
            if !verb.starts_with(['s', 'd', 'v']) {
                out.push('%');
                rest = verb;
                continue;
            }
            2
        } else {
            let close = tail.find('}')?;
            close + tail[close..].len() - tail[close..].trim_start_matches('}').len()
        };
        out.push_str("{x}");
        rest = &tail[end..];
    }
    out.push_str(rest);
    let whole = out.split(['?', '#']).next().unwrap_or_default();
    let local = whole.split_once("://").map_or(whole, |(_, host)| {
        host.find('/').map_or("", |at| &host[at..])
    });
    let local = local.strip_prefix("{x}").unwrap_or(local);
    (local.starts_with('/') && local.len() <= 512).then(|| local.trim_end_matches('/').to_owned())
}
