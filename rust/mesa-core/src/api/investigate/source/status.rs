//! HTTP statuses as tests write them, and whether a statement asserts one.
use super::lex::{Kind, Language};
use super::outline::{Source, plain};
use std::ops::Range;

/// The status a token names: `422`, `http.StatusCreated`, `HTTP_422_UNPROCESSABLE_ENTITY`.
fn code(source: &Source, at: usize) -> Option<u16> {
    let word = source.word(at)?;
    let number = |text: &str| {
        text.parse()
            .ok()
            .filter(|code: &u16| text.len() == 3 && (100..=599).contains(code))
    };
    if let Some(code) = number(word) {
        return Some(code);
    }
    let name = plain(word);
    let bare = ["http", "status", "is"]
        .iter()
        .fold(name.as_str(), |name, prefix| {
            name.strip_prefix(prefix).unwrap_or(name)
        });
    // A variable can be called `created`. A status is a member, or says what it is.
    if bare == name && !source.follows(at, &[".", "::"]) {
        return None;
    }
    if let Some(code) = bare.get(..3).and_then(number) {
        return Some(code);
    }
    Some(match bare {
        "ok" => 200,
        "created" => 201,
        "accepted" => 202,
        "nocontent" => 204,
        "movedpermanently" => 301,
        "found" => 302,
        "seeother" => 303,
        "notmodified" => 304,
        "badrequest" => 400,
        "unauthorized" => 401,
        "paymentrequired" => 402,
        "forbidden" => 403,
        "notfound" => 404,
        "methodnotallowed" => 405,
        "notacceptable" => 406,
        "requesttimeout" => 408,
        "conflict" => 409,
        "gone" => 410,
        "preconditionfailed" => 412,
        "payloadtoolarge" | "requestentitytoolarge" => 413,
        "unsupportedmediatype" => 415,
        "unprocessableentity" | "unprocessablecontent" => 422,
        "toomanyrequests" => 429,
        "internalservererror" => 500,
        "notimplemented" => 501,
        "badgateway" => 502,
        "serviceunavailable" => 503,
        "gatewaytimeout" => 504,
        _ => return None,
    })
}

/// The status these tokens name, none when they name several.
pub(super) fn only(source: &Source, tokens: impl Iterator<Item = usize>) -> Option<u16> {
    let mut codes = tokens.filter_map(|at| code(source, at));
    let first = codes.next()?;
    codes.all(|code| code == first).then_some(first)
}

/// The value of a `status` key in these arguments, as in `toMatchObject({ status: 422 })`.
pub(super) fn keyed(source: &Source, arguments: Range<usize>) -> Option<u16> {
    arguments.clone().find_map(|at| {
        let named = matches!(
            plain(source.tokens[at].text).as_str(),
            "status" | "statuscode"
        );
        let paired = source.is(at + 1, ":") || source.is(at + 1, ",");
        (named && paired && arguments.contains(&(at + 2))).then(|| code(source, at + 2))?
    })
}

/// A member that holds a response's status.
pub(super) fn member(word: &str) -> bool {
    matches!(
        plain(word).as_str(),
        "status" | "statuscode" | "code" | "getstatus" | "getstatuscode"
    )
}

/// A call that asserts the status it is given.
pub(super) fn asserting(word: &str) -> bool {
    matches!(
        plain(word).as_str(),
        "expect" | "expectstatus" | "assertstatus" | "andexpect" | "statuscode" | "tohavestatus"
    )
}

pub(super) fn negative(word: &str) -> bool {
    let word = plain(word);
    word.starts_with("not")
        || word.ends_with("not")
        || [
            "notequal", "notsame", "notbe", "fals", "less", "greater", "oneof", "anyof", "never",
        ]
        .iter()
        .any(|part| word.contains(part))
}

/// The one status that `statement`, which reads a response's status, requires it to be.
pub(super) fn required(source: &Source, statement: usize) -> Option<u16> {
    let own: Vec<_> = source.own(statement).collect();
    let status = only(source, own.iter().copied())?;
    let has = |marks: &[&str]| {
        own.iter()
            .any(|&at| marks.iter().any(|mark| source.is(at, mark)))
    };
    if source.word(own[0]) == Some("if") {
        // `if status != 422 { t.Fatal() }`: what fails is every other status.
        let fails = (own[0]..source.tokens.len())
            .take_while(|&at| !source.is(at, "}"))
            .take(60)
            .filter_map(|at| source.word(at))
            .map(plain)
            .any(|word| {
                ["throw", "raise", "fail", "fatal", "error", "panic"]
                    .iter()
                    .any(|start| word.starts_with(start))
            });
        return (fails && has(&["!=", "!=="]) && !has(&["==", "===", "&&", "||"]))
            .then_some(status);
    }
    let words = || {
        own.iter()
            .filter(|&&at| source.tokens[at].kind == Kind::Word && code(source, at).is_none())
            .map(|&at| source.tokens[at].text)
    };
    let asserts = words().any(|word| {
        let word = plain(word);
        word == "is"
            || [
                "expect", "assert", "should", "require", "verify", "must", "equal", "same",
            ]
            .iter()
            .any(|part| word.contains(part))
    });
    let refuses = has(&["!=", "!==", "<", ">", "<=", ">=", "||"])
        || (has(&["!"]) && source.language != Language::Rust)
        || words().any(|word| word == "or" || negative(word));
    (asserts && !refuses).then_some(status)
}
